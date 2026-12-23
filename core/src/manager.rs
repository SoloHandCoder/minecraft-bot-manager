use std::{sync::Arc, thread};

use parking_lot::RwLock;
use serde::Deserialize;
use uuid::Uuid;

use crate::{auth, bot::Bot, store::Store, types::*};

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
    bots: RwLock<Vec<Arc<Bot>>>,
}

impl Manager {
    pub fn new(store: Store, sink: EventSink) -> Result<Self> {
        auth::install_tls();
        let bots = store
            .load_bots()?
            .into_iter()
            .map(|config| Bot::new(config, store.clone(), sink.clone()))
            .collect();
        Ok(Self {
            store,
            sink,
            bots: RwLock::new(bots),
        })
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
            bots.push(Bot::new(
                config.clone(),
                self.store.clone(),
                self.sink.clone(),
            ));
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

    pub fn stop_script(&self, id: &str) -> Result<()> {
        self.bot(id)?.stop_script();
        Ok(())
    }

    /// Leaves every server, waiting so that none sees a dropped connection.
    pub fn shut_down(&self) {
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
            crate::check_syntax(&action.script().unwrap().1).unwrap();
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
        panic!("still connecting after 10 seconds");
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
