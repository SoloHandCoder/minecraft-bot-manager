use std::collections::HashMap;

use super::*;

#[derive(Default)]
pub struct FakeAct {
    /// Blocks other than the usual ones.
    pub blocks: RefCell<HashMap<[i32; 3], String>>,
    wanted: Cell<u64>,
    /// How often the clock was looked at.
    looks: Cell<u32>,
}

fn stack(name: &str, count: i32, slot: usize) -> Stack {
    Stack {
        name: name.into(),
        count,
        slot: Some(slot),
        max_stack: 64,
        ..Stack::default()
    }
}

fn pickaxe() -> Stack {
    Stack {
        damage: 61,
        max_damage: 1561,
        enchantments: vec![("efficiency".into(), 5), ("unbreaking".into(), 3)],
        custom_name: Some("Old Faithful".into()),
        lore: vec!["Dug a lot".into(), "Never lost".into()],
        max_stack: 1,
        ..stack("diamond_pickaxe", 1, 1)
    }
}

impl ActBody for Fake {
    fn listen(&self, events: u64) {
        self.act.wanted.set(events);
    }
    fn tell(&self, happening: Happening) {
        self.events
            .borrow_mut()
            .push_back(GameEvent::Act(Arc::new(happening)));
    }
    async fn perform(&self, deed: Deed) -> Did {
        if let Deed::Place { pos, item, .. } = &deed {
            self.act.blocks.borrow_mut().insert(*pos, item.name.clone());
        }
        self.did(format!("{deed:?}"))
    }
    fn stacks(&self) -> Vec<Stack> {
        vec![
            stack("bread", 2, 0),
            pickaxe(),
            stack("oak_log", 64, 9),
            stack("oak_log", 6, 10),
        ]
    }
    fn worn(&self, who: Option<i32>, gear: Gear) -> Option<Stack> {
        match (who, gear) {
            (None, Gear::Hand) => Some(stack("bread", 2, 0)),
            (Some(1), Gear::Hand) => Some(stack("iron_sword", 1, 0)),
            (Some(1), Gear::Head) => Some(stack("golden_helmet", 1, 0)),
            (_, Gear::OffHand) => Some(stack("shield", 1, 0)),
            _ => None,
        }
    }
    fn chest_slots(&self) -> Did<Vec<Option<Stack>>> {
        let mut slots: Vec<_> = self
            .chest_items()?
            .into_iter()
            .map(|(name, count)| Some(stack(&name, count, 0)))
            .collect();
        slots.push(None);
        Ok(slots)
    }
    fn best_tool(&self, block: &str) -> Option<Stack> {
        (block == "stone").then(pickaxe)
    }
    fn best_weapon(&self) -> Option<Stack> {
        Some(pickaxe())
    }
    fn is(&self, who: Option<i32>, state: State) -> bool {
        matches!(
            (who, state),
            (Some(2), State::Baby) | (Some(5), State::Adult) | (None, State::Sneaking)
        )
    }
    fn block_is(&self, pos: [i32; 3], state: State) -> Option<bool> {
        match state {
            State::Ripe => self.block_at(pos)?.contains("wheat").then_some(pos[0] == 0),
            State::Open => Some(true),
            _ => Some(false),
        }
    }
    fn stat(&self, prop: ActProp) -> Value {
        match prop {
            ActProp::HotbarSlot => Value::Number(0.0),
            ActProp::Air => Value::Span(15.0),
            ActProp::GameMode => Value::Text("survival".into()),
            ActProp::ArmourPoints => Value::Number(7.0),
            _ => Value::None,
        }
    }
    fn trait_of(&self, who: Option<i32>, prop: ActProp) -> Value {
        match (who, prop) {
            (Some(5), ActProp::CustomName) => Value::Text("Bessie".into()),
            (Some(5), ActProp::Owner) => Value::Text("Steve".into()),
            _ => Value::None,
        }
    }
    fn effects(&self) -> Vec<(String, i32, f64)> {
        vec![
            ("fire_resistance".into(), 1, 60.0),
            ("speed".into(), 2, 9.0),
        ]
    }
    fn sign(&self, pos: [i32; 3]) -> Option<Vec<String>> {
        (pos == [4, 64, 0]).then(|| vec!["Shop".into(), "Open now".into()])
    }
    fn attacker(&self) -> Value {
        Value::Entity(Box::new(entity(2, "zombie", 5.0)))
    }
    fn damage_cause(&self) -> Value {
        Value::Text("mob attack".into())
    }
    fn time_of_day(&self) -> Option<u32> {
        let looks = self.act.looks.get();
        self.act.looks.set(looks + 1);
        Some(5999 + looks)
    }
}

/// Runs one line and returns what the bot was told to do.
fn does(line: &str) -> String {
    play(line).join("; ")
}

fn happens(event: ActEvent, about: &str, values: Vec<(&'static str, Value)>) -> GameEvent {
    GameEvent::Act(Arc::new(Happening {
        event,
        about: Some(about.into()),
        values,
    }))
}

fn after(source: &str, events: Vec<GameEvent>) -> Vec<String> {
    let fake = Fake::default();
    fake.events.borrow_mut().extend(events);
    play_with(source, &fake)
}

#[test]
fn blocks_can_be_placed_and_used() {
    let bread = "Chosen { name: \"bread\", slot: None }";
    for (line, expected) in [
        (
            "place bread at 1, 2, 3",
            format!("Place {{ item: {bread}, spot: At, pos: [1, 2, 3] }}"),
        ),
        (
            "place bread below bot",
            format!("Place {{ item: {bread}, spot: Below, pos: [0, 64, 0] }}"),
        ),
        (
            "place bread against nearest oak log",
            format!("Place {{ item: {bread}, spot: Against, pos: [4, 64, 0] }}"),
        ),
        (
            "place bread on block below bot",
            format!("Place {{ item: {bread}, spot: On, pos: [0, 63, 0] }}"),
        ),
        ("left-click nearest oak log", "LeftClick([4, 64, 0])".into()),
        ("sleep", "Sleep(None)".into()),
        ("wake up", "WakeUp".into()),
        (
            "close nearest oak log",
            "Switch { pos: [4, 64, 0], on: Some(false) }".into(),
        ),
        (
            "toggle nearest oak log",
            "Switch { pos: [4, 64, 0], on: None }".into(),
        ),
        (
            "turn on nearest oak log",
            "Switch { pos: [4, 64, 0], on: Some(true) }".into(),
        ),
        ("press nearest oak log", "use oak log".into()),
        ("open nearest chest", "open [2, 64, 0]".into()),
    ] {
        assert_eq!(does(line), expected, "{line}");
    }
    let used = does("use bone meal on nearest oak log");
    assert!(used.starts_with("UseItem { item: Some(Chosen { name: \"bone_meal\""));
    assert_eq!(does("right-click nearest oak log with bone meal"), used);
    assert_eq!(does("use nearest oak log"), "use oak log");
    assert_eq!(does("use held item"), "use held");
    // Doors are clicked, chests are waited for.
    let fake = Fake::default();
    fake.act
        .blocks
        .borrow_mut()
        .insert([1, 64, 0], "oak_door".into());
    assert_eq!(
        play_with("open block at 1, 64, 0", &fake),
        ["Switch { pos: [1, 64, 0], on: Some(true) }"]
    );
}

#[test]
fn crops_are_harvested_when_ripe() {
    let fake = Fake::default();
    for x in 0..2 {
        let mut blocks = fake.act.blocks.borrow_mut();
        blocks.insert([x, 64, 9], "wheat".into());
    }
    let log = play_with(
        "loop 2 times:
    set {_x} to loop-number - 1
    harvest location({_x}, 64, 9) and replant
    if it failed:
        print failure reason
harvest block below bot
print failure reason
plant wheat seeds on block below bot",
        &fake,
    );
    assert_eq!(log[0], "mine [0, 64, 9]");
    assert!(
        log.iter()
            .any(|l| l.contains("wheat_seeds") && l.contains("[0, 64, 9]"))
    );
    assert!(log.contains(&"nothing is ripe".to_owned()));
    assert!(log.contains(&"stone isn't a crop".to_owned()));
    assert!(log.last().unwrap().contains("spot: On"), "{log:?}");
}

#[test]
fn a_box_is_filled_and_not_too_large() {
    let log = play("fill 1, 64, 1 to 2, 65, 1 with bread");
    assert_eq!(log.len(), 4, "{log:?}");
    let log = play("fill 0, 64, 0 to 99, 64, 99 with bread\nprint failure reason");
    assert_eq!(log.last().unwrap(), "this is 10000 blocks. The most is 512");
    // Nothing to do where there is something already.
    assert_eq!(play("fill 0, 60, 0 to 3, 60, 0 with bread"), [""; 0]);
}

#[test]
fn items_are_worn_and_moved() {
    for (line, expected) in [
        (
            "wear diamond chestplate",
            "Wear(Chosen { name: \"diamond_chestplate\", slot: None })",
        ),
        (
            "equip iron helmet",
            "Wear(Chosen { name: \"iron_helmet\", slot: None })",
        ),
        (
            "equip iron sword",
            "Hold(Chosen { name: \"iron_sword\", slot: None })",
        ),
        ("wear best armour", "WearBest"),
        ("equip best armor", "WearBest"),
        ("take off everything", "TakeOff(None)"),
        ("take off helmet", "TakeOff(Some(\"#helmet\"))"),
        ("swap hands", "SwapHands"),
        ("select slot 3", "SelectSlot(3)"),
        ("switch to slot 8", "SelectSlot(8)"),
        ("move slot 1 to slot 9", "MoveSlot(1, 9)"),
        ("swap slot 1 with slot 9", "MoveSlot(1, 9)"),
        ("drop slot 10", "DropSlot(10)"),
        ("drop held item", "DropSlot(0)"),
        ("drop item in slot 9", "DropSlot(9)"),
        ("drop 3 bread", "drop Some(\"bread\") 3"),
        ("take slot 2 from chest", "TakeSlot(2)"),
        (
            "put 5 oak logs in slot 3 of chest",
            "PutInSlot { item: Some(\"oak_log\"), count: 5, slot: 3 }",
        ),
        (
            "hold shield in off hand",
            "HoldOffHand(Chosen { name: \"shield\", slot: None })",
        ),
        (
            "hold best weapon",
            "Hold(Chosen { name: \"diamond_pickaxe\", slot: Some(1) })",
        ),
        ("hold bread", "hold bread"),
        ("hold any sword", "hold #sword"),
        ("drop all logs", "drop Some(\"#log\") 2147483647"),
    ] {
        assert_eq!(does(line), expected, "{line}");
    }
    let failed = play("select slot 12\nprint failure reason");
    assert_eq!(failed[1], "only hotbar slots, 0 to 8, can be selected");
    let failed = play("drop slot 40\nprint failure reason");
    assert!(failed[1].contains("0 to 35"));
}

#[test]
fn items_know_everything_about_themselves() {
    for (expr, expected) in [
        ("item in slot 0", "2 bread"),
        ("slot 0 of bot", "2 bread"),
        ("item in slot 5 of bot's inventory", "<none>"),
        ("durability of item in slot 1", "1500"),
        ("item in slot 1's max durability", "1561"),
        ("damage value of item in slot 1", "61"),
        ("durability of bot's held item", "<none>"),
        (
            "enchantments of item in slot 1",
            "efficiency 5 and unbreaking 3",
        ),
        ("enchantment level of efficiency on item in slot 1", "5"),
        ("level of sharpness of item in slot 1", "0"),
        ("custom name of item in slot 1", "Old Faithful"),
        ("lore of item in slot 1", "Dug a lot and Never lost"),
        ("max stack size of item in slot 1", "1"),
        ("slot of best tool for block below bot", "1"),
        ("best tool for stone", "1 diamond pickaxe"),
        ("best tool for dirt", "<none>"),
        ("amount of empty slots", "32"),
        ("amount of any logs", "70"),
        ("bot's off hand item", "1 shield"),
        ("helmet of nearest player", "1 golden helmet"),
        ("nearest player's held item", "1 iron sword"),
        ("boots of nearest player", "<none>"),
        ("size of armour of nearest player", "1"),
    ] {
        assert_eq!(show(expr), expected, "{expr}");
    }
    let log = play(
        "open nearest chest\nprint slot 0 of chest\nprint slot 1 of chest\nprint slot 7 of chest\nprint failure reason",
    );
    assert_eq!(
        log[1..],
        [
            "5 iron ingot",
            "<none>",
            "Line 4: the slots here go from 0 to 1",
            "the slots here go from 0 to 1"
        ]
    );
}

#[test]
fn mobs_and_the_bot_can_be_checked() {
    for (cond, expected) in [
        ("nearest zombie is a baby", true),
        ("nearest zombie is an adult", false),
        ("nearest cow is adult", true),
        ("nearest zombie is hostile", true),
        ("nearest cow is not hostile", true),
        ("nearest player is a player", true),
        ("nearest cow is a player", false),
        ("bot is sneaking", true),
        ("bot is not riding", true),
        ("bot is awake", true),
        ("nearest player is wearing golden helmet", true),
        ("nearest player is wearing any chestplate", false),
        ("nearest player is holding any sword", true),
        ("nearest player is holding a bow", false),
        ("bot is holding shield in off hand", true),
        ("bot is holding any food", true),
        ("bot has any log", true),
        ("bot has 71 logs", false),
        ("item in slot 1 is enchanted", true),
        ("item in slot 1 is enchanted with unbreaking", true),
        ("item in slot 1 is not enchanted with mending", true),
        ("item in slot 1 is damaged", true),
        ("item in slot 0 is damaged", false),
        ("item in slot 0 is edible", true),
        ("item in slot 0 is bread", true),
        ("item in slot 1 is any pickaxe", true),
        ("item in slot 1 is a sword", false),
        ("nearest oak log is a log", true),
        ("nearest oak log is open", true),
        ("nearest oak log is closed", false),
        ("nearest oak log is powered", false),
        ("bot has potion effect speed", true),
        ("bot has the potion effect of poison", false),
        ("bot has any potion effect", true),
        ("bot's gamemode is \"survival\"", true),
        ("nearest creeper is a baby", false),
    ] {
        assert_eq!(check(cond), expected, "{cond}");
    }
    for (expr, expected) in [
        ("custom name of nearest cow", "Bessie"),
        ("owner of nearest cow", "Steve"),
        ("bot's potion effects", "fire resistance 1 and speed 2"),
        ("bot's remaining air", "15 seconds"),
        ("armour points of bot", "7"),
        ("bot's hotbar slot", "0"),
        ("lines of nearest oak log", "Shop and Open now"),
        ("line 2 of nearest oak log", "Open now"),
        ("line 5 of nearest oak log", "<none>"),
        ("line 0 of nearest oak log", "<none>"),
    ] {
        assert_eq!(show(expr), expected, "{expr}");
    }
}

#[test]
fn mobs_are_tended_and_fought() {
    for (line, expected) in [
        ("feed nearest cow", "\"#cow_food\""),
        ("breed nearest cow with wheat", "\"wheat\""),
        ("feed bread to nearest cow", "\"bread\""),
        ("shear nearest cow", "\"shears\""),
        ("milk nearest cow", "\"bucket\""),
        (
            "tame nearest cow with bread",
            "Tame { item: Some(Chosen { name: \"bread\"",
        ),
        ("ride nearest cow", "Ride("),
        ("shoot at nearest zombie", "Shoot("),
    ] {
        let did = does(line);
        assert!(did.contains(expected), "{line}: {did}");
    }
    assert_eq!(does("dismount"), "Dismount");
    assert_eq!(does("block with shield for 2 seconds"), "Shield(2s)");
    assert_eq!(does("use held item for 1 second"), "UseHeldFor(1s)");
    let failed = play("feed nearest villager\nprint failure reason");
    assert_eq!(failed[1], "a villager can't be fed");
    let failed = play("kill nearest zombie for up to 0 seconds\nprint failure reason");
    assert_eq!(failed.last().unwrap(), "it is still alive");
}

#[test]
fn things_are_made() {
    for (line, expected) in [
        (
            "craft 4 oak planks",
            "Craft { item: \"oak_planks\", count: 4, table: None }",
        ),
        (
            "craft iron pickaxe using nearest chest",
            "Craft { item: \"iron_pickaxe\", count: 1, table: Some([2, 64, 0]) }",
        ),
        (
            "smelt 8 raw iron",
            "Smelt { item: \"raw_iron\", count: Some(8), at: None, fuel: None }",
        ),
        (
            "smelt all raw iron in nearest chest with coal",
            "Smelt { item: \"raw_iron\", count: None, at: Some([2, 64, 0]), fuel: Some(\"coal\") }",
        ),
        (
            "rename iron sword to \"Sting\"",
            "Rename { item: Chosen { name: \"iron_sword\", slot: None }, name: \"Sting\", at: None }",
        ),
    ] {
        assert_eq!(does(line), expected, "{line}");
    }
}

#[test]
fn events_bring_their_values() {
    let ore = Value::Block {
        pos: [1, 2, 3],
        name: "diamond_ore".into(),
    };
    let log = after(
        "on break of diamond ore or gold ore:
    print \"%event-player% broke %event-block% at %event-location%\"
on break of dirt:
    print \"wrong\"
on break of any ore:
    print \"ore\"
on place of diamond ore:
    print \"wrong\"
on break:
    print \"any\"",
        vec![happens(
            ActEvent::Break,
            "diamond_ore",
            vec![
                ("block", ore),
                ("player", Value::Text("Steve".into())),
                ("location", Value::Place([1.5, 2.0, 3.5])),
            ],
        )],
    );
    assert_eq!(
        log,
        ["Steve broke diamond ore at 1.5, 2, 3.5", "ore", "any"]
    );
    let log = after(
        "on whisper:
    print \"%player%: %message%\"
on pickup of diamond:
    print event-item
on death of zombie:
    print \"%event-entity% died\"
on spawn of monster:
    print \"look out\"
on rain start:
    print \"rain\"
on weather change:
    print event-weather
on arrive:
    print event-location
on start:
    go to 1, 2, 3",
        vec![
            happens(
                ActEvent::Whisper,
                "Alex",
                vec![
                    ("player", Value::Text("Alex".into())),
                    ("message", Value::Text("hi".into())),
                ],
            ),
            happens(
                ActEvent::Pickup,
                "diamond",
                vec![("item", Value::Stack(Box::new(stack("diamond", 3, 0))))],
            ),
            happens(
                ActEvent::EntityDeath,
                "zombie",
                vec![("entity", Value::Entity(Box::new(entity(2, "zombie", 5.0))))],
            ),
            happens(ActEvent::Spawn, "creeper", vec![]),
            happens(ActEvent::Spawn, "cow", vec![]),
            happens(
                ActEvent::Weather,
                "rain",
                vec![("weather", Value::Text("rain".into()))],
            ),
        ],
    );
    for expected in [
        "Alex: hi",
        "3 diamond",
        "zombie died",
        "look out",
        "rain",
        "0.5, 64, 0.5",
    ] {
        assert!(log.iter().any(|l| l == expected), "{expected} in {log:?}");
    }
    assert_eq!(log.iter().filter(|l| *l == "look out").count(), 1);
}

#[test]
fn old_events_still_mean_the_bot() {
    let log = after(
        "on damage:\n\tprint \"%event-damage% by %attacker% (%damage cause%)\"\non death:\n\tprint \"dead\"",
        vec![GameEvent::Damage(3.0), GameEvent::Death],
    );
    assert_eq!(log, ["3 by zombie (mob attack)", "dead"]);
}

#[test]
fn only_wanted_events_are_asked_for() {
    let fake = Fake::default();
    play_with("on pickup:\n\tjump\non chat:\n\tjump", &fake);
    assert_eq!(fake.act.wanted.get(), ActEvent::Pickup.bit());
}

#[test]
fn time_and_distance_are_watched() {
    let log = play("at 12:00:\n\tprint \"noon\"\n\tstop script");
    assert_eq!(log, ["noon"]);
    let log = play(
        "on player coming within 5 blocks:\n\tprint \"%event-player% %event-entity%\"\n\tstop script",
    );
    assert_eq!(log, ["Steve Steve"]);
}
