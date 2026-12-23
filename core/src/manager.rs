use std::{sync::Arc, thread, time::Duration};

use parking_lot::{Mutex, RwLock};
use serde::Deserialize;
use uuid::Uuid;

use crate::{
    auth,
    bot::Bot,
    console::{Console, HELP, Input},
    script::{self, Outcome, Roster, RunningScript, Said, Setting},
    store::Store,
    translator::Translators,
    types::*,
};

/// Buttons in the window that are really one-line scripts, so that they show
/// up as running and can be stopped like any other.
#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum QuickAction {
    GoTo { x: i32, y: i32, z: i32 },
    Follow { player: String },
}

impl QuickAction {
    fn script(&self) -> Result<(String, String)> {
        match self {
            Self::GoTo { x, y, z } => {
                Ok((format!("Go to {x} {y} {z}"), format!("go to {x}, {y}, {z}")))
            }
            Self::Follow { player } => {
                check_username(player)?;
                Ok((format!("Follow {player}"), format!("follow \"{player}\"")))
            }
        }
    }
}

/// All the bots.
pub struct Manager {
    store: Store,
    sink: EventSink,
    console: Arc<Console>,
    bots: RwLock<Vec<Arc<Bot>>>,
    roster: Arc<Roster>,
    translators: Arc<Translators>,
    /// The scripts that run once for all bots.
    global: Arc<Mutex<Vec<RunningScript>>>,
}

fn names(scripts: &[RunningScript]) -> Vec<String> {
    scripts.iter().map(|s| s.name.clone()).collect()
}

/// Runs the scripts that start by themselves on a bot that has just joined.
fn start_scripts(store: &Store, bot: &Arc<Bot>) {
    let start = || -> Result<()> {
        for (name, settings) in store.script_settings()? {
            if settings.auto_start && settings.mode == ScriptMode::Each {
                let started = store
                    .read_script(&name)
                    .and_then(|source| bot.run_script(&name, &source));
                if let Err(e) = started {
                    bot.log(LogKind::Error, format!("Couldn't start \"{name}\": {e}"));
                }
            }
        }
        Ok(())
    };
    if let Err(e) = start() {
        bot.log(LogKind::Error, e.to_string());
    }
}

impl Manager {
    pub fn new(store: Store, sink: EventSink) -> Result<Self> {
        auth::install_tls();
        let console = Console::new(sink);
        let manager = Self {
            sink: console.listen(),
            console,
            bots: Default::default(),
            roster: Default::default(),
            translators: Translators::new(store.dir()),
            global: Default::default(),
            store,
        };
        let bots = manager.store.load_bots()?;
        *manager.bots.write() = bots.into_iter().map(|c| manager.new_bot(c)).collect();
        Ok(manager)
    }

    fn new_bot(&self, config: BotConfig) -> Arc<Bot> {
        let store = self.store.clone();
        Bot::new(
            config,
            self.store.clone(),
            self.sink.clone(),
            self.roster.clone(),
            self.translators.clone(),
            move |bot| start_scripts(&store, bot),
        )
    }

    pub fn store(&self) -> &Store {
        &self.store
    }

    pub fn bots(&self) -> Vec<(BotConfig, Snapshot)> {
        self.bots
            .read()
            .iter()
            .map(|b| (b.config(), b.snapshot()))
            .collect()
    }

    /// Adds a bot, or changes one that already exists.
    pub fn save_bot(&self, mut config: BotConfig) -> Result<BotConfig> {
        validate(&mut config)?;
        let mut bots = self.bots.write();
        let mut configs: Vec<_> = bots.iter().map(|b| b.config()).collect();
        if config.id.is_empty() {
            config.id = Uuid::new_v4().to_string();
            configs.push(config.clone());
            self.store.save_bots(&configs)?;
            bots.push(self.new_bot(config.clone()));
        } else {
            let index = bots
                .iter()
                .position(|b| b.id == config.id)
                .ok_or_else(|| Error::invalid("That bot no longer exists."))?;
            configs[index] = config.clone();
            self.store.save_bots(&configs)?;
            bots[index].set_config(config.clone());
        }
        Ok(config)
    }

    pub fn delete_bot(&self, id: &str) -> Result<()> {
        let removed = {
            let mut bots = self.bots.write();
            let index = bots
                .iter()
                .position(|b| b.id == id)
                .ok_or_else(|| Error::invalid("That bot no longer exists."))?;
            let configs: Vec<_> = bots
                .iter()
                .filter(|b| b.id != id)
                .map(|b| b.config())
                .collect();
            self.store.save_bots(&configs)?;
            bots.remove(index)
        };
        removed.disconnect();
        Ok(())
    }

    fn bot(&self, id: &str) -> Result<Arc<Bot>> {
        self.bots
            .read()
            .iter()
            .find(|b| b.id == id)
            .cloned()
            .ok_or_else(|| Error::invalid("That bot no longer exists."))
    }

    pub fn connect(&self, id: &str) -> Result<()> {
        self.bot(id)?.connect();
        Ok(())
    }

    pub fn disconnect(&self, id: &str) -> Result<()> {
        self.bot(id)?.disconnect();
        Ok(())
    }

    pub fn chat(&self, id: &str, message: &str) -> Result<()> {
        self.bot(id)?.chat(message)
    }

    pub fn log(&self, id: &str) -> Result<Vec<LogLine>> {
        Ok(self.bot(id)?.log_lines())
    }

    pub fn run_script(&self, id: &str, name: &str) -> Result<()> {
        let source = self.store.read_script(name)?;
        self.bot(id)?.run_script(name, &source)
    }

    pub fn quick_action(&self, id: &str, action: &QuickAction) -> Result<()> {
        let (name, source) = action.script()?;
        self.bot(id)?.run_script(&name, &source)
    }

    /// Stops one script on a bot, or all of them.
    pub fn stop_script(&self, id: &str, name: Option<&str>) -> Result<()> {
        let bot = self.bot(id)?;
        match name {
            Some(name) => {
                bot.stop_script(name);
            }
            None => bot.stop_scripts(),
        }
        Ok(())
    }

    fn online(&self) -> Vec<Arc<Bot>> {
        let bots = self.bots.read();
        let online = |b: &&Arc<Bot>| b.snapshot().status == Status::Online;
        bots.iter().filter(online).cloned().collect()
    }

    /// Runs a script the way its settings say.
    pub fn start_script(&self, name: &str) -> Result<()> {
        let settings = self.store.script_settings()?;
        let mode = settings.get(name).copied().unwrap_or_default().mode;
        if mode == ScriptMode::Global {
            return self.start_global(name);
        }
        let source = self.store.read_script(name)?;
        self.store.check_script(name, &source)?;
        let bots = self.online();
        if bots.is_empty() {
            return Err(Error::invalid("Connect a bot first."));
        }
        let results: Vec<_> = bots.iter().map(|b| b.run_script(name, &source)).collect();
        // Only a problem if it started nowhere, so that it can be started on
        // the bots that joined later.
        if results.iter().any(|r| r.is_ok()) {
            return Ok(());
        }
        results.into_iter().next().unwrap_or(Ok(()))
    }

    /// Stops a script everywhere, and says whether it was running.
    pub fn halt_script(&self, name: &str) -> bool {
        let bots = self.bots.read();
        let stopped = bots.iter().filter(|b| b.stop_script(name)).count();
        self.stop_global(Some(name)) || stopped > 0
    }

    /// Starts one copy of a script that hears every bot.
    fn start_global(&self, name: &str) -> Result<()> {
        let source = self.store.read_script(name)?;
        self.store.check_script(name, &source)?;
        let mut running = self.global.lock();
        if running.iter().any(|s| s.name == name) {
            return Err(Error::invalid(format!("\"{name}\" is already running.")));
        }
        let info = |text: String| self.console.log(LogKind::Info, text, None);
        info(format!("Started \"{name}\""));
        let (console, script) = (self.console.clone(), name.to_owned());
        let print = move |text: String| {
            console.log(LogKind::Script, text, Some(script.clone()));
        };
        let (console, global, script) =
            (self.console.clone(), self.global.clone(), name.to_owned());
        let done = move |outcome: Outcome| {
            let (kind, text) = outcome.describe(&script);
            console.log(kind, text, None);
            let mut running = global.lock();
            running.retain(|s| s.name != script);
            console.scripts_changed(names(&running));
        };
        let setting = Setting {
            own: None,
            roster: self.roster.clone(),
            others: self.store.other_scripts(name),
            variables: self.store.variables().clone(),
            print: Arc::new(print),
        };
        running.push(script::start(name, &source, setting, done));
        self.console.scripts_changed(names(&running));
        Ok(())
    }

    /// Runs the scripts for all bots that start by themselves.
    pub fn start_global_scripts(&self) {
        let settings = self.store.script_settings().unwrap_or_default();
        for (name, settings) in settings {
            if settings.auto_start
                && settings.mode == ScriptMode::Global
                && let Err(e) = self.start_global(&name)
            {
                let text = format!("Couldn't start \"{name}\": {e}");
                self.console.log(LogKind::Error, text, None);
            }
        }
    }

    /// Stops one of the scripts for all bots, or every one. Says whether it was
    /// running.
    fn stop_global(&self, name: Option<&str>) -> bool {
        let running = self.global.lock();
        let wanted = |s: &&RunningScript| name.is_none_or(|n| s.name.eq_ignore_ascii_case(n));
        let stopped = running.iter().filter(wanted).inspect(|s| s.stop.cancel());
        stopped.count() > 0
    }

    pub fn global_scripts(&self) -> Vec<String> {
        names(&self.global.lock())
    }

    /// Passes a line to the scripts, and says whether any was listening.
    fn tell_scripts(&self, bot: Option<&str>, bots: &[Arc<Bot>], text: &str) -> bool {
        let said = || Said {
            text: text.to_owned(),
            bot: bot.map(str::to_owned),
        };
        let global = self.global.lock();
        let heard = global.iter().filter(|s| s.tell(said())).count()
            + bots.iter().filter(|b| b.tell_scripts(text)).count();
        heard > 0
    }

    pub fn save_settings(&self, settings: &Settings) -> Result<()> {
        self.store.save_settings(settings)
    }

    pub fn console_log(&self) -> Vec<ConsoleLine> {
        self.console.lines()
    }

    /// Does what was typed in the console, for one bot or for all.
    pub fn console_input(&self, bot: Option<&str>, text: &str) -> Result<()> {
        let text = text.trim();
        if text.is_empty() {
            return Ok(());
        }
        let bots = match bot {
            Some(id) => vec![self.bot(id)?],
            None => self.bots.read().clone(),
        };
        self.console.input(bot, text);
        let info = |text: String| self.console.log(LogKind::Info, text, None);
        let online = || -> Result<Vec<Arc<Bot>>> {
            let online: Vec<_> = bots
                .iter()
                .filter(|b| b.snapshot().status == Status::Online)
                .cloned()
                .collect();
            if online.is_empty() {
                return Err(Error::invalid("No bot is connected."));
            }
            Ok(online)
        };
        let run = || -> Result<()> {
            match Input::read(text) {
                Input::Help => HELP.iter().for_each(|line| info(line.to_string())),
                Input::Say(text) => {
                    for bot in online()? {
                        bot.chat(text)?;
                    }
                }
                Input::Connect if bots.is_empty() => {
                    return Err(Error::invalid("Add a bot first."));
                }
                Input::Connect => bots.iter().for_each(|b| b.connect()),
                Input::Disconnect => bots.iter().for_each(|b| b.disconnect()),
                Input::Run(name) => {
                    let name = self.find_script(name)?;
                    if bot.is_none() {
                        return self.start_script(&name);
                    }
                    let source = self.store.read_script(&name)?;
                    for bot in online()? {
                        bot.run_script(&name, &source)?;
                    }
                }
                Input::Stop("") => {
                    bots.iter().for_each(|b| b.stop_scripts());
                    if bot.is_none() {
                        self.stop_global(None);
                    }
                }
                Input::Stop(name) => {
                    let stopped = match bot {
                        None => self.halt_script(name),
                        Some(_) => bots.iter().any(|b| b.stop_script(name)),
                    };
                    if !stopped {
                        return Err(Error::invalid(format!("\"{name}\" isn't running.")));
                    }
                }
                Input::Bots => {
                    for bot in &bots {
                        let (config, now) = (bot.config(), bot.snapshot());
                        let status = format!("{:?}", now.status).to_lowercase();
                        let scripts = now.scripts.join(", ");
                        let running = if scripts.is_empty() {
                            String::new()
                        } else {
                            format!(", running {scripts}")
                        };
                        info(format!(
                            "{}: {status} on {}{running}",
                            config.name, config.server
                        ));
                    }
                }
                Input::Scripts => {
                    for name in self.store.list_scripts()? {
                        info(name);
                    }
                }
                Input::Message(text) => {
                    if !self.tell_scripts(bot, &bots, text) {
                        return Err(Error::invalid(
                            "No running script listens to the console. \
                             Write say before it to chat, or help to see the commands.",
                        ));
                    }
                }
            }
            Ok(())
        };
        if let Err(e) = run() {
            self.console.log(LogKind::Error, e.to_string(), None);
        }
        Ok(())
    }

    fn find_script(&self, name: &str) -> Result<String> {
        let scripts = self.store.list_scripts()?;
        scripts
            .into_iter()
            .find(|s| s.eq_ignore_ascii_case(name))
            .ok_or_else(|| Error::invalid(format!("There is no script called \"{name}\".")))
    }

    /// Leaves every server, waiting so that none sees a dropped connection.
    pub fn shut_down(&self) {
        self.stop_global(None);
        let threads: Vec<_> = self
            .bots
            .read()
            .iter()
            .filter(|b| b.is_active())
            .cloned()
            .map(|b| thread::spawn(move || b.shut_down()))
            .collect();
        for thread in threads {
            let _ = thread.join();
        }
        // The scripts for all bots may still be changing variables.
        for _ in 0..50 {
            if self.global.lock().is_empty() {
                break;
            }
            thread::sleep(Duration::from_millis(20));
        }
        self.store.variables().save();
    }
}

fn validate(config: &mut BotConfig) -> Result<()> {
    config.name = config.name.trim().to_owned();
    config.server = config.server.trim().to_owned();
    if config.name.is_empty() || config.name.chars().count() > 40 {
        return Err(Error::invalid(
            "Give the bot a name of up to 40 characters.",
        ));
    }
    let (host, port) = config
        .server
        .split_once(':')
        .unwrap_or((&config.server, "25565"));
    let host_ok = !host.is_empty()
        && host
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || ".-_".contains(c));
    if !host_ok || port.parse::<u16>().is_err() {
        return Err(Error::invalid(
            "Enter the server like play.example.com or play.example.com:25565.",
        ));
    }
    match &mut config.login {
        Login::Offline { username } => {
            *username = username.trim().to_owned();
            check_username(username)
        }
        Login::Microsoft { account } if account.is_empty() => {
            Err(Error::invalid("Choose a Microsoft account."))
        }
        Login::Microsoft { .. } => Ok(()),
    }
}

fn check_username(name: &str) -> Result<()> {
    let ok = (1..=16).contains(&name.len())
        && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
    if ok {
        Ok(())
    } else {
        Err(Error::invalid(
            "Minecraft usernames use letters, numbers and _, up to 16 characters.",
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config(server: &str, username: &str) -> BotConfig {
        BotConfig {
            id: String::new(),
            name: " Miner ".into(),
            server: server.into(),
            login: Login::Offline {
                username: username.into(),
            },
            auto_reconnect: false,
            minecraft_version: None,
        }
    }

    fn manager(dir: &std::path::Path) -> Manager {
        Manager::new(Store::open(dir).unwrap(), Arc::new(|_| {})).unwrap()
    }

    #[test]
    fn bots_are_saved_changed_and_deleted() {
        let dir = tempfile::tempdir().unwrap();
        let mut saved = manager(dir.path())
            .save_bot(config("localhost", "Miner"))
            .unwrap();
        assert_eq!(saved.name, "Miner");
        saved.name = "Digger".into();
        let again = manager(dir.path());
        again.save_bot(saved.clone()).unwrap();
        assert_eq!(again.bots()[0].0, saved);
        again.delete_bot(&saved.id).unwrap();
        assert!(manager(dir.path()).bots().is_empty());
    }

    #[test]
    fn bad_servers_and_names_are_refused() {
        let dir = tempfile::tempdir().unwrap();
        let m = manager(dir.path());
        for server in ["", "a b", "host:notaport", "http://x", "host:99999"] {
            assert!(m.save_bot(config(server, "Ok")).is_err(), "{server}");
        }
        for name in ["", "has space", "waytoolongforminecraft", "a\"b"] {
            assert!(m.save_bot(config("localhost", name)).is_err(), "{name}");
        }
        assert!(m.save_bot(config("play.example.com:25570", "Ok_1")).is_ok());
    }

    #[test]
    fn scripts_need_a_connected_bot() {
        let dir = tempfile::tempdir().unwrap();
        let m = manager(dir.path());
        let bot = m.save_bot(config("localhost", "Ok")).unwrap();
        let error = m.run_script(&bot.id, "Find a block").unwrap_err();
        assert_eq!(error.to_string(), "Connect the bot first.");
    }

    #[test]
    fn quick_actions_are_valid_scripts() {
        let go = QuickAction::GoTo {
            x: -5,
            y: 64,
            z: i32::MIN,
        };
        let follow = QuickAction::Follow {
            player: "Steve_1".into(),
        };
        for action in [go, follow] {
            crate::check_syntax(&action.script().unwrap().1, &[]).unwrap();
        }
    }

    #[test]
    fn follow_cannot_inject_script() {
        let action = QuickAction::Follow {
            player: "x\"\nsay \"hi".into(),
        };
        assert!(action.script().is_err());
    }

    /// Nothing listens on port 1, so this exercises the failure path for real.
    #[test]
    fn a_failed_connection_is_reported() {
        let dir = tempfile::tempdir().unwrap();
        let m = manager(dir.path());
        let bot = m.save_bot(config("127.0.0.1:1", "Ok")).unwrap();
        m.connect(&bot.id).unwrap();
        for _ in 0..200 {
            let snapshot = m.bots()[0].1.clone();
            if snapshot.status == Status::Offline {
                assert!(snapshot.detail.unwrap().starts_with("Couldn't connect"));
                return;
            }
            thread::sleep(std::time::Duration::from_millis(50));
        }
        panic!("still connecting after 10 seconds: {:?}", m.log(&bot.id));
    }

    #[test]
    fn closing_the_app_keeps_the_variables() {
        let dir = tempfile::tempdir().unwrap();
        let m = manager(dir.path());
        let variables = m.store.variables();
        variables
            .change("x", |v| v.set("x", crate::script::number(5.0)))
            .unwrap();
        m.shut_down();
        let again = manager(dir.path());
        let kept = again.store.variables().read(|v| v.get("x").is_some());
        assert!(kept);
    }
}
