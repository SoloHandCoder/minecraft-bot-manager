use std::sync::Arc;

use serde::{Deserialize, Serialize};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{0}")]
    Invalid(String),
    #[error("Couldn't read or write {path}: {source}")]
    Io {
        path: String,
        source: std::io::Error,
    },
    #[error("{path} is damaged, so it was left untouched: {source}")]
    Damaged {
        path: String,
        source: serde_json::Error,
    },
    #[error("Microsoft sign-in failed: {0}")]
    SignIn(String),
}

impl Error {
    pub fn invalid(message: impl Into<String>) -> Self {
        Self::Invalid(message.into())
    }
}

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Login {
    /// Only works on servers with `online-mode=false`.
    Offline { username: String },
    /// `account` is the Minecraft UUID of a signed-in account.
    Microsoft { account: String },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BotConfig {
    /// Empty when the bot has not been saved yet.
    #[serde(default)]
    pub id: String,
    pub name: String,
    pub server: String,
    pub login: Login,
    #[serde(default)]
    pub auto_reconnect: bool,
    /// Such as `1.21.4`. The one from the settings if there is none.
    #[serde(default)]
    pub minecraft_version: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub minecraft_version: String,
    pub auto_update: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            minecraft_version: crate::MINECRAFT_VERSION.into(),
            auto_update: true,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScriptMode {
    /// A copy runs on each bot.
    #[default]
    Each,
    /// One copy hears every bot and names the one it means.
    Global,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ScriptSettings {
    pub mode: ScriptMode,
    /// Runs when a bot joins, or when the app opens if it is for all bots.
    pub auto_start: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    #[default]
    Offline,
    Connecting,
    Online,
    Reconnecting,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct ItemView {
    pub slot: usize,
    pub name: String,
    pub count: i32,
}

/// Everything the window shows about a bot that changes while it plays.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Snapshot {
    pub id: String,
    pub status: Status,
    /// Why the bot is offline or reconnecting.
    pub detail: Option<String>,
    pub health: f32,
    pub food: u32,
    pub level: u32,
    pub position: Option<[f64; 3]>,
    pub dimension: Option<String>,
    pub players: Vec<String>,
    pub inventory: Vec<ItemView>,
    pub held_slot: u8,
    /// Names of the running scripts.
    pub scripts: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum LogKind {
    Info,
    Chat,
    Script,
    Error,
    /// What the user typed in the console.
    Input,
}

#[derive(Clone, Debug, Serialize)]
pub struct LogLine {
    /// Milliseconds since the UNIX epoch.
    pub at: u64,
    pub kind: LogKind,
    pub text: String,
    /// The script that printed it.
    pub script: Option<String>,
}

/// A line of the console, which shows every bot.
#[derive(Clone, Debug, Serialize)]
pub struct ConsoleLine {
    #[serde(flatten)]
    pub line: LogLine,
    /// None if it is about the app, or from a script for all bots.
    pub bot: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum CoreEvent {
    Snapshot {
        snapshot: Snapshot,
    },
    Log {
        bot: String,
        line: LogLine,
    },
    Console {
        line: ConsoleLine,
    },
    /// The scripts for all bots that are running now.
    Scripts {
        global: Vec<String>,
    },
}

pub type EventSink = Arc<dyn Fn(CoreEvent) + Send + Sync>;
