//! Signs a bot in to a server behind ViaProxy.
//!
//! ViaProxy talks to the server, but only the bot has its Microsoft account. So
//! ViaProxy's OpenAuthMod add-on asks the bot, with a question on the `oam:join`
//! channel, to tell Mojang that it is joining. The access token stays here.
//!
//! Servers can send such questions too. A bad one could pass on the question of
//! another server and use the answer to join there as the bot. ViaProxy writes a
//! line to its log just before it asks, so that has to be there, and there may
//! never be a second question.

use std::{
    io::Cursor,
    sync::{
        Arc,
        atomic::{AtomicU32, Ordering},
        mpsc,
    },
    time::Duration,
};

use azalea::{
    app::Update,
    auth::sessionserver::ClientSessionServerError,
    buf::AzBuf,
    ecs::{
        entity::Entity,
        message::MessageMutator,
        resource::Resource,
        schedule::{IntoScheduleConfigs, Schedules},
        system::{Commands, ResMut},
        world::World,
    },
    login::{IsAuthenticated, reply_to_custom_queries},
    packet::login::{ReceiveCustomQueryEvent, SendLoginPacketEvent},
    prelude::Account,
    protocol::packets::login::ServerboundCustomQueryAnswer,
};
use parking_lot::Mutex;
use tokio::{
    runtime::Handle,
    time::{Instant, sleep},
};

use crate::translator::Line;

const CHANNEL: &str = "oam:join";
/// How long ViaProxy's log may be behind. The add-on gives up after 6 seconds.
const LOG_DELAY: Duration = Duration::from_secs(2);
/// ViaProxy's own question comes right after its line in the log. When it was
/// the server that asked first, this is enough to see both.
const SECOND_QUESTION: Duration = Duration::from_millis(700);

/// Why signing in didn't work, if it didn't.
pub type Problem = Arc<Mutex<Option<String>>>;

struct Answer {
    bot: Entity,
    question: u32,
    signed_in: bool,
}

#[derive(Resource)]
struct SignIn {
    account: Account,
    line: Arc<Line>,
    questions: Arc<AtomicU32>,
    problem: Problem,
    runtime: Handle,
    send: mpsc::Sender<Answer>,
    answers: Mutex<mpsc::Receiver<Answer>>,
}

/// Lets a bot answer ViaProxy. Call it before the bot connects.
pub fn install(world: &mut World, account: Account, line: Arc<Line>) -> Problem {
    let problem = Problem::default();
    let (send, answers) = mpsc::channel();
    world.insert_resource(SignIn {
        account,
        line,
        questions: Default::default(),
        problem: problem.clone(),
        runtime: Handle::current(),
        send,
        answers: answers.into(),
    });
    world
        .resource_mut::<Schedules>()
        .add_systems(Update, answer.before(reply_to_custom_queries));
    problem
}

fn answer(
    mut commands: Commands,
    mut questions: MessageMutator<ReceiveCustomQueryEvent>,
    state: ResMut<SignIn>,
) {
    for question in questions.read() {
        if question.packet.identifier.to_string() != CHANNEL {
            continue;
        }
        // Azalea would say that it doesn't know this channel.
        question.disabled = true;
        let bot = question.entity;
        let id = question.packet.transaction_id;
        let hash =
            String::azalea_read(Default::default(), &mut Cursor::new(&*question.packet.data));
        let first = state.questions.fetch_add(1, Ordering::SeqCst) == 0;
        let (account, line) = (state.account.clone(), state.line.clone());
        let (count, problem) = (state.questions.clone(), state.problem.clone());
        let send = state.send.clone();
        state.runtime.spawn(async move {
            let result = match hash {
                Ok(hash) if first => sign_in(&account, &hash, &line, &count).await,
                _ => Err(suspicious()),
            };
            let signed_in = result.is_ok();
            if let Err(e) = result {
                *problem.lock() = Some(e);
            }
            let _ = send.send(Answer {
                bot,
                question: id,
                signed_in,
            });
        });
    }
    for answer in state.answers.lock().try_iter() {
        commands.trigger(SendLoginPacketEvent::new(
            answer.bot,
            ServerboundCustomQueryAnswer {
                transaction_id: answer.question,
                data: Some(vec![u8::from(answer.signed_in)].into()),
            },
        ));
        if answer.signed_in {
            // Makes Azalea sign chat messages, which many servers want.
            commands.entity(answer.bot).insert(IsAuthenticated);
        }
    }
}

fn suspicious() -> String {
    "The server asked for this account's sign-in in a way that isn't safe, so the bot didn't join."
        .into()
}

async fn sign_in(
    account: &Account,
    hash: &str,
    line: &Line,
    questions: &AtomicU32,
) -> Result<(), String> {
    if account.access_token().is_none() {
        return Err("This server only lets in bots with a Microsoft account.".into());
    }
    is_genuine(line, questions).await?;
    let result = match account.join(hash, None).await {
        Err(
            ClientSessionServerError::InvalidSession | ClientSessionServerError::ForbiddenOperation,
        ) => {
            account
                .refresh()
                .await
                .map_err(|e| format!("Couldn't sign in to {}: {e}", account.username()))?;
            account.join(hash, None).await
        }
        result => result,
    };
    result.map_err(|e| format!("Couldn't sign in to {}: {e}", account.username()))
}

/// Whether ViaProxy asked, and nobody else did.
async fn is_genuine(line: &Line, questions: &AtomicU32) -> Result<(), String> {
    let deadline = Instant::now() + LOG_DELAY;
    while line.sign_ins() == 0 {
        if Instant::now() > deadline {
            return Err(suspicious());
        }
        sleep(Duration::from_millis(20)).await;
    }
    sleep(SECOND_QUESTION).await;
    if line.sign_ins() == 1 && questions.load(Ordering::SeqCst) == 1 {
        Ok(())
    } else {
        Err(suspicious())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check(before: u32, after: u32, questions: u32) -> bool {
        tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .start_paused(true)
            .build()
            .unwrap()
            .block_on(async {
                let line = Line::for_test(before);
                let count = AtomicU32::new(1);
                let (result, ()) = tokio::join!(is_genuine(&line, &count), async {
                    sleep(Duration::from_millis(300)).await;
                    line.set_for_test(after);
                    count.store(questions, Ordering::SeqCst);
                });
                result.is_ok()
            })
    }

    #[test]
    fn only_viaproxys_own_question_is_answered() {
        assert!(check(1, 1, 1));
        // The log may be a little late.
        assert!(check(0, 1, 1));
        // The server asked, and ViaProxy knows nothing about it.
        assert!(!check(0, 0, 1));
        // The server asked first, and then ViaProxy did.
        assert!(!check(0, 1, 2));
        assert!(!check(1, 1, 2));
        assert!(!check(1, 2, 1));
    }
}
