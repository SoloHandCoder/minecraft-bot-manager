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
mod time;
mod value;
mod vars;
mod watch;
mod world;

use std::{sync::Arc, thread, time::Duration};

use tokio_util::sync::CancellationToken;

pub use interp::GameEvent;
pub use vars::Variables;
pub use watch::{Watch, Watcher};

use crate::{bot::Session, types::LogKind};

/// Functions that call each other go deep into the stack.
const STACK: usize = 64 * 1024 * 1024;

pub type Print = Arc<dyn Fn(String) + Send + Sync>;

pub struct RunningScript {
    pub name: String,
    pub stop: CancellationToken,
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

pub fn start(
    session: Session,
    name: &str,
    source: &str,
    others: &[(String, String)],
    print: Print,
    variables: Arc<Variables>,
    done: impl FnOnce(Outcome) + Send + 'static,
) -> RunningScript {
    let stop = CancellationToken::new();
    let running = RunningScript {
        name: name.to_owned(),
        stop: stop.clone(),
    };
    let (source, others) = (source.to_owned(), others.to_vec());
    thread::Builder::new()
        .name("script".into())
        .stack_size(STACK)
        .spawn(move || {
            let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                let body = world::BotBody::new(session, print);
                let outcome = run(&source, &others, &stop, &body, &variables);
                // Don't leave the bot walking or digging.
                body.finish();
                outcome
            }))
            .unwrap_or_else(|_| Outcome::Failed("the bot lost its connection".into()));
            done(outcome);
        })
        .expect("threads can always be created");
    running
}

fn run<B: interp::Body>(
    source: &str,
    others: &[(String, String)],
    stop: &CancellationToken,
    body: &B,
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
            body.log(problem);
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
            () = interp::run(&program, body, variables) => Outcome::Finished,
        }
    });
    problems();
    outcome
}

#[cfg(test)]
pub(crate) fn number(n: f64) -> value::Value {
    value::Value::Number(n)
}
