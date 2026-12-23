use super::*;

struct Heard {
    /// What the script printed.
    log: Vec<String>,
    /// What each bot did.
    bots: Vec<Vec<String>>,
}

/// Runs a script with two bots, called Miner and Guard, and stops it after a
/// moment.
fn team(source: &str, for_all: bool, said: &[(&str, Option<&str>)]) -> Heard {
    team_with(source, for_all, said, vec![])
}

fn team_with(
    source: &str,
    for_all: bool,
    said: &[(&str, Option<&str>)],
    guard_events: Vec<GameEvent>,
) -> Heard {
    let (miner, guard) = (Fake::default(), Fake::default());
    guard.health.set(15.0); // This is how much is missing.
    *guard.events.borrow_mut() = guard_events.into();
    let team = FakeTeam::new(&[("Miner", &miner), ("Guard", &guard)], for_all);
    *team.said.borrow_mut() = (said.iter())
        .map(|(text, bot)| Said {
            text: text.to_string(),
            bot: bot.map(str::to_owned),
        })
        .collect();
    let stop = CancellationToken::new();
    let stopper = stop.clone();
    thread::spawn(move || {
        thread::sleep(Duration::from_millis(400));
        stopper.cancel();
    });
    let outcome = crate::script::run(source, &[], &stop, &team, &Default::default());
    assert!(!matches!(outcome, Outcome::Failed(_)), "{outcome:?}");
    Heard {
        log: team.log.take(),
        bots: vec![miner.log.take(), guard.log.take()],
    }
}

#[test]
fn a_script_for_all_bots_says_which_one_it_means() {
    let heard = team(
        "print \"%size of all bots% bots\"\nas bot named \"guard\":\n\tjump\n\tprint this bot\n\
         set {_b} to bot named \"Miner_1\"\nmake {_b} say \"hi\"\nmake all bots jump\n\
         print health of {_b}\nprint {_b}",
        true,
        &[],
    );
    assert_eq!(heard.log, ["2 bots", "Guard", "20", "Miner"]);
    assert_eq!(heard.bots[1], ["jump", "jump"]);
    assert!(heard.bots[0][0].contains("hi"), "{:?}", heard.bots[0]);
    assert_eq!(heard.bots[0].len(), 2);
}

#[test]
fn a_line_without_a_bot_fails_alone() {
    let heard = team("jump\nprint bot's health\nprint \"still here\"", true, &[]);
    assert!(
        heard.log[0].starts_with("Line 1: say which bot"),
        "{:?}",
        heard.log
    );
    assert_eq!(heard.log.last().unwrap(), "still here");
    assert!(heard.bots.iter().all(Vec::is_empty));
    let heard = team("make bot named \"Nobody\" jump", true, &[]);
    assert!(heard.log[0].contains("Line 1: "), "{:?}", heard.log);
}

#[test]
fn bots_can_be_looped_and_used_in_turn() {
    let source = "loop all bots:\n\tif health of loop-bot < 10:\n\t\tmake loop-bot jump\n\
                  \tas loop-value:\n\t\twait 10 ticks\n\t\texit loop\n\
                  as all bots:\n\tprint \"%this bot%: %bot's health%\"";
    let source = source
        .replace("10 ticks", "1 tick")
        .replace("\t\texit loop\n", "");
    let heard = team(&source, true, &[]);
    assert_eq!(heard.log, ["Miner: 20", "Guard: 5"]);
    assert_eq!(heard.bots[1], ["jump"]);
}

#[test]
fn events_come_from_every_bot() {
    let chat = GameEvent::Chat {
        sender: "Steve".into(),
        message: "hey".into(),
    };
    let source = "on chat:\n\tprint \"%event-bot% heard %message%\"\n\tjump\n\
                  \tas bot named \"Miner\":\n\t\tprint \"%event-bot% %this bot%\"";
    let heard = team_with(source, true, &[], vec![chat.clone()]);
    assert_eq!(heard.log, ["Guard heard hey", "Guard Miner"]);
    assert_eq!(heard.bots[1], ["jump"]);
    // One that runs as Miner doesn't hear Guard.
    let heard = team_with(source, false, &[], vec![chat]);
    assert!(heard.bots[1].is_empty());
}

#[test]
fn the_console_reaches_scripts() {
    let source = "on console message:\n\tset {_n} to 2nd word of message parsed as integer\n\
                  \tprint \"%event-message%: %{_n} * 2%, %event-bot%\"\n\
                  command /hop <times: integer>:\n\ttrigger:\n\t\tprint \"hop %{_times}%\"";
    let said = [
        ("give 5", None),
        ("give 6", Some("Guard")),
        ("!hop 3", None),
    ];
    let heard = team(source, true, &said);
    assert_eq!(
        heard.log,
        [
            "give 5: 10, <none>",
            "give 6: 12, Guard",
            "!hop 3: 6, <none>",
            "hop 3"
        ]
    );
    let heard = team(source, false, &said[..1]);
    assert_eq!(heard.bots[0], ["give 5: 10, Miner"]);
}

#[test]
fn scripts_say_what_they_listen_to() {
    let ears = |source: &str| {
        let fake = Fake::default();
        let team = FakeTeam::new(&[("Miner", &fake)], true);
        let stop = CancellationToken::new();
        let stopper = stop.clone();
        thread::spawn(move || {
            thread::sleep(Duration::from_millis(50));
            stopper.cancel();
        });
        crate::script::run(source, &[], &stop, &team, &Default::default());
        [team.ears.hears("hello"), team.ears.hears("!hello")]
    };
    assert_eq!(ears("on console message:\n\tprint 1"), [true, true]);
    assert_eq!(ears("command /a:\n\ttrigger:\n\t\tprint 1"), [false, true]);
    assert_eq!(ears("on chat:\n\tprint 1"), [false, false]);
}
