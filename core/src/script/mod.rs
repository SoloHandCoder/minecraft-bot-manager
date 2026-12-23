//! Scripts in plain English, in the style of Skript.
//!
//! Each script runs on its own thread, so one that never pauses can't freeze
//! the bot it controls, and can always be stopped.

mod act_ast;
mod args;
mod ast;
mod data_ast;
mod groups;
mod interp;
mod item;
mod lexer;
mod light;
mod move_ast;
mod names;
mod near;
mod parser;
mod team;
mod time;
mod value;
mod vars;
mod watch;
mod world;

use std::{sync::Arc, thread, time::Duration};

use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

pub use interp::GameEvent;
pub use team::{Roster, Said, Who};
pub use vars::Variables;
pub use watch::{Watch, Watcher};

use crate::types::LogKind;
use team::{Ears, RealTeam, Team};

/// Functions that call each other go deep into the stack.
const STACK: usize = 64 * 1024 * 1024;

pub type Print = Arc<dyn Fn(String) + Send + Sync>;

pub struct RunningScript {
    pub name: String,
    pub stop: CancellationToken,
    console: mpsc::UnboundedSender<Said>,
    ears: Arc<Ears>,
}

impl RunningScript {
    /// Passes on a line from the console, and says whether it was listening.
    pub fn tell(&self, said: Said) -> bool {
        self.ears.hears(&said.text) && self.console.send(said).is_ok()
    }
}

#[derive(Debug, PartialEq)]
pub enum Outcome {
    Finished,
    Stopped,
    Failed(String),
}

impl Outcome {
    pub fn describe(&self, name: &str) -> (LogKind, String) {
        match self {
            Self::Finished => (LogKind::Info, format!("Finished \"{name}\"")),
            Self::Stopped => (LogKind::Info, format!("Stopped \"{name}\"")),
            Self::Failed(e) => (LogKind::Error, format!("\"{name}\" failed: {e}")),
        }
    }
}

/// Reports the first mistake, with its line number.
///
/// Others are the names and sources of the scripts whose functions it can use.
pub fn check_syntax(source: &str, others: &[(String, String)]) -> Result<(), String> {
    parser::parse(source, others).map(|_| ())
}

/// Where a script runs and what it can use.
pub struct Setting {
    /// The bot it runs as, or `None` if it runs once for all of them.
    pub own: Option<String>,
    pub roster: Arc<Roster>,
    /// The names and sources of the scripts whose functions it can use.
    pub others: Vec<(String, String)>,
    pub variables: Arc<Variables>,
    pub print: Print,
}

pub fn start(
    name: &str,
    source: &str,
    setting: Setting,
    done: impl FnOnce(Outcome) + Send + 'static,
) -> RunningScript {
    let (console, said) = mpsc::unbounded_channel();
    let running = RunningScript {
        name: name.to_owned(),
        stop: CancellationToken::new(),
        console,
        ears: Default::default(),
    };
    let (stop, ears) = (running.stop.clone(), running.ears.clone());
    let source = source.to_owned();
    thread::Builder::new()
        .name("script".into())
        .stack_size(STACK)
        .spawn(move || {
            let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                let team = RealTeam {
                    own: setting.own,
                    roster: setting.roster,
                    print: setting.print,
                    said: said.into(),
                    ears,
                    used: Default::default(),
                };
                let outcome = run(&source, &setting.others, &stop, &team, &setting.variables);
                // Don't leave a bot walking or digging.
                team.finish();
                outcome
            }))
            .unwrap_or_else(|_| Outcome::Failed("the bot lost its connection".into()));
            done(outcome);
        })
        .expect("threads can always be created");
    running
}

fn run<W: Team>(
    source: &str,
    others: &[(String, String)],
    stop: &CancellationToken,
    team: &W,
    variables: &Arc<Variables>,
) -> Outcome {
    let program = match parser::parse(source, others) {
        Ok(program) => program,
        Err(e) => return Outcome::Failed(e),
    };
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()
        .expect("a runtime can always be created");
    let problems = || {
        if let Some(problem) = variables.take_problem() {
            team.log(problem);
        }
    };
    let watch_problems = async {
        loop {
            problems();
            tokio::time::sleep(Duration::from_secs(5)).await;
        }
    };
    let outcome = runtime.block_on(async {
        tokio::select! {
            () = stop.cancelled() => Outcome::Stopped,
            () = watch_problems => unreachable!("it never ends"),
            () = interp::run(&program, team, variables) => Outcome::Finished,
        }
    });
    problems();
    outcome
}

#[cfg(test)]
pub(crate) fn number(n: f64) -> value::Value {
    value::Value::Number(n)
}
