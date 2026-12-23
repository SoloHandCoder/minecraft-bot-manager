//! The console: one log for all bots, and the commands typed below it.

use std::{collections::VecDeque, sync::Arc, time::SystemTime};

use parking_lot::Mutex;

use crate::types::*;

const LINES: usize = 5000;

pub struct Console {
    lines: Mutex<VecDeque<ConsoleLine>>,
    sink: EventSink,
}

impl Console {
    pub fn new(sink: EventSink) -> Arc<Self> {
        Arc::new(Self {
            lines: Default::default(),
            sink,
        })
    }

    pub fn lines(&self) -> Vec<ConsoleLine> {
        self.lines.lock().iter().cloned().collect()
    }

    /// Passes events on, and copies what bots log.
    pub fn listen(self: &Arc<Self>) -> EventSink {
        let console = self.clone();
        Arc::new(move |event| {
            if let CoreEvent::Log { bot, line } = &event {
                console.push(ConsoleLine {
                    line: line.clone(),
                    bot: Some(bot.clone()),
                });
            }
            (console.sink)(event);
        })
    }

    /// What the user typed, for one bot or for all.
    pub fn input(&self, bot: Option<&str>, text: &str) {
        self.push(ConsoleLine {
            line: LogLine::now(LogKind::Input, text, None),
            bot: bot.map(str::to_owned),
        });
    }

    pub fn log(&self, kind: LogKind, text: impl Into<String>, script: Option<String>) {
        self.push(ConsoleLine {
            line: LogLine::now(kind, text, script),
            bot: None,
        });
    }

    fn push(&self, line: ConsoleLine) {
        let mut lines = self.lines.lock();
        if lines.len() == LINES {
            lines.pop_front();
        }
        lines.push_back(line.clone());
        // Sent while locked so lines arrive in the order they were stored.
        (self.sink)(CoreEvent::Console { line });
    }

    pub fn scripts_changed(&self, global: Vec<String>) {
        (self.sink)(CoreEvent::Scripts { global });
    }
}

impl LogLine {
    pub fn now(kind: LogKind, text: impl Into<String>, script: Option<String>) -> Self {
        Self {
            at: SystemTime::now()
                .duration_since(SystemTime::UNIX_EPOCH)
                .map_or(0, |d| d.as_millis() as u64),
            kind,
            text: text.into(),
            script,
        }
    }
}

/// What a line typed in the console asks for.
#[derive(Debug, PartialEq)]
pub enum Input<'a> {
    Help,
    /// Also server commands, which start with `/`.
    Say(&'a str),
    Connect,
    Disconnect,
    Run(&'a str),
    Stop(&'a str),
    Bots,
    Scripts,
    /// For scripts, with `on console message:`.
    Message(&'a str),
}

impl<'a> Input<'a> {
    pub fn read(text: &'a str) -> Self {
        let (word, rest) = text.split_once(char::is_whitespace).unwrap_or((text, ""));
        let rest = rest.trim();
        match (word.to_lowercase().as_str(), rest) {
            _ if text.starts_with('/') => Self::Say(text),
            ("say", rest) if !rest.is_empty() => Self::Say(rest),
            ("run", rest) if !rest.is_empty() => Self::Run(rest),
            ("stop", rest) => Self::Stop(rest),
            ("help", "") => Self::Help,
            ("connect", "") => Self::Connect,
            ("disconnect", "") => Self::Disconnect,
            ("bots", "") => Self::Bots,
            ("scripts", "") => Self::Scripts,
            _ => Self::Message(text),
        }
    }
}

pub const HELP: &[&str] = &[
    "say <text>: chat as the bot",
    "/<command>: run a server command",
    "connect, disconnect: join or leave the server",
    "run <script>, stop, stop <script>",
    "bots, scripts: list them",
    "Anything else goes to your scripts, which hear it with on console message:",
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn input_is_understood() {
        assert_eq!(Input::read("say hi  there"), Input::Say("hi  there"));
        assert_eq!(Input::read("/home base"), Input::Say("/home base"));
        assert_eq!(Input::read("RUN Find a block"), Input::Run("Find a block"));
        assert_eq!(Input::read("stop"), Input::Stop(""));
        assert_eq!(
            Input::read("connect the pipes"),
            Input::Message("connect the pipes")
        );
        assert_eq!(Input::read("give 5 dirt"), Input::Message("give 5 dirt"));
    }

    #[test]
    fn the_console_forgets_old_lines() {
        let console = Console::new(Arc::new(|_| {}));
        for i in 0..LINES + 10 {
            console.log(LogKind::Info, i.to_string(), None);
        }
        let lines = console.lines();
        assert_eq!(lines.len(), LINES);
        assert_eq!(lines[0].line.text, "10");
    }
}
