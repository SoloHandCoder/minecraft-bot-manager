//! The bots a script can use.
//!
//! A script runs either as one of the bots or for all of them. Both kinds can
//! name any bot that is online, such as `bot named "Miner"`.

use std::{
    cell::{Cell, RefCell},
    ops::Deref,
    rc::Rc,
    sync::{
        Arc,
        atomic::{AtomicU8, Ordering},
    },
};

use parking_lot::Mutex;
use tokio::sync::{Mutex as AsyncMutex, mpsc, watch};
use tokio_util::sync::CancellationToken;

use super::{Print, interp::Body, world::BotBody};
use crate::bot::Session;

#[derive(Clone)]
struct Member {
    who: Who,
    session: Session,
    left: CancellationToken,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Who {
    pub id: String,
    /// The name in the app.
    pub name: String,
    /// The name in the game.
    pub username: String,
}

/// The bots that are online now.
#[derive(Default)]
pub struct Roster {
    members: Mutex<Vec<Member>>,
    changes: watch::Sender<()>,
}

impl Roster {
    pub fn join(&self, who: Who, session: Session) {
        let mut members = self.members.lock();
        members.retain(|m| m.who.id != who.id);
        members.push(Member {
            who,
            session,
            left: CancellationToken::new(),
        });
        self.changes.send_replace(());
    }

    /// Scripts let go of the bot soon after this.
    pub fn leave(&self, id: &str) -> bool {
        let mut members = self.members.lock();
        let Some(at) = members.iter().position(|m| m.who.id == id) else {
            return false;
        };
        members.remove(at).left.cancel();
        self.changes.send_replace(());
        true
    }
}

/// A line from the console.
pub struct Said {
    pub text: String,
    /// The bot it was meant for, or `None` for all.
    pub bot: Option<String>,
}

/// What a script listens to in the console.
#[derive(Default)]
pub struct Ears(AtomicU8);

impl Ears {
    pub fn listen(&self, messages: bool, commands: bool) {
        let ears = u8::from(messages) | u8::from(commands) << 1;
        self.0.store(ears, Ordering::Relaxed);
    }

    pub fn hears(&self, text: &str) -> bool {
        let ears = self.0.load(Ordering::Relaxed);
        ears & 1 != 0 || (ears & 2 != 0 && text.starts_with('!'))
    }
}

/// Where a script gets its bots from.
#[allow(async_fn_in_trait)] // Scripts run on one thread, so `Send` isn't needed.
pub trait Team {
    type Bot: Clone + Unpin + Deref<Target: Body>;

    /// The bot it runs as, or `None` if it runs for all.
    fn own(&self) -> Option<String>;
    fn bots(&self) -> Vec<Who>;
    /// The bot, and a token that is cancelled when it leaves.
    fn join(&self, id: &str) -> Option<(Self::Bot, CancellationToken)>;
    /// Lets go of the bots that left.
    fn forget(&self);
    fn changes(&self) -> watch::Receiver<()>;
    async fn said(&self) -> Said;
    fn ears(&self) -> &Ears;
    fn log(&self, text: String);
}

pub struct RealTeam {
    pub own: Option<String>,
    pub roster: Arc<Roster>,
    pub print: Print,
    pub said: AsyncMutex<mpsc::UnboundedReceiver<Said>>,
    pub ears: Arc<Ears>,
    pub used: RefCell<Vec<(Rc<BotBody>, CancellationToken)>>,
}

impl RealTeam {
    /// Doesn't leave any bot walking or digging.
    pub fn finish(&self) {
        self.forget();
        let any = Cell::new(false);
        for (body, _) in &*self.used.borrow() {
            body.finish();
            any.set(true);
        }
        if any.get() {
            BotBody::settle();
        }
    }
}

impl Team for RealTeam {
    type Bot = Rc<BotBody>;

    fn own(&self) -> Option<String> {
        self.own.clone()
    }

    fn bots(&self) -> Vec<Who> {
        let members = self.roster.members.lock();
        members.iter().map(|m| m.who.clone()).collect()
    }

    fn join(&self, id: &str) -> Option<(Rc<BotBody>, CancellationToken)> {
        let member = {
            let members = self.roster.members.lock();
            members.iter().find(|m| m.who.id == id)?.clone()
        };
        let body = Rc::new(BotBody::new(member.session));
        let mut used = self.used.borrow_mut();
        used.push((body.clone(), member.left.clone()));
        Some((body, member.left))
    }

    fn forget(&self) {
        self.used
            .borrow_mut()
            .retain(|(_, left)| !left.is_cancelled());
    }

    fn changes(&self) -> watch::Receiver<()> {
        self.roster.changes.subscribe()
    }

    async fn said(&self) -> Said {
        match self.said.lock().await.recv().await {
            Some(said) => said,
            None => std::future::pending().await,
        }
    }

    fn ears(&self) -> &Ears {
        &self.ears
    }

    fn log(&self, text: String) {
        (self.print)(text);
    }
}
