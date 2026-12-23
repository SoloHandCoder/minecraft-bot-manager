//! Runs what a script does with one bot or another.

use std::{
    any::Any,
    panic::{AssertUnwindSafe, resume_unwind},
    task::{Context, Poll},
};

use futures::{FutureExt, future::join_all};
use tokio_util::sync::CancellationToken;

use super::{move_run::Moves, *};
use crate::script::{team::Who, value::BotName};

/// A bot while a script uses it.
pub struct Seat<B> {
    pub who: Who,
    pub body: B,
    pub left: CancellationToken,
    pub moves: Rc<Moves>,
}

impl<B: Clone> Clone for Seat<B> {
    fn clone(&self) -> Self {
        Self {
            who: self.who.clone(),
            body: self.body.clone(),
            left: self.left.clone(),
            moves: self.moves.clone(),
        }
    }
}

/// Thrown where a bot is needed and the script hasn't said which.
struct NoBot;

const NO_BOT: &str = "say which bot, as this script runs once for all of them: \
                      as event-bot: or make bot named \"Miner\" jump";

/// Work that is done as one bot. Everything a script does shares a thread, so
/// the current bot is switched each time this goes on.
struct AsBot<'a, B, W> {
    current: &'a RefCell<Option<Seat<B>>>,
    seat: Option<Seat<B>>,
    work: Pin<Box<W>>,
}

struct SwitchBack<'a, B>(&'a RefCell<Option<Seat<B>>>, Option<Option<Seat<B>>>);

impl<B> Drop for SwitchBack<'_, B> {
    fn drop(&mut self) {
        if let Some(before) = self.1.take() {
            self.0.replace(before);
        }
    }
}

impl<B: Clone + Unpin, W: Future> Future for AsBot<'_, B, W> {
    type Output = W::Output;

    fn poll(self: Pin<&mut Self>, context: &mut Context) -> Poll<W::Output> {
        let this = self.get_mut();
        let before = this.current.replace(this.seat.clone());
        let _back = SwitchBack(this.current, Some(before));
        this.work.as_mut().poll(context)
    }
}

impl<'p, W: Team> Run<'p, W> {
    /// The bot that the script is using now.
    pub(super) fn body(&self) -> W::Bot {
        match &*self.current.borrow() {
            Some(seat) => seat.body.clone(),
            None => resume_unwind(Box::new(NoBot)),
        }
    }

    pub(super) fn moves(&self) -> Rc<Moves> {
        match &*self.current.borrow() {
            Some(seat) => seat.moves.clone(),
            None => resume_unwind(Box::new(NoBot)),
        }
    }

    pub(super) fn seat_now(&self) -> Option<Seat<W::Bot>> {
        self.current.borrow().clone()
    }

    /// Turns a missing bot into a failure of the line that needed it.
    pub(super) async fn guard<V>(&self, work: impl Future<Output = Did<V>>) -> Did<V> {
        let result = AssertUnwindSafe(work).catch_unwind().await;
        result.unwrap_or_else(|thrown: Box<dyn Any + Send>| {
            if thrown.is::<NoBot>() {
                return Err(NO_BOT.into());
            }
            match self.seat_now() {
                Some(seat) if seat.left.is_cancelled() => Err(gone(&seat.who)),
                _ => resume_unwind(thrown),
            }
        })
    }

    /// Does something as this bot, or gives `None` if the bot leaves.
    pub(super) async fn within<V>(
        &self,
        seat: Option<Seat<W::Bot>>,
        work: impl Future<Output = V>,
    ) -> Option<V> {
        let left = seat.as_ref().map(|s| s.left.clone());
        let work = AsBot {
            current: &self.current,
            seat,
            work: Box::pin(work),
        };
        let Some(left) = left else {
            return Some(work.await);
        };
        tokio::select! {
            biased;
            () = left.cancelled() => None,
            done = work => Some(done),
        }
    }

    pub(super) fn forget_bots(&self) {
        self.seats.borrow_mut().retain(|s| !s.left.is_cancelled());
        self.team.forget();
    }

    pub(super) fn seat(&self, id: &str) -> Option<Seat<W::Bot>> {
        self.forget_bots();
        if let Some(seat) = self.seats.borrow().iter().find(|s| s.who.id == id) {
            return Some(seat.clone());
        }
        let who = self.team.bots().into_iter().find(|b| b.id == id)?;
        let (body, left) = self.team.join(id)?;
        let seat = Seat {
            who,
            body,
            left,
            moves: Default::default(),
        };
        self.seats.borrow_mut().push(seat.clone());
        Some(seat)
    }

    /// Finds a bot by its name in the app or in the game.
    fn named(&self, name: &str) -> Option<Who> {
        let bots = self.team.bots();
        let find = |of: fn(&Who) -> &str| {
            let mut bots = bots.iter();
            bots.find(|b| of(b).eq_ignore_ascii_case(name)).cloned()
        };
        find(|b| &b.name).or_else(|| find(|b| &b.username))
    }

    fn seat_of(&self, value: &Value) -> Did<Seat<W::Bot>> {
        let id = match value {
            Value::Bot(bot) => Some(bot.id.clone()),
            Value::Text(name) => self.named(name).map(|w| w.id),
            Value::Entity(e) if e.kind == "player" => {
                let name = e.name.as_deref().unwrap_or_default();
                self.named(name).map(|w| w.id)
            }
            _ => return Err(missing(value, "a bot")),
        };
        id.and_then(|id| self.seat(&id))
            .ok_or_else(|| format!("there is no bot called {value} online"))
    }

    async fn seats_of(&self, bots: &Expr, frame: &Frame) -> Did<Vec<Seat<W::Bot>>> {
        let bots = match self.eval(bots, frame).await? {
            Value::List(list) => list,
            one => vec![one],
        };
        bots.iter().map(|b| self.seat_of(b)).collect()
    }

    pub(super) async fn team_line(&self, line: &TeamStatement, frame: &Frame) -> Did<Flow> {
        match line {
            TeamStatement::As(bots, body) => {
                for seat in self.seats_of(bots, frame).await? {
                    let who = seat.who.clone();
                    let flow = self.within(Some(seat), self.lines(body, frame)).await;
                    match flow {
                        None => return Err(gone(&who)),
                        Some(Flow::Next | Flow::EndSection) => {}
                        Some(flow) => return Ok(after_if(flow)),
                    }
                }
            }
            // One effect needs no turns, so all bots can do it at once.
            TeamStatement::Make(bots, effect) => {
                let seats = self.seats_of(bots, frame).await?;
                let several = seats.len() > 1;
                let work = seats.into_iter().map(|seat| async {
                    let who = seat.who.clone();
                    let done = self.guard(self.line(effect, frame));
                    match self.within(Some(seat), done).await {
                        None => Err(gone(&who)),
                        Some(Err(e)) if several => Err(format!("{}: {e}", who.name)),
                        Some(done) => done,
                    }
                });
                // Boxed, as an effect can be a function with more of these.
                let work: Later<Vec<Did<Flow>>> = Box::pin(join_all(work));
                let mut last = Flow::Next;
                for done in work.await {
                    last = done?;
                }
                return Ok(last);
            }
        }
        Ok(Flow::Next)
    }

    pub(super) async fn team_value(&self, expr: &TeamExpr, frame: &Frame) -> Did<Value> {
        let bot = |who: Who| {
            Value::Bot(Box::new(BotName {
                id: who.id,
                name: who.name,
            }))
        };
        Ok(match expr {
            TeamExpr::Event => frame.bot.clone().map_or(Value::None, bot),
            TeamExpr::Current => self.seat_now().map_or(Value::None, |s| bot(s.who)),
            TeamExpr::All => Value::List(self.team.bots().into_iter().map(bot).collect()),
            TeamExpr::Named(name) => {
                let name = self.eval(name, frame).await?.to_string();
                self.named(&name).map_or(Value::None, bot)
            }
        })
    }

    /// Such as `health of {bot}`.
    pub(super) async fn prop_of_bot(&self, prop: Prop, bot: &Value) -> Did<Value> {
        let seat = self.seat_of(bot)?;
        let who = seat.who.clone();
        let value = self.within(Some(seat), async { self.bot_prop(prop) });
        value.await.unwrap_or_else(|| Err(gone(&who)))
    }
}

fn gone(who: &Who) -> String {
    format!("{} left the server", who.name)
}
