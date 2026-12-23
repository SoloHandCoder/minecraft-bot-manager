//! One bot: its connection, what it last looked like, its log and its script.
//!
//! Each connection runs on its own thread with its own copy of the game world.
//! That costs some memory, but a crash or a slow server only affects one bot.

use std::{
    collections::VecDeque,
    panic::AssertUnwindSafe,
    sync::{Arc, atomic::AtomicU32},
    thread,
    time::Duration,
};

use azalea::{
    Client, Event, StartClientOpts,
    auto_reconnect::AutoReconnectDelay,
    connection::RawConnection,
    entity::inventory::Inventory,
    join::CreateConnectionTask,
    prelude::Account,
    protocol::{
        address::{ResolvableAddr, ServerAddr},
        packets::game::{ClientboundGamePacket, ClientboundMerchantOffers},
    },
    world::WorldName,
};
use parking_lot::Mutex;
use tokio::{
    sync::{broadcast, mpsc, watch},
    time::{Instant, MissedTickBehavior, interval, sleep, timeout},
};
use tokio_util::sync::CancellationToken;

use crate::{
    MINECRAFT_VERSION, auth,
    script::{self, GameEvent, Roster, RunningScript, Said, Setting, Watch, Watcher, Who},
    sign_in,
    store::Store,
    surroundings::Surroundings,
    translator::{Translator, Translators, is_known},
    types::*,
};

const LOG_LINES: usize = 500;
const JOIN_TIMEOUT: Duration = Duration::from_secs(45);
const SILENCE_TIMEOUT: Duration = Duration::from_secs(30);
const SAME_DEATH: Duration = Duration::from_secs(1);
const RECONNECT_MIN: Duration = Duration::from_secs(5);
const RECONNECT_MAX: Duration = Duration::from_secs(60);

/// What scripts need from a live connection.
#[derive(Clone)]
pub struct Session {
    pub client: Client,
    pub offers: watch::Receiver<Option<Arc<ClientboundMerchantOffers>>>,
    pub events: broadcast::Sender<GameEvent>,
    pub watch: Arc<Watch>,
    pub surroundings: Arc<Mutex<Surroundings>>,
    /// How many walks scripts have begun. Only the newest one goes on.
    pub walks: Arc<AtomicU32>,
    /// Whether it goes through ViaProxy.
    pub translated: bool,
    /// The address the user typed.
    pub server: String,
}

type Joined = Box<dyn Fn(&Arc<Bot>) + Send + Sync>;

struct Connection {
    stop: CancellationToken,
    thread: thread::JoinHandle<()>,
}

pub struct Bot {
    pub id: String,
    store: Store,
    sink: EventSink,
    config: Mutex<BotConfig>,
    snapshot: Mutex<Snapshot>,
    log: Mutex<VecDeque<LogLine>>,
    connection: Mutex<Option<Connection>>,
    session: Mutex<Option<Session>>,
    scripts: Mutex<Vec<RunningScript>>,
    roster: Arc<Roster>,
    translators: Arc<Translators>,
    /// Called each time the bot has joined.
    joined: Joined,
}

enum End {
    /// The user asked for it.
    Stopped,
    Lost {
        reason: String,
        was_online: bool,
    },
    /// Trying again wouldn't help.
    Failed(String),
}

impl Bot {
    pub fn new(
        config: BotConfig,
        store: Store,
        sink: EventSink,
        roster: Arc<Roster>,
        translators: Arc<Translators>,
        joined: impl Fn(&Arc<Bot>) + Send + Sync + 'static,
    ) -> Arc<Self> {
        Arc::new(Self {
            id: config.id.clone(),
            snapshot: Mutex::new(Snapshot {
                id: config.id.clone(),
                ..Default::default()
            }),
            config: Mutex::new(config),
            store,
            sink,
            log: Default::default(),
            connection: Default::default(),
            session: Default::default(),
            scripts: Default::default(),
            roster,
            translators,
            joined: Box::new(joined),
        })
    }

    pub fn config(&self) -> BotConfig {
        self.config.lock().clone()
    }

    pub fn set_config(&self, config: BotConfig) {
        *self.config.lock() = config;
    }

    pub fn snapshot(&self) -> Snapshot {
        self.snapshot.lock().clone()
    }

    pub fn log_lines(&self) -> Vec<LogLine> {
        self.log.lock().iter().cloned().collect()
    }

    pub fn log(&self, kind: LogKind, text: impl Into<String>) {
        self.push(LogLine::now(kind, text, None));
    }

    fn push(&self, line: LogLine) {
        let mut log = self.log.lock();
        if log.len() == LOG_LINES {
            log.pop_front();
        }
        log.push_back(line.clone());
        // Sent while locked so lines arrive in the order they were stored.
        (self.sink)(CoreEvent::Log {
            bot: self.id.clone(),
            line,
        });
    }

    /// Changes the snapshot and tells the window, but only if it differs.
    fn update(&self, change: impl FnOnce(&mut Snapshot)) {
        let mut snapshot = self.snapshot.lock();
        let before = snapshot.clone();
        change(&mut snapshot);
        if *snapshot != before {
            (self.sink)(CoreEvent::Snapshot {
                snapshot: snapshot.clone(),
            });
        }
    }

    fn set_status(&self, status: Status, detail: Option<String>) {
        self.update(|s| {
            // Position, health and so on are stale once the bot isn't online.
            *s = Snapshot {
                id: s.id.clone(),
                scripts: std::mem::take(&mut s.scripts),
                status,
                detail,
                ..Default::default()
            };
        });
    }

    pub fn is_active(&self) -> bool {
        self.connection
            .lock()
            .as_ref()
            .is_some_and(|c| !c.thread.is_finished())
    }

    pub fn connect(self: &Arc<Self>) {
        let mut connection = self.connection.lock();
        if let Some(c) = &*connection
            && !c.thread.is_finished()
            && !c.stop.is_cancelled()
        {
            return;
        }
        let previous = connection.take();
        let stop = CancellationToken::new();
        self.set_status(Status::Connecting, None);
        let bot = self.clone();
        let token = stop.clone();
        let thread = thread::Builder::new()
            .name(format!("bot-{}", self.id))
            .spawn(move || {
                // Never have two connections of the same bot at once.
                if let Some(previous) = previous {
                    let _ = previous.thread.join();
                }
                let result = std::panic::catch_unwind(AssertUnwindSafe(|| {
                    let runtime = tokio::runtime::Builder::new_current_thread()
                        .enable_all()
                        .build()
                        .expect("a runtime can always be created");
                    tokio::task::LocalSet::new().block_on(&runtime, bot.clone().run(token));
                }));
                if result.is_err() {
                    bot.stop_scripts();
                    bot.roster.leave(&bot.id);
                    *bot.session.lock() = None;
                    let message = "The bot crashed. Connect it again to carry on.";
                    bot.log(LogKind::Error, message);
                    bot.set_status(Status::Offline, Some(message.into()));
                }
            })
            .expect("threads can always be created");
        *connection = Some(Connection { stop, thread });
    }

    /// Asks the bot to disconnect; the status changes once it has.
    pub fn disconnect(&self) {
        self.stop_scripts();
        if let Some(connection) = &*self.connection.lock() {
            connection.stop.cancel();
        }
    }

    /// Disconnects and waits until the bot has left the server.
    pub fn shut_down(&self) {
        self.disconnect();
        if let Some(connection) = self.connection.lock().take() {
            let _ = connection.thread.join();
        }
    }

    async fn run(self: Arc<Self>, stop: CancellationToken) {
        let mut delay = RECONNECT_MIN;
        // Kept while trying again, as it takes a while to start.
        let mut translator = None;
        loop {
            self.set_status(Status::Connecting, None);
            let end = self.play(&stop, &mut translator).await;
            self.end_session().await;
            let (reason, retry) = match end {
                End::Stopped => {
                    self.log(LogKind::Info, "Disconnected");
                    self.set_status(Status::Offline, None);
                    return;
                }
                End::Failed(reason) => (reason, false),
                End::Lost { reason, was_online } => {
                    if was_online {
                        delay = RECONNECT_MIN;
                    }
                    (reason, self.config.lock().auto_reconnect)
                }
            };
            self.log(LogKind::Error, &reason);
            if !retry {
                self.set_status(Status::Offline, Some(reason));
                return;
            }
            let wait = delay.as_secs();
            self.set_status(
                Status::Reconnecting,
                Some(format!("{reason} Trying again in {wait} seconds.")),
            );
            tokio::select! {
                () = stop.cancelled() => {
                    self.set_status(Status::Offline, None);
                    return;
                }
                () = sleep(delay) => {}
            }
            delay = (delay * 2).min(RECONNECT_MAX);
        }
    }

    async fn end_session(&self) {
        self.stop_scripts();
        // Scripts are using the connection, so let them finish first.
        let deadline = Instant::now() + Duration::from_secs(5);
        while !self.scripts.lock().is_empty() && Instant::now() < deadline {
            sleep(Duration::from_millis(20)).await;
        }
        if self.roster.leave(&self.id) {
            // Gives the scripts for all bots a moment to let go of it.
            sleep(Duration::from_millis(100)).await;
        }
        let session = self.session.lock().take();
        if let Some(session) = session {
            session.client.disconnect();
            sleep(Duration::from_millis(100)).await;
            session.client.exit();
            sleep(Duration::from_millis(100)).await;
        }
    }

    /// The Minecraft version to join with.
    fn version(&self, config: &BotConfig) -> Result<String> {
        let version = match &config.minecraft_version {
            Some(version) => version.clone(),
            None => self.store.settings()?.minecraft_version,
        };
        if !is_known(&version) {
            return Err(Error::invalid(format!(
                "Bots can't join Minecraft {version}. Choose another version."
            )));
        }
        Ok(version)
    }

    /// Joins the server and stays until something ends the connection.
    async fn play(
        self: &Arc<Self>,
        stop: &CancellationToken,
        translator: &mut Option<Arc<Translator>>,
    ) -> End {
        let config = self.config();
        self.log(LogKind::Info, format!("Connecting to {}", config.server));
        let lost = |reason: String| End::Lost {
            reason,
            was_online: false,
        };

        let version = match self.version(&config) {
            Ok(version) => version,
            Err(e) => return End::Failed(e.to_string()),
        };
        let translate = version != MINECRAFT_VERSION;

        let account = match &config.login {
            Login::Offline { username } => Account::offline(username),
            Login::Microsoft { account } => tokio::select! {
                () = stop.cancelled() => return End::Stopped,
                result = auth::log_in(&self.store, account) => match result {
                    Ok(account) => account,
                    Err(e) => return End::Failed(e.to_string()),
                },
            },
        };
        let mut address = tokio::select! {
            () = stop.cancelled() => return End::Stopped,
            result = timeout(JOIN_TIMEOUT, config.server.as_str().resolve()) => match result {
                Ok(Ok(address)) => address,
                _ => return lost(format!("Couldn't find the server {}.", config.server)),
            },
        };

        let mut line = None;
        if translate {
            let bot = self.clone();
            let say = move |text: &str| bot.log(LogKind::Info, text);
            let running = tokio::select! {
                () = stop.cancelled() => return End::Stopped,
                result = self.translators.get(say) => match result {
                    Ok(running) => running,
                    Err(e) => return End::Failed(e),
                },
            };
            // It looks the server up by itself, from what was typed.
            let Ok(server) = ServerAddr::try_from(config.server.as_str()) else {
                return End::Failed(format!("{} isn't an address.", config.server));
            };
            match running.connect(&server, &version).await {
                Ok((to, own)) => {
                    address = to;
                    line = Some(own);
                }
                Err(e) => return lost(format!("Couldn't connect to ViaProxy: {e}")),
            }
            *translator = Some(running);
        }

        let (events_tx, mut events) = mpsc::unbounded_channel();
        let opts = StartClientOpts::new(account.clone(), address, Some(events_tx));
        // We reconnect ourselves, so that it can be stopped and shown.
        opts.ecs_lock
            .write()
            .remove_resource::<AutoReconnectDelay>();
        let sign_in = line.map(|line| sign_in::install(&mut opts.ecs_lock.write(), account, line));
        let client = Client::start_client(opts).await;
        let (offers_tx, offers) = watch::channel(None);
        let (game, _) = broadcast::channel(256);
        let watch = Arc::new(Watch::default());
        let surroundings = Arc::new(Mutex::new(Surroundings::default()));
        // Set before the bot is in the world so that every way out of this
        // function closes the connection.
        *self.session.lock() = Some(Session {
            client: client.clone(),
            offers,
            events: game.clone(),
            watch: watch.clone(),
            surroundings: surroundings.clone(),
            walks: Default::default(),
            translated: translate,
            server: config.server.clone(),
        });
        let mut watcher = Watcher::new(watch, game.clone(), surroundings);

        let me = client.username();
        let mut online = false;
        let mut checks = 0;
        let mut health = 0.0;
        let mut died: Option<Instant> = None;
        let mut deadline = Instant::now() + JOIN_TIMEOUT;
        let mut refresh = interval(Duration::from_millis(500));
        refresh.set_missed_tick_behavior(MissedTickBehavior::Delay);
        loop {
            let event = tokio::select! {
                () = stop.cancelled() => return End::Stopped,
                () = tokio::time::sleep_until(deadline) => {
                    let reason = if online {
                        "The server stopped responding."
                    } else {
                        "The server didn't let the bot in within 45 seconds."
                    };
                    return End::Lost { reason: reason.into(), was_online: online };
                }
                _ = refresh.tick() => {
                    if let Some(problem) = sign_in.as_ref().and_then(|p| p.lock().take()) {
                        return lost(problem);
                    }
                    if online {
                        self.refresh(&client);
                    } else if has_no_connection(&client) {
                        checks += 1;
                        // Azalea's own report can still be on its way.
                        if checks > 2 {
                            return lost(format!("Couldn't connect to {}.", config.server));
                        }
                    }
                    continue;
                }
                event = events.recv() => event,
            };
            match event {
                None => {
                    return End::Lost {
                        reason: "The connection closed.".into(),
                        was_online: online,
                    };
                }
                Some(Event::Spawn) => {
                    if !online {
                        online = true;
                        self.log(LogKind::Info, "Joined the server");
                        if let Some(session) = self.session.lock().clone() {
                            let who = Who {
                                id: self.id.clone(),
                                name: self.config().name,
                                username: me.clone(),
                            };
                            self.roster.join(who, session);
                        }
                        self.set_status(Status::Online, None);
                        self.refresh(&client);
                        (self.joined)(self);
                    }
                    self.refresh(&client);
                }
                Some(Event::Tick) if online => {
                    deadline = Instant::now() + SILENCE_TIMEOUT;
                    let now = client.health().unwrap_or(health);
                    if now < health {
                        let _ = game.send(GameEvent::Damage(health - now));
                    }
                    health = now;
                    watcher.tick(&client);
                }
                Some(Event::AddPlayer(p)) if online && p.profile.name != me => {
                    let _ = game.send(GameEvent::PlayerJoin(p.profile.name));
                }
                Some(Event::RemovePlayer(p)) if online && p.profile.name != me => {
                    let _ = game.send(GameEvent::PlayerQuit(p.profile.name));
                }
                Some(Event::Chat(packet)) => {
                    watcher.chat(&packet);
                    let (sender, message) = packet.split_sender_and_content();
                    self.log(LogKind::Chat, packet.message().to_string());
                    // Scripts hear players, not announcements, and not the bot
                    // itself or they would answer themselves. Nobody
                    // listening is fine.
                    if let Some(sender) = sender.filter(|s| *s != me) {
                        let _ = game.send(GameEvent::Chat { sender, message });
                    }
                }
                // Azalea reports a death both when told and when health is 0.
                Some(Event::Death(_)) if died.is_none_or(|at| at.elapsed() > SAME_DEATH) => {
                    died = Some(Instant::now());
                    self.log(LogKind::Info, "Died and respawned");
                    let _ = game.send(GameEvent::Death);
                }
                Some(Event::Packet(packet)) => {
                    watcher.packet(&client, &packet);
                    if let ClientboundGamePacket::MerchantOffers(p) = &*packet {
                        let _ = offers_tx.send(Some(Arc::new(p.clone())));
                    }
                }
                Some(Event::Disconnect(reason)) => {
                    let reason = reason.map(|r| r.to_string()).filter(|r| !r.is_empty());
                    return End::Lost {
                        reason: match reason {
                            _ if let Some(problem) =
                                sign_in.as_ref().and_then(|p| p.lock().take()) =>
                            {
                                problem
                            }
                            Some(r) if r.contains("Connect failed:") => {
                                format!("Couldn't connect to {}.", config.server)
                            }
                            Some(r) => format!("Kicked by the server: {r}"),
                            None => "The connection closed.".into(),
                        },
                        was_online: online,
                    };
                }
                Some(Event::ConnectionFailed(e)) => {
                    return lost(format!("Couldn't connect to {}: {e}", config.server));
                }
                Some(_) => {}
            }
        }
    }

    fn refresh(&self, client: &Client) {
        // Parts of this can be missing for a moment while changing worlds.
        let position = client.position().ok().map(|p| [p.x, p.y, p.z]);
        let health = client.health().unwrap_or_default();
        let food = client.hunger().map(|h| h.food).unwrap_or_default();
        let level = client.experience().map(|e| e.level).unwrap_or_default();
        let dimension = client
            .component::<WorldName>()
            .ok()
            .map(|w| short(&w.to_string()));
        let mut players: Vec<String> = client
            .tab_list()
            .map(|list| list.values().map(|p| p.profile.name.clone()).collect())
            .unwrap_or_default();
        players.sort_by_key(|p| p.to_lowercase());
        let (inventory, held_slot) = inventory(client).unwrap_or_default();
        self.update(|s| {
            s.position = position;
            s.health = health;
            s.food = food;
            s.level = level;
            s.dimension = dimension;
            s.players = players;
            s.inventory = inventory;
            s.held_slot = held_slot;
        });
    }

    fn live_session(&self) -> Result<Session> {
        if self.snapshot.lock().status != Status::Online {
            return Err(Error::invalid("Connect the bot first."));
        }
        self.session
            .lock()
            .clone()
            .ok_or_else(|| Error::invalid("Connect the bot first."))
    }

    pub fn chat(&self, message: &str) -> Result<()> {
        let message = message.trim();
        if message.is_empty() {
            return Ok(());
        }
        // The server kicks clients that send more than this.
        if message.chars().count() > 256 {
            return Err(Error::invalid("Chat messages can be up to 256 characters."));
        }
        self.live_session()?.client.chat(message);
        Ok(())
    }

    pub fn run_script(self: &Arc<Self>, name: &str, source: &str) -> Result<()> {
        self.store.check_script(name, source)?;
        self.live_session()?;
        let mut running = self.scripts.lock();
        if running.iter().any(|s| s.name == name) {
            return Err(Error::invalid(format!(
                "\"{name}\" is already running on {}.",
                self.config().name
            )));
        }
        self.log(LogKind::Info, format!("Started \"{name}\""));
        self.update(|s| s.scripts.push(name.to_owned()));
        let (bot, script) = (self.clone(), name.to_owned());
        let print = move |text| bot.push(LogLine::now(LogKind::Script, text, Some(script.clone())));
        let (bot, script) = (self.clone(), name.to_owned());
        let done = move |outcome: script::Outcome| {
            let (kind, text) = outcome.describe(&script);
            bot.log(kind, text);
            let mut running = bot.scripts.lock();
            bot.update(|s| s.scripts.retain(|s| *s != script));
            running.retain(|s| s.name != script);
        };
        let setting = Setting {
            own: Some(self.id.clone()),
            roster: self.roster.clone(),
            others: self.store.other_scripts(name),
            variables: self.store.variables().clone(),
            print: Arc::new(print),
        };
        running.push(script::start(name, source, setting, done));
        Ok(())
    }

    /// Passes a line from the console to its scripts, and says whether any was
    /// listening.
    pub fn tell_scripts(&self, text: &str) -> bool {
        let said = || Said {
            text: text.to_owned(),
            bot: Some(self.id.clone()),
        };
        let scripts = self.scripts.lock();
        scripts.iter().filter(|s| s.tell(said())).count() > 0
    }

    /// Says whether it was running.
    pub fn stop_script(&self, name: &str) -> bool {
        let scripts = self.scripts.lock();
        let script = scripts.iter().find(|s| s.name.eq_ignore_ascii_case(name));
        if let Some(script) = script {
            script.stop.cancel();
        }
        script.is_some()
    }

    pub fn stop_scripts(&self) {
        for script in &*self.scripts.lock() {
            script.stop.cancel();
        }
    }
}

/// Removes the `minecraft:` that starts nearly every name in the game.
pub fn short(name: &str) -> String {
    name.strip_prefix("minecraft:").unwrap_or(name).to_owned()
}

/// Whether it is neither connected nor trying to. A refusal can come so fast that
/// Azalea reports it before we listen, and then nothing else would tell us.
fn has_no_connection(client: &Client) -> bool {
    client.component::<CreateConnectionTask>().is_err()
        && client.component::<RawConnection>().is_err()
}

/// The bot's 36 main slots. Slots 0 to 8 are the hotbar.
pub fn inventory(client: &Client) -> Option<(Vec<ItemView>, u8)> {
    let inventory = client.component::<Inventory>().ok()?;
    let menu = inventory.menu();
    let all = menu.slots();
    let mut items = Vec::new();
    for (offset, index) in menu.player_slots_range().enumerate() {
        // The game puts the hotbar last, players think of it as first.
        let slot = (offset + 9) % 36;
        let Some(item) = all.get(index).and_then(|i| i.as_present()) else {
            continue;
        };
        items.push(ItemView {
            slot,
            name: short(&item.kind.to_string()),
            count: item.count,
        });
    }
    items.sort_by_key(|i| i.slot);
    Some((items, inventory.selected_hotbar_slot))
}
