use std::{
    cell::{Cell, RefCell},
    collections::VecDeque,
    thread,
    time::{Duration, Instant},
};

use tokio_util::sync::CancellationToken;

use super::*;
use crate::script::{Outcome, run};

#[path = "act_tests.rs"]
mod act_tests;

/// A small made-up world that writes down what a script does in it.
#[derive(Default)]
struct Fake {
    log: RefCell<Vec<String>>,
    events: RefCell<VecDeque<GameEvent>>,
    health: Cell<f64>,
    chest: RefCell<Option<Vec<(String, i32)>>>,
    act: act_tests::FakeAct,
}

impl Fake {
    fn did(&self, what: String) -> Did {
        self.log.borrow_mut().push(what);
        Ok(())
    }
}

fn entity(id: i32, kind: &str, x: f64) -> Entity {
    Entity {
        id,
        kind: kind.into(),
        name: None,
        profession: None,
        item: None,
        pos: [x, 64.0, 0.0],
    }
}

fn mobs() -> Vec<Entity> {
    vec![
        Entity {
            name: Some("Steve".into()),
            ..entity(1, "player", 3.0)
        },
        entity(2, "zombie", 5.0),
        Entity {
            item: Some(("diamond".into(), 2)),
            ..entity(3, "item", 6.0)
        },
        Entity {
            profession: Some("librarian".into()),
            ..entity(4, "villager", 10.0)
        },
        entity(5, "cow", 20.0),
    ]
}

impl Body for Fake {
    fn log(&self, text: String) {
        self.log.borrow_mut().push(text);
    }
    async fn next_event(&self) -> Option<GameEvent> {
        // Gives what an earlier event started time to finish.
        sleep(Duration::from_millis(20)).await;
        self.events.borrow_mut().pop_front()
    }
    fn username(&self) -> String {
        "Miner".into()
    }
    fn world(&self) -> Option<String> {
        Some("overworld".into())
    }
    fn position(&self) -> Option<[f64; 3]> {
        Some([0.5, 64.0, 0.5])
    }
    fn health(&self) -> Option<f64> {
        Some(20.0 - self.health.get())
    }
    fn food(&self) -> Option<f64> {
        Some(12.0)
    }
    fn level(&self) -> Option<f64> {
        Some(3.0)
    }
    fn inventory(&self) -> Vec<(String, i32)> {
        vec![
            ("oak_log".into(), 64),
            ("oak_log".into(), 6),
            ("bread".into(), 2),
        ]
    }
    fn held_item(&self) -> Option<(String, i32)> {
        Some(("bread".into(), 2))
    }
    fn has_room(&self) -> bool {
        true
    }
    fn block_at(&self, pos: [i32; 3]) -> Option<String> {
        if let Some(name) = self.act.blocks.borrow().get(&pos) {
            return Some(name.clone());
        }
        Some(if pos[1] < 64 { "stone" } else { "air" }.into())
    }
    fn find_blocks(&self, name: &str, range: f64, limit: usize) -> Vec<[i32; 3]> {
        let all = match name {
            "oak_log" => vec![[4, 64, 0], [8, 64, 0], [30, 64, 0]],
            "chest" => vec![[2, 64, 0]],
            _ => vec![],
        };
        all.into_iter()
            .filter(|p| f64::from(p[0]) <= range)
            .take(limit)
            .collect()
    }
    fn find_entities(&self, wanted: Wanted, range: f64) -> Vec<Entity> {
        mobs()
            .into_iter()
            .filter(|e| e.pos[0] <= range)
            .filter(|e| match wanted {
                Wanted::Any => true,
                Wanted::Kind(kind) => e.kind == kind,
                Wanted::Monster => e.kind == "zombie",
                Wanted::Villager(None) => e.kind == "villager",
                Wanted::Villager(job) => e.profession.as_deref() == job,
                Wanted::Dropped(_) => e.item.is_some(),
            })
            .collect()
    }
    fn find_player(&self, name: &str) -> Option<Entity> {
        mobs().into_iter().find(|e| {
            e.name
                .as_ref()
                .is_some_and(|n| n.eq_ignore_ascii_case(name))
        })
    }
    fn refresh(&self, id: i32) -> Option<Entity> {
        mobs().into_iter().find(|e| e.id == id)
    }
    fn entity_health(&self, _: i32) -> Option<f64> {
        Some(10.0)
    }
    async fn say(&self, text: &str) -> Did {
        self.did(format!("say {text}"))
    }
    async fn go_to(&self, target: &Value, _: Walk) -> Did {
        if target.kind() == Some("cow") {
            return Err("couldn't find a way there".into());
        }
        self.did(format!("go to {target}"))
    }
    async fn follow(&self, target: &Entity, distance: f64, _: Duration) -> Did {
        self.did(format!("follow {:?} {distance}", target.name))
    }
    async fn stop_moving(&self) {}
    fn jump(&self) {
        self.log("jump".into());
    }
    async fn look_at(&self, target: &Value) -> Did {
        self.did(format!("look at {target}"))
    }
    async fn mine(&self, pos: [i32; 3]) -> Did {
        self.did(format!("mine {pos:?}"))
    }
    async fn use_on(&self, target: &Value) -> Did {
        self.did(format!("use {target}"))
    }
    async fn attack(&self, target: &Entity) -> Did {
        self.did(format!("attack {}", target.kind))
    }
    async fn hold(&self, item: &str) -> Did {
        self.did(format!("hold {item}"))
    }
    async fn use_held(&self, _: Duration) -> Did {
        self.did("use held".into())
    }
    async fn drop(&self, item: Option<&str>, count: i32) -> Did<i32> {
        self.did(format!("drop {item:?} {count}"))?;
        Ok(count.min(70))
    }
    async fn open(&self, pos: [i32; 3]) -> Did {
        *self.chest.borrow_mut() = Some(vec![("iron_ingot".into(), 5)]);
        self.did(format!("open {pos:?}"))
    }
    async fn close(&self) {
        *self.chest.borrow_mut() = None;
    }
    fn chest_items(&self) -> Did<Vec<(String, i32)>> {
        self.chest
            .borrow()
            .clone()
            .ok_or_else(|| "no chest is open. Use open first".into())
    }
    async fn move_items(&self, item: Option<&str>, count: i32, taking: bool) -> Did<i32> {
        self.did(format!("move {item:?} {count} {taking}"))?;
        Ok(count.min(5))
    }
    async fn trades(&self, _: &Entity) -> Did<Vec<Trade>> {
        Ok(vec![Trade {
            result: ("bookshelf".into(), 1),
            price: ("emerald".into(), 9),
            price_b: None,
            left: 12,
        }])
    }
    async fn trade(
        &self,
        villager: &Entity,
        item: &str,
        buying: bool,
        count: i32,
        max_price: Option<i32>,
    ) -> Did<i32> {
        let job = villager.profession.as_deref().unwrap_or("?");
        self.did(format!("trade {job} {item} {buying} {count} {max_price:?}"))?;
        Ok(count)
    }
}

fn play_with(source: &str, fake: &Fake) -> Vec<String> {
    let outcome = run(source, &CancellationToken::new(), fake);
    assert_eq!(outcome, Outcome::Finished, "{source}");
    fake.log.borrow().clone()
}

fn play(source: &str) -> Vec<String> {
    play_with(source, &Fake::default())
}

/// Prints one value.
fn show(expr: &str) -> String {
    play(&format!("print {expr}")).join("\n")
}

fn check(cond: &str) -> bool {
    let log = play(&format!("if {cond}:\n\tprint \"y\"\nelse:\n\tprint \"n\""));
    assert!(log == ["y"] || log == ["n"], "{cond}: {log:?}");
    log == ["y"]
}

#[test]
fn values_read_like_english() {
    for (expr, expected) in [
        ("1 + 2 * 3", "7"),
        ("(1 + 2) * 3 - -1", "10"),
        ("2 ^ 3 ^ 2", "512"),
        ("10 / 4", "2.5"),
        ("\"a\" + 1", "a1"),
        ("90 seconds", "1.5 minutes"),
        ("bot's name", "Miner"),
        ("bot's world", "overworld"),
        ("bot's position", "0.5, 64, 0.5"),
        ("health of bot", "20"),
        ("bot's held item", "2 bread"),
        ("amount of oak logs", "70"),
        ("amount of oak logs in bot's inventory", "70"),
        ("size of all oak logs within 10 blocks", "2"),
        ("nearest oak log", "oak log"),
        ("nearest oak log's x", "4"),
        ("nearest diamond ore", "<none>"),
        ("nearest player", "Steve"),
        ("nearest villager's job", "librarian"),
        ("nearest dropped item", "2 diamond"),
        ("nearest \"cow\"", "cow"),
        ("block below bot", "stone"),
        ("round(distance to nearest cow)", "20"),
        (
            "round(distance between nearest zombie and nearest cow)",
            "15",
        ),
        ("max(2, 7) + mod(-1, 3)", "9"),
        ("uppercase of \"abc\"", "ABC"),
        ("\"a %1 + 1% b %\"c\"% 5%%\"", "a 2 b c 5%"),
        ("1, 2 and 3", "1, 2 and 3"),
        ("trades of nearest librarian", "1 bookshelf for 9 emerald"),
    ] {
        assert_eq!(show(expr), expected, "{expr}");
    }
}

#[test]
fn conditions_read_like_english() {
    for (cond, expected) in [
        ("bot has 70 oak logs", true),
        ("bot has 71 oak logs", false),
        ("bot has bread", true),
        ("bot doesn't have bread", false),
        ("bot is holding bread", true),
        ("bot's health is at least 20", true),
        ("bot's food is less than 10", false),
        ("3 is 1 or 2 or 3", true),
        ("4 is not 1 or 2", true),
        ("2 is not 1 or 2", false),
        ("1 is 2 or 3 is 3", true),
        ("1 is 1 and 2 is 3", false),
        ("not (1 is 1 and 2 is 3)", true),
        ("\"Hello\" is \"hello\"", true),
        ("\"Hello there\" contains \"HELLO\"", true),
        ("(\"a\", \"b\") contains \"b\"", true),
        ("nearest player is \"steve\"", true),
        ("nearest player is \"alex\"", false),
        ("block below bot is dirt or stone", true),
        ("nearest zombie is within 6 blocks", true),
        ("nearest cow is within 6 blocks", false),
        ("nearest creeper exists", false),
        ("nearest zombie is alive", true),
        ("player named \"Alex\" is set", false),
        ("chance of 100%", true),
        ("chance of 0%", false),
        ("{nothing} is less than 5", false),
        ("{nothing} is set", false),
        ("bot's name is \"Miner\"", true),
    ] {
        assert_eq!(check(cond), expected, "{cond}");
    }
}

#[test]
fn variables_lists_and_loops() {
    let log = play(
        "set {_n} to 2
add 3 to {_n}
remove 1 from {_n}
print {_n}
add \"a\", \"b\" and \"c\" to {names::*}
remove \"b\" from {names::*}
set {names::boss} to \"Zed\"
loop {names::*}:
    print \"%loop-index% %loop-value%\"
print size of {names::*}
delete {names::1}
print {names::*}
loop 2 times:
    loop all oak logs within 10 blocks:
        print \"%loop-number% %loop-block's x%\"
set {_i} to 0
while {_i} is less than 100:
    add 1 to {_i}
    if {_i} is 2:
        continue
    if {_i} is 4:
        exit loop
    print {_i}
set {homes::%bot's name%} to 1, 2
delete {_i}
print {_i}",
    );
    assert_eq!(
        log,
        [
            "4",
            "1 a",
            "3 c",
            "boss Zed",
            "3",
            "c and Zed",
            "1 4",
            "1 8",
            "2 4",
            "2 8",
            "1",
            "3",
            "Line 24: this holds one value. Use a list, such as {names::*}",
            "<none>"
        ]
    );
}

#[test]
fn branches_functions_and_options() {
    let log = play(
        "options:
    limit: 5 # a comment
function grade(n: number) :: text:
    if {_n} is less than {@limit}:
        return \"low\"
    else if {_n} is {@limit}:
        return \"same\"
    else:
        return \"high\"
on start:
    print grade(1)
    print grade(5)
    print grade(9)
    print {_n}
    1 is 2
    print \"never\"",
    );
    assert_eq!(log, ["low", "same", "high", "<none>"]);
}

#[test]
fn actions_reach_the_bot() {
    let log = play(
        "go to 10, 64, -5
go to nearest player
mine nearest oak log
attack nearest monster
follow \"steve\" staying 5 blocks away
eat bread
drop 3 oak logs
open nearest chest
print items in chest
take 2 iron ingots from chest
take all iron ingots from chest
buy 5 bookshelves from nearest librarian for at most 10 emeralds
sell all oak logs to nearest villager
collect items
run command \"home\"
send \"hi\" to nearest player",
    );
    assert_eq!(
        log,
        [
            "go to 10, 64, -5",
            "go to Steve",
            "mine [4, 64, 0]",
            "attack zombie",
            "follow Some(\"Steve\") 5",
            "hold bread",
            "use held",
            "drop Some(\"oak_log\") 3",
            "open [2, 64, 0]",
            "5 iron ingot",
            "move Some(\"iron_ingot\") 2 true",
            "move Some(\"iron_ingot\") 2147483647 true",
            "trade librarian bookshelf true 5 Some(10)",
            "trade librarian oak_log false 2147483647 None",
            "go to 2 diamond",
            "say /home",
            "say /msg Steve hi",
        ]
    );
}

#[test]
fn failures_are_explained_and_can_be_handled() {
    let log = play(
        "go to nearest cow
if it failed:
    print \"because %failure reason%\"
go to bot's position
if it worked:
    print \"fine\"
mine nearest diamond ore
take 9 iron ingots from chest
set {_x} to 1 / 0
print items in chest",
    );
    assert_eq!(
        log,
        [
            "Line 1: couldn't find a way there",
            "because couldn't find a way there",
            "go to 0.5, 64, 0.5",
            "fine",
            "Line 7: found nothing to break",
            "move Some(\"iron_ingot\") 9 true",
            "Line 8: moved 5 of 9",
            "Line 9: can't divide by 0",
            "Line 10: no chest is open. Use open first",
        ]
    );
}

#[test]
fn a_repeated_failure_is_logged_once() {
    let log = play("loop 5 times:\n\tgo to nearest cow");
    assert_eq!(log, ["Line 2: couldn't find a way there"]);
}

#[test]
fn events_run_their_triggers() {
    let fake = Fake::default();
    let chat = |sender: &str, message: &str| GameEvent::Chat {
        sender: sender.into(),
        message: message.into(),
    };
    fake.events.borrow_mut().extend([
        chat("Steve", "come here"),
        chat("Alex", "come here"),
        GameEvent::Damage(3.5),
        GameEvent::PlayerJoin("Zed".into()),
        chat("Steve", "bye"),
        GameEvent::Death,
    ]);
    let log = play_with(
        "on chat:
    player is \"Steve\"
    if message contains \"come\":
        go to player
        add 1 to {visits}
    if message is \"bye\":
        say \"visited %{visits}% time\"
        stop script
on damage:
    print \"ouch %damage%\"
on player join:
    say \"hi %player%\"
on death:
    print \"never\"",
        &fake,
    );
    assert_eq!(
        log,
        [
            "go to Steve",
            "ouch 3.5",
            "say hi Zed",
            "say visited 1 time"
        ]
    );
}

#[test]
fn texts_can_hold_list_entries_with_a_value_as_name() {
    let log = play(
        "set {_who} to \"Steve\"
set {points::%{_who}%} to 3
print \"%{_who}% has %{points::%{_who}%}% of 100%%\"
print \"{%{_who}%}\"",
    );
    assert_eq!(log, ["Steve has 3 of 100%", "{Steve}"]);
}

#[test]
fn event_values_have_their_skript_names() {
    let fake = Fake::default();
    fake.events.borrow_mut().extend([
        GameEvent::Chat {
            sender: "Steve".into(),
            message: "hi".into(),
        },
        GameEvent::Damage(2.0),
        GameEvent::PlayerQuit("Alex".into()),
    ]);
    let log = play_with(
        "on chat:
    print \"%event-player% %event-message% %event-world%\"
    go to event-player
on damage:
    print \"%event-damage% %event-world%\"
on quit:
    print \"%event-player% %event-world%\"",
        &fake,
    );
    assert_eq!(
        log,
        [
            "Steve hi overworld",
            "go to Steve",
            "2 overworld",
            "Alex overworld"
        ]
    );
}

#[test]
fn every_repeats_until_stopped() {
    let log = play(
        "every 1 tick:
    add 1 to {n}
    print {n}
    if {n} is 3:
        stop script",
    );
    assert_eq!(log, ["1", "2", "3"]);
}

#[test]
fn stubborn_scripts_can_be_stopped() {
    for source in [
        "while true:\n\tset {x} to 1",
        "loop 1000000000 times:\n\tset {x} to 1",
        "while true:\n\twait 1 second",
        "wait 1 hour",
        "wait until 1 is 2",
        "while true:\n\tgo to nearest cow",
        "function f():\n\tf()\n\tf()\nf()",
        "every 1 tick:\n\twhile true:\n\t\tset {x} to 1",
    ] {
        let stop = CancellationToken::new();
        let later = stop.clone();
        thread::spawn(move || {
            thread::sleep(Duration::from_millis(50));
            later.cancel();
        });
        let start = Instant::now();
        // The same stack a real script gets.
        let outcome = thread::Builder::new()
            .stack_size(crate::script::STACK)
            .spawn(move || run(source, &stop, &Fake::default()))
            .unwrap()
            .join()
            .unwrap();
        assert_eq!(outcome, Outcome::Stopped, "{source}");
        assert!(start.elapsed() < Duration::from_secs(2), "{source}");
    }
}

#[test]
fn runaway_text_and_lists_are_refused() {
    let log = play("set {x} to \"aaaaaaaaaa\"\nloop 40 times:\n\tset {x} to \"%{x}%%{x}%\"");
    assert_eq!(log, ["Line 3: this text has become too long"]);
}
