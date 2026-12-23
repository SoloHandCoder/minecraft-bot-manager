//! Tests for moving, places and the world.

use super::*;
use crate::script::move_ast::*;

impl MoveBody for Fake {
    fn hold_key(&self, key: Key, down: bool) {
        self.log.borrow_mut().push(format!("{key:?} {down}"));
    }
    async fn step(&self, step: Step) -> Did {
        let Step {
            side,
            far,
            jump,
            sprint,
        } = step;
        self.did(format!("step {side:?} {far:?} {jump} {sprint}"))
    }
    async fn hop(&self) -> Did {
        self.did("hop".into())
    }
    async fn swim_up(&self) -> Did {
        Err("the bot isn't in water".into())
    }
    async fn face(&self, yaw: f64, pitch: f64) -> Did {
        self.did(format!("face {yaw} {pitch}"))
    }
    async fn go_to_area(&self, area: Area, dig: bool, _: Duration) -> Did {
        self.did(format!("go to {area:?} {dig}"))
    }
    async fn flee(&self, from: &Value, distance: f64, _: Duration) -> Did {
        self.did(format!("flee {from} {distance}"))
    }
    async fn dismount(&self) -> Did {
        self.did("dismount".into())
    }
    async fn can_reach(&self, target: &Value) -> Did<bool> {
        Ok(target.kind() != Some("cow"))
    }
    /// The bot looks west, everyone else north.
    fn facing(&self, id: Option<i32>) -> Option<[f64; 2]> {
        Some(if id.is_none() {
            [90.0, 10.0]
        } else {
            [180.0, 0.0]
        })
    }
    fn target_block(&self) -> Option<[i32; 3]> {
        Some([-3, 63, 0])
    }
    fn target_entity(&self) -> Option<Entity> {
        self.refresh(2)
    }
    fn vehicle(&self) -> Option<Entity> {
        None
    }
    fn entity_is(&self, id: Option<i32>, quality: Quality) -> Option<bool> {
        match quality {
            Quality::OnGround => Some(true),
            Quality::Sneaking => Some(id.is_some()),
            Quality::Climbing => None,
            _ => Some(false),
        }
    }
    fn biome(&self, _: [i32; 3]) -> Option<String> {
        Some("snowy_taiga".into())
    }
    fn light(&self, pos: [i32; 3]) -> Option<[u8; 2]> {
        Some(if pos[1] < 64 { [0, 0] } else { [4, 9] })
    }
    fn highest_block(&self, x: i32, z: i32) -> Option<[i32; 3]> {
        Some([x, 63, z])
    }
    fn block_look(&self, pos: [i32; 3]) -> Option<BlockLook> {
        let air = pos[1] >= 64;
        (pos[0].abs() < 1000).then_some(BlockLook {
            air,
            liquid: false,
            solid: !air,
            transparent: air,
        })
    }
    fn block_state(&self, _: [i32; 3], name: &str) -> Option<String> {
        match name {
            "age" => Some("7".into()),
            "open" => Some("true".into()),
            "facing" => Some("east".into()),
            _ => None,
        }
    }
    fn block_age(&self, _: [i32; 3]) -> Option<(i32, i32)> {
        Some((7, 7))
    }
    fn world_now(&self) -> WorldNow {
        WorldNow {
            time: Some(24_000 * 3 + 13_500),
            raining: true,
            thundering: false,
            difficulty: Some("hard"),
        }
    }
    fn online_players(&self) -> Vec<(String, i32)> {
        vec![("Alex".into(), 80), ("Miner".into(), 25)]
    }
    fn server_address(&self) -> String {
        "play.example.com".into()
    }
}

#[test]
fn places_can_be_worked_out() {
    for (expr, expected) in [
        ("3 blocks above bot", "0.5, 67, 0.5"),
        ("location 5 meters behind bot", "5.5, 64, 0.5"),
        ("location in front of bot", "-0.5, 64, 0.5"),
        ("location 2 left of bot", "0.5, 64, 2.5"),
        ("location 2 blocks right of bot", "0.5, 64, -1.5"),
        ("2 blocks in front of nearest zombie", "5, 64, -2"),
        ("2 blocks in front of nearest chest", "4.5, 64.5, 0.5"),
        ("2 blocks north-east of 10, 64, 10", "12, 64, 8"),
        ("1 block above 2 blocks north of bot", "0.5, 65, -1.5"),
        ("block 2 below bot", "stone"),
        ("vector(1, 2, 3) * 2 + vector(1, 0, 0)", "3, 4, 6"),
        ("bot's position - vector(0.5, 0, 0.5)", "0, 64, 0"),
        ("location(~, 70, 1)", "<none>"),
        ("x-coord of 10, 64, 5", "10"),
        ("exact x of bot", "0.5"),
        ("bot's x", "0"),
        ("center of bot", "0.5, 64, 0.5"),
        ("midpoint between 0, 0, 0 and 10, 20, 30", "5, 10, 15"),
        ("horizontal distance from 0, 0, 0 to 3, 90, 4", "5"),
        ("vertical distance from 0, 0, 0 to 3, 90, 4", "90"),
        ("direction from 0, 0, 0 to 10, 0, 10", "south-east"),
        ("direction to 9 blocks above bot", "up"),
        ("direction to nearest cow", "east"),
        ("facing of bot", "west"),
        ("bot's yaw", "90"),
        ("pitch of bot", "10"),
        ("nearest chest's facing", "east"),
        ("size of all blocks within 0, 60, 0 and 2, 62, 2", "27"),
        ("size of blocks between 0, 60, 0 and 4, 62, 0", "5"),
        ("highest block at 5, 0, 5", "stone"),
        ("chunk of 17, 0, -1", "1, -1"),
        ("biome at bot", "snowy taiga"),
        ("light level of bot", "9"),
        ("sky light level of bot", "4"),
        ("age of nearest chest", "7"),
        ("state \"open\" of nearest chest", "true"),
        ("time in world", "19:30"),
        ("hour of day", "19.5"),
        ("ticks", "<none>"),
        ("time in world in ticks", "13500"),
        ("days in world", "3"),
        ("weather", "rain"),
        ("all online players", "Alex and Miner"),
        ("number of online players", "2"),
        ("bot's ping", "25"),
        ("ping of \"Alex\"", "80"),
        ("server address", "play.example.com"),
        ("target block", "stone"),
        ("bot's target entity", "zombie"),
        ("bot's vehicle", "<none>"),
    ] {
        if expected == "<none>" && expr != "bot's vehicle" {
            assert!(parser_refuses(expr), "{expr}");
        } else {
            assert_eq!(show(expr), expected, "{expr}");
        }
    }
    let log = play("go to ~ ~1 ~-5\ngo to ~ 70 ~\nset {_p} to ~1 ~ ~\nprint {_p}");
    assert_eq!(
        log,
        ["go to 0.5, 65, -4.5", "go to 0.5, 70, 0.5", "1.5, 64, 0.5"]
    );
}

fn parser_refuses(expr: &str) -> bool {
    crate::script::check_syntax(&format!("print {expr}"), &[]).is_err()
}

#[test]
fn the_world_can_be_checked() {
    for (cond, expected) in [
        ("it is night", true),
        ("it is not day", true),
        ("time in world is day", false),
        ("it's raining and it isn't thundering", true),
        ("weather is clear", false),
        ("difficulty is easy or hard", true),
        ("biome of bot is plains or snowy taiga", true),
        ("biome of bot is not plains", true),
        ("bot's world is the nether", false),
        ("bot's world is overworld", true),
        ("facing of bot is west", true),
        ("block below bot is solid", true),
        ("block above bot is not air", false),
        ("block above bot is passable", true),
        ("block below bot is transparent", false),
        ("location(9999, 0, 0) is loaded", false),
        ("bot is loaded", true),
        ("nearest chest is fully grown", true),
        ("nearest diamond ore is fully grown", false),
        ("nearest chest is open", true),
        ("nearest chest is closed", false),
        ("nearest chest is powered", false),
        ("bot is on the ground", true),
        ("bot is sneaking", false),
        ("nearest player is sneaking", true),
        ("nearest creeper is sneaking", false),
        ("nearest cow is moving", false),
        ("bot stops moving", true),
        ("bot can see nearest zombie", true),
        ("bot can't see nearest cow", true),
        ("bot can see \"Nobody\"", false),
        ("bot can reach nearest cow", false),
        ("bot can reach 1, 2, 3", true),
        ("\"alex\" is online", true),
        ("\"Bob\" is offline", true),
        ("chunk of bot is chunk of 3, 0, 3", true),
    ] {
        assert_eq!(check(cond), expected, "{cond}");
    }
}

#[test]
fn moving_does_what_it_says() {
    for (line, expected) in [
        ("sneak", "Sneak true"),
        ("stop sprinting", "Sprint false"),
        ("sneak for 1 tick", "Sneak true, Sneak false"),
        ("jump 2 times", "hop, hop"),
        ("jump forward", "step Front Leap true false"),
        ("walk forward", "step Front Blocks(1.0) false false"),
        (
            "walk 5 blocks north",
            "step Compass(North) Blocks(5.0) false false",
        ),
        (
            "sprint forward for 2 seconds while jumping",
            "step Front Time(2s) true true",
        ),
        ("look north", "face 180 0"),
        ("look up", "face 90 -90"),
        ("turn left", "face 0 10"),
        ("turn 45 degrees right", "face 135 10"),
        ("turn around", "face 270 10"),
        ("look at yaw 20 and pitch 5", "face 20 5"),
        ("add 10 to bot's yaw", "face 100 10"),
        ("set bot's pitch to 0", "face 90 0"),
        ("go to x 5 and z -7", "go to Column(5, -7) false"),
        ("go to y 12 digging", "go to Height(12) true"),
        ("go to 2 blocks above bot", "go to 0.5, 66, 0.5"),
        ("move away from nearest zombie", "flee zombie 16"),
        (
            "flee from nearest zombie until 30 blocks away",
            "flee zombie 30",
        ),
        ("dismount", "dismount"),
        ("swim up", "Line 1: the bot isn't in water"),
        ("patrol 1, 2, 3", "Line 1: 1 isn't a place"),
        (
            "set {_p} to 1 block above bot\nadd 2 to x of {_p}\nset {_p}'s z to 9\nprint {_p}",
            "2.5, 65, 9",
        ),
        (
            "set {_p::*} to nearest chest and nearest player\npatrol {_p::*} twice",
            "",
        ),
        (
            "set {_p::*} to nearest chest and nearest player\npatrol {_p::*} once",
            "go to 2.5, 64.5, 0.5, go to 3, 64, 0",
        ),
        ("stay within 10 blocks of bot for 2 ticks", ""),
    ] {
        if line.ends_with("twice") {
            assert!(crate::script::check_syntax(line, &[]).is_err());
            continue;
        }
        assert_eq!(play(line).join(", "), expected, "{line}");
    }
    assert_eq!(play("circle nearest zombie at 5 blocks once").len(), 11);
}

#[test]
fn a_walk_can_go_on_in_the_background() {
    let log = play(
        "start going to nearest chest
if bot is moving:
    print \"off we go\"
wait until bot stops moving
print \"there\"
start going to nearest cow",
    );
    assert_eq!(
        log,
        [
            "off we go",
            "go to chest",
            "there",
            "Line 6: couldn't find a way there"
        ]
    );
}

#[test]
fn a_newer_walk_replaces_one_that_has_not_begun() {
    let log = play("start going to nearest cow\nstart going to nearest chest");
    assert_eq!(log, ["go to chest"]);
}

#[test]
fn asking_for_too_many_blocks_is_refused() {
    for expr in [
        "size of blocks within -9999, 0, -9999 and 9999, 300, 9999",
        "size of blocks between -9999999, 0, 0 and 9999999, 0, 0",
    ] {
        let log = play(&format!("print {expr}"));
        assert!(log[0].contains("more than 100000 blocks"), "{log:?}");
    }
}

#[test]
fn every_way_to_write_it_is_understood() {
    for line in [
        "run forward for 2 seconds",
        "move left 2 blocks while sprinting",
        "walk 3 blocks south-west",
        "walk to x 5, z 9 digging for up to 1 minute",
        "move to height 70",
        "start walking to nearest chest stopping 2 blocks away for at most 1 minute",
        "start running to nearest player",
        "start moving to {home} digging",
        "run away from nearest creeper until 20 blocks away for up to 1 minute",
        "get away from {home}",
        "flee from nearest creeper for at most 5 seconds",
        "stay near nearest player for 1 minute",
        "patrol {route::*} for 1 minute",
        "patrol between {a} and {b} 3 times",
        "circle {home}",
        "circle around {home} for 1 minute",
        "start crouching",
        "stop crouching",
        "start running",
        "stop running",
        "jump for 2 seconds",
        "jump north",
        "stop jumping",
        "swim to the surface",
        "face north-east",
        "look left",
        "look straight ahead",
        "look at yaw 5",
        "turn up 20 degrees",
        "turn right 20",
        "get off",
        "get off the minecart",
        "stop riding",
        "set x-coordinate of {p} to 3",
        "remove 3 from z of {p}",
        "add 5 to pitch of bot",
        "print block north of bot",
        "print location 3 meters south of {home}",
        "print exact z of nearest player",
        "print middle of nearest chest",
        "print midpoint of {a} and {b}",
        "print horizontal distance between {a} and {b}",
        "print yaw of nearest player",
        "print block bot is looking at",
        "print mob bot is looking at",
        "print player bot is looking at",
        "print bot's target block",
        "print size of all the blocks from {a} to {b}",
        "print block light level at {a}",
        "print bot's biome",
        "print chunk at {a}",
        "print block state \"half\" of nearest oak door",
        "print weather in world",
        "print difficulty of world",
        "print nearest player's ping",
        "print ip of server",
        "print ip of the server",
        "print vehicle",
        "print bot's vehicle",
    ] {
        assert_eq!(crate::script::check_syntax(line, &[]).err(), None, "{line}");
    }
    for cond in [
        "it is thundering",
        "it is clear",
        "time in world is not night",
        "nearest chest is not solid",
        "block at {a} is passable",
        "nearest wheat is not fully grown",
        "nearest wheat is grown",
        "nearest redstone lamp is lit",
        "nearest oak slab is waterlogged",
        "bot has line of sight to {home}",
        "bot cannot see {home}",
        "bot can't reach {home}",
        "nearest player is gliding",
        "nearest player is swimming",
        "bot is in lava",
        "bot is on fire",
        "bot isn't climbing",
        "bot is jumping",
        "nearest player is offline",
        "nearest player is not online",
    ] {
        let script = format!("if {cond}:\n\tprint 1");
        assert_eq!(
            crate::script::check_syntax(&script, &[]).err(),
            None,
            "{cond}"
        );
    }
}
