//! Reads the parts of a script about moving, places and the world.

use azalea::registry::data::Biome;

use super::*;
use crate::script::{move_ast::*, near::NearCond};

const UNITS: &[&str] = &["blocks", "block", "meters", "meter", "metres", "metre"];
const UP_TO: &[&str] = &["for up to", "for at most"];

type Build = Box<dyn Fn(Expr) -> Expr>;

/// How a walk is done, from what follows its target.
#[derive(Default)]
struct Options {
    range: Option<Expr>,
    dig: bool,
    limit: Option<Expr>,
}

fn compass(line: &mut Phrase) -> Option<Compass> {
    const SPLIT: [(&str, &str, Compass); 4] = [
        ("north east", "northeast", Compass::NorthEast),
        ("south east", "southeast", Compass::SouthEast),
        ("south west", "southwest", Compass::SouthWest),
        ("north west", "northwest", Compass::NorthWest),
    ];
    SPLIT
        .iter()
        .find(|(two, one, _)| line.one_of(&[two, one]))
        .map(|(_, _, c)| *c)
        .or_else(|| {
            Compass::NAMES
                .iter()
                .find(|(name, _)| line.word(name))
                .map(|(_, c)| *c)
        })
}

/// A way to walk.
fn way(line: &mut Phrase) -> Option<Side> {
    line.phrase("to the");
    for (words, side) in [
        (
            &["forward", "forwards", "straight ahead", "ahead"][..],
            Side::Front,
        ),
        (&["backward", "backwards", "back"], Side::Behind),
        (&["left"], Side::Left),
        (&["right"], Side::Right),
    ] {
        if line.one_of(words) {
            return Some(side);
        }
    }
    compass(line).map(Side::Compass)
}

fn way_or_nothing(line: &mut Phrase) -> Option<Side> {
    let start = line.at;
    let side = way(line);
    if side.is_none() {
        line.at = start;
    }
    side
}

/// Such as `in front of`, after which a place follows.
fn side_of(line: &mut Phrase) -> Option<Side> {
    for (words, side) in [
        (&["above", "over"][..], Side::Up),
        (&["below", "under", "underneath", "beneath"], Side::Down),
        (&["in front of"], Side::Front),
        (&["behind"], Side::Behind),
        (&["to the left of", "left of"], Side::Left),
        (&["to the right of", "right of"], Side::Right),
    ] {
        if line.one_of(words) {
            return Some(side);
        }
    }
    let start = line.at;
    line.phrase("to the");
    if let Some(way) = compass(line)
        && line.one_of(&["of", "from"])
    {
        return Some(Side::Compass(way));
    }
    line.at = start;
    None
}

/// `blocks above` and the like, after a number.
fn offset(line: &mut Phrase) -> Option<Side> {
    let start = line.at;
    let side = if line.one_of(UNITS) {
        side_of(line)
    } else {
        None
    };
    if side.is_none() {
        line.at = start;
    }
    side
}

fn axis(line: &mut Phrase) -> Option<Coord> {
    for (words, coord) in [
        (
            ["x-coordinate", "x-coord", "x coordinate", "x coord", "x"],
            Coord::X,
        ),
        (
            ["y-coordinate", "y-coord", "y coordinate", "y coord", "y"],
            Coord::Y,
        ),
        (
            ["z-coordinate", "z-coord", "z coordinate", "z coord", "z"],
            Coord::Z,
        ),
    ] {
        if line.one_of(&words) {
            return Some(coord);
        }
    }
    None
}

fn coord(line: &mut Phrase) -> Option<Coord> {
    if line.word("yaw") {
        Some(Coord::Yaw)
    } else if line.word("pitch") {
        Some(Coord::Pitch)
    } else {
        axis(line)
    }
}

/// What can be asked of one thing: `%thing%'s biome` or `biome of %thing%`.
fn world_prop(line: &mut Phrase) -> Option<Build> {
    type Plain = fn(Expr) -> WorldExpr;
    const PLAIN: &[(&[&str], Plain)] = &[
        (&["biome"], WorldExpr::Biome),
        (&["light level", "light"], |e| {
            WorldExpr::Light(Light::Any, e)
        }),
        (
            &[
                "sky light level",
                "skylight level",
                "sun light level",
                "sunlight level",
                "sky light",
                "skylight",
                "sunlight",
            ],
            |e| WorldExpr::Light(Light::Sky, e),
        ),
        (&["block light level", "block light"], |e| {
            WorldExpr::Light(Light::Block, e)
        }),
        (&["chunk"], WorldExpr::Chunk),
        (
            &["horizontal facing", "facing direction", "facing"],
            WorldExpr::Facing,
        ),
        (&["ping", "latency"], WorldExpr::Ping),
        (&["yaw"], |e| WorldExpr::Exact(Coord::Yaw, e)),
        (&["pitch"], |e| WorldExpr::Exact(Coord::Pitch, e)),
        (&["age", "growth stage"], |e| {
            WorldExpr::NamedState("age", e)
        }),
        (&["highest block"], WorldExpr::Highest),
        (&["center", "centre", "middle"], WorldExpr::Middle),
    ];
    for (words, build) in PLAIN {
        if line.one_of(words) {
            let build = *build;
            return Some(Box::new(move |e| build(e).into()));
        }
    }
    if line.word("exact") {
        let coord = axis(line)?;
        return Some(Box::new(move |e| WorldExpr::Exact(coord, e).into()));
    }
    for (words, prop) in [
        (["x-coord", "x coordinate", "x coord"], Prop::X),
        (["y-coord", "y coordinate", "y coord"], Prop::Y),
        (["z-coord", "z coordinate", "z coord"], Prop::Z),
    ] {
        if line.one_of(&words) {
            return Some(Box::new(move |e| Expr::Prop(prop, Box::new(e))));
        }
    }
    line.word("dimension")
        .then(|| -> Build { Box::new(|e| Expr::Prop(Prop::World, Box::new(e))) })
}

/// What only the bot has.
fn bot_prop(line: &mut Phrase) -> Option<WorldExpr> {
    if line.phrase("target block") {
        Some(WorldExpr::TargetBlock)
    } else if line.one_of(&["target entity", "target mob"]) {
        Some(WorldExpr::TargetEntity)
    } else if line.one_of(&["vehicle", "mount"]) {
        Some(WorldExpr::Vehicle)
    } else {
        None
    }
}

fn fact(line: &mut Phrase) -> Option<WorldFact> {
    const FACTS: &[(&[&str], WorldFact)] = &[
        (
            &[
                "all online players",
                "online players",
                "all players online",
                "players online",
                "all players on the server",
                "players on the server",
            ],
            WorldFact::OnlinePlayers,
        ),
        (
            &[
                "time in world in ticks",
                "time in the world in ticks",
                "time of day in ticks",
                "world time in ticks",
            ],
            WorldFact::Ticks,
        ),
        (
            &[
                "time in world",
                "time in the world",
                "time of world",
                "time of the world",
                "time of day",
                "world time",
            ],
            WorldFact::Time,
        ),
        (
            &[
                "hour in world",
                "hour in the world",
                "hour of day",
                "hour of the day",
            ],
            WorldFact::Hour,
        ),
        (
            &[
                "days in world",
                "days in the world",
                "day of world",
                "day of the world",
            ],
            WorldFact::Days,
        ),
        (
            &[
                "weather in world",
                "weather in the world",
                "weather of world",
                "weather",
            ],
            WorldFact::Weather,
        ),
        (
            &[
                "difficulty of world",
                "difficulty of the world",
                "difficulty",
            ],
            WorldFact::Difficulty,
        ),
        (
            &[
                "server address",
                "server ip",
                "address of server",
                "address of the server",
                "ip of server",
                "ip of the server",
            ],
            WorldFact::ServerAddress,
        ),
    ];
    FACTS
        .iter()
        .find(|(words, _)| line.one_of(words))
        .map(|(_, fact)| *fact)
}

fn quality(line: &mut Phrase) -> Option<Quality> {
    use Quality as Q;
    const QUALITIES: &[(&[&str], Quality)] = &[
        (&["solid"], Q::Solid),
        (&["a liquid", "liquid", "a fluid", "fluid"], Q::Liquid),
        (&["transparent", "see-through"], Q::Transparent),
        (&["passable"], Q::Passable),
        (&["loaded"], Q::Loaded),
        (&["fully grown", "full grown", "grown", "ripe"], Q::Grown),
        (&["open", "opened"], Q::Open),
        (&["closed"], Q::Closed),
        (&["redstone powered", "powered"], Q::Powered),
        (&["lit"], Q::Lit),
        (&["waterlogged"], Q::Waterlogged),
        (&["sneaking", "crouching", "shifting"], Q::Sneaking),
        (&["sprinting", "running"], Q::Sprinting),
        (&["on ground", "on the ground"], Q::OnGround),
        (&["in water", "in the water"], Q::InWater),
        (&["in lava", "in the lava"], Q::InLava),
        (&["burning", "on fire", "ignited"], Q::Burning),
        (&["moving", "walking"], Q::Moving),
        (&["falling"], Q::Falling),
        (&["jumping"], Q::Jumping),
        (&["swimming"], Q::Swimming),
        (&["gliding"], Q::Gliding),
        (&["climbing"], Q::Climbing),
        (&["riding"], Q::Riding),
        (&["online"], Q::Online),
    ];
    if let Some((_, quality)) = QUALITIES.iter().find(|(words, _)| line.one_of(words)) {
        return Some(*quality);
    }
    // In `is air or water` it is one of several kinds of block.
    let start = line.at;
    if line.word("air") && !is_word(line, 0, "or") && line.peek() != Some(&Token::Sign(",")) {
        return Some(Q::Air);
    }
    line.at = start;
    None
}

fn sky(line: &mut Phrase) -> Option<Sky> {
    for (words, sky) in [
        (&["daytime", "day time", "day"][..], Sky::Day),
        (&["nighttime", "night time", "night"], Sky::Night),
        (&["raining", "rainy", "rain"], Sky::Raining),
        (
            &["thundering", "stormy", "thunderstorm", "thunder"],
            Sky::Thundering,
        ),
        (&["sunny", "clear", "dry"], Sky::Clear),
    ] {
        if line.one_of(words) {
            return Some(sky);
        }
    }
    None
}

/// A word that is only a value next to certain things, such as `plains`.
fn special_word(left: &Expr, line: &mut Phrase) -> Option<String> {
    let start = line.at;
    line.one_of(&["the", "a", "an"]);
    let word = match left {
        Expr::World(world) => match &**world {
            WorldExpr::Biome(_) => line
                .name(|name| {
                    Biome::ALL_IDENTS
                        .iter()
                        .any(|i| crate::bot::short(&i.to_string()) == name)
                })
                .map(|name| name.replace('_', " ")),
            WorldExpr::Facing(_) | WorldExpr::Direction(..) => compass(line)
                .and_then(|c| Compass::NAMES.iter().find(|(_, other)| *other == c))
                .map(|(name, _)| *name)
                .or_else(|| ["up", "down"].into_iter().find(|w| line.word(w)))
                .map(str::to_owned),
            WorldExpr::Fact(WorldFact::Difficulty) => ["peaceful", "easy", "normal", "hard"]
                .into_iter()
                .find(|w| line.word(w))
                .map(str::to_owned),
            _ => None,
        },
        Expr::Prop(Prop::World, _) | Expr::EventValue(EventValue::World) => [
            ("overworld", "overworld"),
            ("nether", "the nether"),
            ("end", "the end"),
        ]
        .into_iter()
        .find(|(word, _)| line.word(word))
        .map(|(_, name)| name.to_owned()),
        _ => None,
    };
    if word.is_none() {
        line.at = start;
    }
    word
}

fn needs_bot(who: &Expr, what: &str) -> Parsed<()> {
    if matches!(who, Expr::Bot) {
        Ok(())
    } else {
        Err(format!("only bot can be checked for what it can {what}"))
    }
}

impl Scope {
    pub(super) fn move_effect(&mut self, line: &mut Phrase) -> Parsed<Option<Statement>> {
        let start = line.at;
        let found = self.movement(line)?;
        if found.is_none() {
            line.at = start;
        }
        Ok(found.map(|m| Statement::Move(Box::new(m))))
    }

    fn movement(&mut self, line: &mut Phrase) -> Parsed<Option<Move>> {
        let made = line.one_of(&["make bot", "make the bot"]);
        let Some(verb) = line.any_word() else {
            return Ok(None);
        };
        let verb = verb.to_lowercase();
        if made && !matches!(verb.as_str(), "start" | "stop") {
            return Ok(None);
        }
        Ok(match verb.as_str() {
            "start" | "stop" => {
                let on = verb == "start";
                if on
                    && line.one_of(&[
                        "going to",
                        "walking to",
                        "walking towards",
                        "running to",
                        "moving to",
                    ])
                {
                    let target = self.place(line)?;
                    let options = self.options(line, true)?;
                    return Ok(Some(Move::StartGoing {
                        target,
                        range: options.range,
                        dig: options.dig,
                        limit: options.limit,
                    }));
                }
                if line.word("riding") {
                    return Ok((!on).then_some(Move::Dismount));
                }
                let key = if line.one_of(&["sneaking", "crouching", "shifting"]) {
                    Key::Sneak
                } else if line.one_of(&["sprinting", "running"]) {
                    Key::Sprint
                } else if line.word("jumping") {
                    Key::Jump
                } else {
                    return Ok(None);
                };
                Some(Move::Hold(key, on, None))
            }
            "sneak" | "crouch" => {
                let time = self.time(line)?;
                Some(Move::Hold(Key::Sneak, true, time))
            }
            "unsneak" => Some(Move::Hold(Key::Sneak, false, None)),
            "jump" => self.jumps(line)?,
            "go" | "walk" | "move" | "run" | "sprint" | "strafe" => self.steps(&verb, line)?,
            "flee" => {
                line.expect(&["from"])?;
                Some(self.flee(line)?)
            }
            "get" if line.word("off") => {
                line.one_of(&["the", "a"]);
                line.one_of(&["vehicle", "horse", "boat", "minecart"]);
                Some(Move::Dismount)
            }
            "get" if line.phrase("away from") => Some(self.flee(line)?),
            "dismount" => Some(Move::Dismount),
            "look" | "face" => self.looks(line)?,
            "turn" => Some(self.turns(line)?),
            "swim" => {
                line.expect(&["up", "to the surface", "to surface"])?;
                Some(Move::SwimUp)
            }
            "stay" => {
                let range = if line.word("within") {
                    let range = self.blocks(line)?;
                    line.expect(&["of", "from"])?;
                    range
                } else {
                    line.expect(&["near", "close to"])?;
                    Expr::Const(Value::Number(5.0))
                };
                let near = self.place(line)?;
                let time = self.time(line)?;
                Some(Move::Stay { near, range, time })
            }
            "patrol" => {
                line.one_of(&["between", "around", "through"]);
                let places = self.list(line)?;
                Some(Move::Patrol(places, self.how_long(line)?))
            }
            "circle" => {
                line.word("around");
                let around = self.expr(line)?;
                let mut radius = None;
                if line.one_of(&["staying", "at", "from"]) {
                    radius = Some(self.blocks(line)?);
                    line.word("away");
                }
                Some(Move::Circle {
                    around,
                    radius,
                    long: self.how_long(line)?,
                })
            }
            "set" | "add" | "remove" => self.change(&verb, line),
            _ => None,
        })
    }

    fn time(&mut self, line: &mut Phrase) -> Parsed<Option<Expr>> {
        if !line.word("for") {
            return Ok(None);
        }
        let time = self.expr(line)?;
        if matches!(time, Expr::Const(Value::Number(_))) {
            return Err("say how long, such as for 5 seconds".into());
        }
        Ok(Some(time))
    }

    fn how_long(&mut self, line: &mut Phrase) -> Parsed<HowLong> {
        if let Some(time) = self.time(line)? {
            return Ok(HowLong::Time(time));
        }
        if line.word("once") {
            return Ok(HowLong::Times(Expr::Const(Value::Number(1.0))));
        }
        if line.done() {
            return Ok(HowLong::Open);
        }
        let times = self.expr(line)?;
        line.expect(&["times", "time"])?;
        Ok(HowLong::Times(times))
    }

    fn options(&mut self, line: &mut Phrase, with_range: bool) -> Parsed<Options> {
        let mut options = Options::default();
        loop {
            if with_range && line.one_of(&["stopping", "and stop"]) {
                options.range = Some(self.blocks(line)?);
                line.expect(&["away", "from it"])?;
            } else if line.one_of(&["digging through blocks", "and dig", "digging"]) {
                options.dig = true;
            } else if line.one_of(UP_TO) {
                options.limit = Some(self.expr(line)?);
            } else {
                return Ok(options);
            }
        }
    }

    fn jumps(&mut self, line: &mut Phrase) -> Parsed<Option<Move>> {
        if let Some(side) = way_or_nothing(line) {
            return Ok(Some(Move::Step {
                side,
                far: None,
                jump: true,
                sprint: false,
            }));
        }
        if let Some(time) = self.time(line)? {
            return Ok(Some(Move::Hold(Key::Jump, true, Some(time))));
        }
        if line.done() {
            return Ok(None);
        }
        let times = self.expr(line)?;
        line.expect(&["times", "time"])?;
        Ok(Some(Move::JumpTimes(times)))
    }

    /// Walking a way, or to only some coordinates.
    fn steps(&mut self, verb: &str, line: &mut Phrase) -> Parsed<Option<Move>> {
        if line.phrase("away from") {
            return Ok(Some(self.flee(line)?));
        }
        let mut side = way_or_nothing(line);
        if side.is_none() && line.word("to") {
            return self.column(line);
        }
        let mut far = None;
        if side.is_none() {
            // `walk 5 blocks north`
            if !matches!(line.peek(), Some(Token::Number(_) | Token::Var(_))) {
                return Ok(None);
            }
            far = Some(self.blocks(line)?);
            side = way(line);
            if side.is_none() {
                return Err(format!(
                    "say which way, such as forward or north{}",
                    line.before()
                ));
            }
        }
        let (mut jump, mut sprint) = (false, matches!(verb, "run" | "sprint"));
        loop {
            if line.one_of(&["while jumping", "and jump", "jumping"]) {
                jump = true;
            } else if line.one_of(&["while sprinting", "sprinting"]) {
                sprint = true;
            } else if far.is_none() && !line.done() {
                far = match self.time(line)? {
                    None => Some(self.blocks(line)?),
                    time => time,
                };
            } else {
                break;
            }
        }
        // Without a distance, `jump` would mean a single leap.
        let far = far.or(Some(Expr::Const(Value::Number(1.0))));
        Ok(side.map(|side| Move::Step {
            side,
            far,
            jump,
            sprint,
        }))
    }

    /// `x 10 and z 20` or `y 40`.
    fn column(&mut self, line: &mut Phrase) -> Parsed<Option<Move>> {
        if line.word("x") {
            line.sign(":");
            let x = self.expr(line)?;
            line.sign(",");
            line.word("and");
            line.expect(&["z"])?;
            line.sign(":");
            let z = self.expr(line)?;
            let Options { dig, limit, .. } = self.options(line, false)?;
            return Ok(Some(Move::GoColumn { x, z, dig, limit }));
        }
        if line.one_of(&["y", "height"]) {
            line.sign(":");
            let y = self.expr(line)?;
            let Options { dig, limit, .. } = self.options(line, false)?;
            return Ok(Some(Move::GoHeight { y, dig, limit }));
        }
        Ok(None)
    }

    fn flee(&mut self, line: &mut Phrase) -> Parsed<Move> {
        let from = self.place(line)?;
        let (mut distance, mut limit) = (None, None);
        loop {
            if line.word("until") {
                distance = Some(self.blocks(line)?);
                line.expect(&["away"])?;
            } else if line.one_of(UP_TO) {
                limit = Some(self.expr(line)?);
            } else {
                return Ok(Move::Flee {
                    from,
                    distance,
                    limit,
                });
            }
        }
    }

    fn looks(&mut self, line: &mut Phrase) -> Parsed<Option<Move>> {
        if line.one_of(&["straight ahead", "ahead"]) {
            let level = Expr::Const(Value::Number(0.0));
            return Ok(Some(Move::FaceAngles(None, Some(level))));
        }
        line.one_of(&["at", "with"]);
        let mut angles = (None, None);
        loop {
            if line.word("yaw") {
                angles.0 = Some(self.expr(line)?);
            } else if line.word("pitch") {
                angles.1 = Some(self.expr(line)?);
            } else {
                break;
            }
            line.one_of(&["degrees", "degree"]);
            line.sign(",");
            line.word("and");
        }
        if angles.0.is_some() || angles.1.is_some() {
            return Ok(Some(Move::FaceAngles(angles.0, angles.1)));
        }
        if is_word(line, -1, "at") || is_word(line, -1, "with") {
            return Ok(None);
        }
        for (word, side) in [("up", Side::Up), ("down", Side::Down)] {
            if line.word(word) {
                return Ok(Some(if line.done() {
                    Move::Face(side)
                } else {
                    Move::Turn(side, self.degrees(line)?)
                }));
            }
        }
        Ok(way(line).map(Move::Face))
    }

    fn degrees(&mut self, line: &mut Phrase) -> Parsed<Expr> {
        let degrees = self.expr(line)?;
        line.one_of(&["degrees", "degree"]);
        Ok(degrees)
    }

    fn turns(&mut self, line: &mut Phrase) -> Parsed<Move> {
        if line.one_of(&["around", "round"]) {
            return Ok(Move::Face(Side::Behind));
        }
        let side = |line: &mut Phrase| {
            line.phrase("to the");
            [
                ("left", Side::Left),
                ("right", Side::Right),
                ("up", Side::Up),
                ("down", Side::Down),
            ]
            .into_iter()
            .find(|(word, _)| line.word(word))
            .map(|(_, side)| side)
        };
        let wrong = "write it like turn left 90 degrees";
        if let Some(side) = side(line) {
            line.word("by");
            let degrees = if line.done() {
                Expr::Const(Value::Number(90.0))
            } else {
                self.degrees(line)?
            };
            return Ok(Move::Turn(side, degrees));
        }
        if line.done() {
            return Err(wrong.into());
        }
        let degrees = self.degrees(line)?;
        let side = side(line).ok_or(wrong)?;
        Ok(Move::Turn(side, degrees))
    }

    /// `set y-coordinate of {place} to 5`. Anything else isn't for us, so
    /// mistakes are left for the usual `set` to report.
    fn change(&mut self, verb: &str, line: &mut Phrase) -> Option<Move> {
        let (change, before) = match verb {
            "set" => (Change::Set, None),
            "add" => (Change::Add, Some("to")),
            _ => (Change::Remove, Some("from")),
        };
        let mut value = None;
        if let Some(word) = before {
            value = Some(self.expr(line).ok()?);
            line.word(word).then_some(())?;
        }
        line.word("the");
        let (coord, var) = if let Some(coord) = coord(line) {
            line.word("of").then_some(())?;
            line.word("the");
            (coord, self.bot_or_var(line)?)
        } else {
            let of = self.bot_or_var(line)?;
            line.sign("'s").then_some(())?;
            (coord(line)?, of)
        };
        if change == Change::Set {
            line.word("to").then_some(())?;
            value = Some(self.expr(line).ok()?);
        }
        Some(Move::Change(change, coord, var, value?))
    }

    fn bot_or_var(&mut self, line: &mut Phrase) -> Option<Option<VarRef>> {
        if line.word("bot") {
            return Some(None);
        }
        self.var(line).ok().filter(|v| !v.list).map(Some)
    }

    /// The place something is of: `10, 64, -5` or a single value.
    fn thing(&mut self, line: &mut Phrase) -> Parsed<Expr> {
        if matches!(line.peek(), Some(Token::Number(_) | Token::Sign("-" | "~"))) {
            self.place(line)
        } else {
            self.power(line)
        }
    }

    /// `~ ~2 ~-5`, where `~` is the bot's own coordinate.
    pub(super) fn relative_place(&mut self, line: &mut Phrase) -> Option<Expr> {
        fn axes(line: &mut Phrase, i: usize) -> Option<Vec<Expr>> {
            if i == 3 {
                return Some(vec![]);
            }
            if i > 0 {
                line.sign(",");
            }
            let start = line.at;
            let number = |line: &mut Phrase| {
                let minus = line.sign("-");
                let Some(Token::Number(n)) = line.peek() else {
                    return None;
                };
                line.at += 1;
                Some(Expr::Const(Value::Number(if minus { -n } else { *n })))
            };
            if !line.sign("~") {
                let mut out = vec![number(line)?];
                out.extend(axes(line, i + 1)?);
                return Some(out);
            }
            let own = |i| WorldExpr::Own([Coord::X, Coord::Y, Coord::Z][i]).into();
            // In `~ 5 ~` the 5 may belong to the first or stand alone, and
            // only the rest tells.
            if let Some(n) = number(line)
                && let Some(rest) = axes(line, i + 1)
            {
                let mut out = vec![Expr::Math(Box::new(own(i)), '+', Box::new(n))];
                out.extend(rest);
                return Some(out);
            }
            line.at = start + 1;
            let mut out = vec![own(i)];
            out.extend(axes(line, i + 1)?);
            Some(out)
        }
        let start = line.at;
        if !line.tokens[start..]
            .iter()
            .take(7)
            .any(|t| *t == Token::Sign("~"))
        {
            return None;
        }
        let place = axes(line, 0).and_then(|a| <[Expr; 3]>::try_from(a).ok());
        if place.is_none() {
            line.at = start;
        }
        place.map(|axes| Expr::Place(Box::new(axes)))
    }

    /// What follows `'s`.
    pub(super) fn world_owned(&mut self, value: Expr, line: &mut Phrase) -> Result<Expr, Expr> {
        let start = line.at;
        if matches!(value, Expr::Bot)
            && let Some(found) = bot_prop(line)
        {
            return Ok(found.into());
        }
        if let Some(build) = world_prop(line) {
            return Ok(build(value));
        }
        line.at = start;
        Err(value)
    }

    /// `3 blocks above` and the like, after the number.
    pub(super) fn offset_after(&mut self, number: Expr, line: &mut Phrase) -> Parsed<Expr> {
        if !matches!(
            number,
            Expr::Const(Value::Number(_))
                | Expr::Var(_)
                | Expr::Math(..)
                | Expr::LoopValue(_)
                | Expr::Call(..)
        ) {
            return Ok(number);
        }
        Ok(match offset(line) {
            Some(side) => WorldExpr::Offset(number, side, self.thing(line)?).into(),
            None => number,
        })
    }

    pub(super) fn world_phrase(&mut self, line: &mut Phrase) -> Parsed<Option<Expr>> {
        let start = line.at;
        let found = self.world_expr(line)?;
        if found.is_none() {
            line.at = start;
        }
        Ok(found)
    }

    fn world_expr(&mut self, line: &mut Phrase) -> Parsed<Option<Expr>> {
        if let Some(fact) = fact(line) {
            return Ok(Some(WorldExpr::Fact(fact).into()));
        }
        let start = line.at;
        if line.one_of(&["block bot is looking at", "block the bot is looking at"]) {
            return Ok(Some(WorldExpr::TargetBlock.into()));
        }
        if line.one_of(&[
            "entity bot is looking at",
            "entity the bot is looking at",
            "mob bot is looking at",
            "player bot is looking at",
        ]) {
            return Ok(Some(WorldExpr::TargetEntity.into()));
        }
        if let Some(found) = bot_prop(line) {
            // `vehicle of nearest player` asks about someone else.
            if !line.one_of(&["of bot", "of the bot"]) && is_word(line, 0, "of") {
                return Ok(None);
            }
            return Ok(Some(found.into()));
        }
        if line.one_of(&["block state", "state"]) {
            if !matches!(line.peek(), Some(Token::Text(_))) {
                return Ok(None);
            }
            let name = self.primary(line)?;
            line.expect(&["of", "at"])?;
            return Ok(Some(WorldExpr::State(name, self.thing(line)?).into()));
        }
        for (words, is_block) in [(&["block"][..], true), (&["location", "position"], false)] {
            if !line.one_of(words) {
                continue;
            }
            let number = match line.peek() {
                Some(Token::Number(n)) => {
                    line.at += 1;
                    Some(Expr::Const(Value::Number(*n)))
                }
                Some(Token::Var(name)) => {
                    line.at += 1;
                    Some(Expr::Var(self.var_ref(name)?))
                }
                _ => None,
            };
            if number.is_some() {
                line.one_of(UNITS);
            }
            if let Some(side) = side_of(line) {
                let number = number.unwrap_or(Expr::Const(Value::Number(1.0)));
                let place = WorldExpr::Offset(number, side, self.thing(line)?).into();
                return Ok(Some(if is_block {
                    Expr::BlockAt(Box::new(place))
                } else {
                    place
                }));
            }
            line.at = start;
        }
        for (words, build) in [
            (
                &["horizontal distance", "flat distance"][..],
                WorldExpr::FlatDistance as fn(Expr, Expr) -> WorldExpr,
            ),
            (
                &["vertical distance", "height difference"],
                WorldExpr::HeightDistance,
            ),
            (&["direction"], WorldExpr::Direction),
        ] {
            if line.one_of(words) {
                if line.word("to") {
                    return Ok(Some(build(Expr::Bot, self.thing(line)?).into()));
                }
                if !line.one_of(&["between", "from"]) {
                    return Ok(None);
                }
                let a = self.thing(line)?;
                line.expect(&["and", "to"])?;
                return Ok(Some(build(a, self.thing(line)?).into()));
            }
        }
        if line.one_of(&[
            "midpoint of",
            "midpoint between",
            "mid-point of",
            "mid-point between",
            "middle between",
        ]) {
            let a = self.thing(line)?;
            line.expect(&["and"])?;
            return Ok(Some(WorldExpr::Midpoint(a, self.thing(line)?).into()));
        }
        line.one_of(&["all of the", "all the", "all"]);
        if line.word("blocks") {
            let build = if line.one_of(&["between", "from"]) {
                WorldExpr::Line
            } else if line.word("within") {
                WorldExpr::Box
            } else {
                return Ok(None);
            };
            // `blocks within 5 blocks of` isn't about two corners.
            let Ok(a) = self.thing(line) else {
                return Ok(None);
            };
            if !line.one_of(&["and", "to"]) {
                return Ok(None);
            }
            return Ok(Some(build(a, self.thing(line)?).into()));
        }
        line.at = start;
        if let Some(build) = world_prop(line)
            && line.one_of(&["of", "at", "in"])
        {
            return Ok(Some(build(self.thing(line)?)));
        }
        Ok(None)
    }

    /// `it is night`
    pub(super) fn sky_cond(&mut self, line: &mut Phrase) -> Option<Cond> {
        let start = line.at;
        if line.word("it") {
            let negate = line.one_of(&["is not", "isn't"]);
            if negate || line.word("is") || line.sign("'s") {
                let negate = negate || line.word("not");
                if let Some(sky) = sky(line) {
                    return Some(negated(negate, WorldCond::Sky(sky)));
                }
            }
        }
        line.at = start;
        None
    }

    /// Conditions about the world, or the left side back if it isn't one.
    pub(super) fn world_comparison(
        &mut self,
        left: Expr,
        line: &mut Phrase,
    ) -> Parsed<Result<Cond, Expr>> {
        for (words, negate) in [
            (
                &[
                    "can see",
                    "is able to see",
                    "has line of sight to",
                    "has a line of sight to",
                ][..],
                false,
            ),
            (
                &[
                    "can't see",
                    "cannot see",
                    "can not see",
                    "isn't able to see",
                    "has no line of sight to",
                ],
                true,
            ),
        ] {
            if line.one_of(words) {
                needs_bot(&left, "see")?;
                let what = Cond::Near(Box::new(NearCond::Sees(self.place(line)?)));
                return Ok(Ok(if negate {
                    Cond::Not(Box::new(what))
                } else {
                    what
                }));
            }
        }
        for (words, negate) in [
            (&["can reach", "can walk to", "can get to"][..], false),
            (
                &[
                    "can't reach",
                    "cannot reach",
                    "can not reach",
                    "can't walk to",
                    "cannot walk to",
                    "can't get to",
                    "cannot get to",
                ],
                true,
            ),
        ] {
            if line.one_of(words) {
                needs_bot(&left, "reach")?;
                let what = WorldCond::CanReach(self.place(line)?);
                return Ok(Ok(negated(negate, what)));
            }
        }
        if line.one_of(&["stops moving", "stopped moving", "has stopped moving"]) {
            return Ok(Ok(negated(true, WorldCond::Is(left, Quality::Moving))));
        }
        let start = line.at;
        let negate = line.one_of(&["is not", "are not", "isn't", "aren't"]);
        if !negate && !line.one_of(&["is", "are"]) {
            return Ok(Err(left));
        }
        if matches!(&left, Expr::World(w)
            if matches!(**w, WorldExpr::Fact(WorldFact::Time | WorldFact::Weather)))
        {
            if let Some(sky) = sky(line) {
                return Ok(Ok(negated(negate, WorldCond::Sky(sky))));
            }
        } else if line.word("offline") {
            return Ok(Ok(negated(!negate, WorldCond::Is(left, Quality::Online))));
        } else if let Some(quality) = quality(line) {
            return Ok(Ok(negated(negate, WorldCond::Is(left, quality))));
        }
        line.at = start;
        Ok(Err(left))
    }

    /// The right side of `is`, where `plains` may be a biome.
    pub(super) fn right_side(&mut self, left: &Expr, line: &mut Phrase) -> Parsed<Expr> {
        match special_word(left, line) {
            Some(word) => Ok(Expr::Const(Value::Text(word))),
            None => self.expr(line),
        }
    }
}

fn negated(negate: bool, cond: WorldCond) -> Cond {
    let cond = Cond::from(cond);
    if negate {
        Cond::Not(Box::new(cond))
    } else {
        cond
    }
}

#[cfg(test)]
mod tests {
    use super::super::*;

    fn parse(source: &str) -> Result<Program, String> {
        super::super::parse(source, &[])
    }

    #[test]
    fn moving_and_places_are_understood() {
        for line in [
            "sneak",
            "sneak for 3 seconds",
            "start sneaking",
            "make bot start sneaking",
            "stop sprinting",
            "walk forward",
            "walk forward 5 blocks while jumping",
            "walk backwards for 2 seconds",
            "walk 5 blocks north",
            "move left {_n} blocks",
            "sprint north-west for 10 ticks",
            "run forward 10 blocks",
            "jump 3 times",
            "jump for 5 seconds",
            "jump forward",
            "look north",
            "look up",
            "look up 20 degrees",
            "look at yaw 90 and pitch -10",
            "look at 1, 2, 3",
            "face south east",
            "turn left",
            "turn 45 degrees to the right",
            "turn around",
            "go to x 10 and z -20",
            "go to x {_x}, z {_z} for up to 1 minute",
            "go to y 12 digging",
            "go to ~ ~ ~5",
            "go to ~-3 ~ ~",
            "go to 5 blocks north of bot",
            "go to {home} for up to 3 seconds",
            "start going to {home} stopping 2 blocks away",
            "move away from nearest creeper until 20 blocks away",
            "flee from nearest monster",
            "stay within 5 blocks of {home} for 1 minute",
            "stay near nearest player",
            "patrol {places::*} 3 times",
            "patrol between {a} and {b} for 5 minutes",
            "circle around nearest cow staying 4 blocks away once",
            "dismount",
            "get off the horse",
            "swim up",
            "set y-coordinate of {home} to 64",
            "add 3 to {home}'s x",
            "remove 1 from z coord of {home}",
            "set bot's yaw to 90",
            "set {_x} to 1",
            "add 1 to {x}",
            "set {_p} to block 2 north of bot",
            "set {_p} to the block in front of bot",
            "set {_p} to location 5 meters behind nearest player",
            "set {_p} to location of nearest player",
            "set {_p} to {_n} blocks above 2 blocks north of {home}",
            "set {_p} to bot's position + vector(1, 0, 0) * 3",
            "set {_n} to horizontal distance to {home}",
            "set {_n} to midpoint of {a} and {b}",
            "set {_b::*} to all blocks within {a} and {b}",
            "set {_b::*} to blocks between 1, 2, 3 and 4, 5, 6",
            "set {_b} to highest block at {home}",
            "set {_b} to block state \"half\" of target block",
            "set {_n} to number of online players",
            "loop all online players:\n\tprint loop-value",
        ] {
            parse(line).unwrap_or_else(|e| panic!("{line}: {e}"));
        }
    }

    #[test]
    fn world_checks_are_understood() {
        for cond in [
            "it is night",
            "it's raining",
            "it isn't day or it is not thundering",
            "time in world is night",
            "hour of day is greater than 12",
            "weather is not rain",
            "biome at bot is plains or snowy taiga",
            "bot's biome is not dark forest",
            "bot's world is the nether",
            "difficulty is peaceful or easy",
            "facing of bot is north or south-west",
            "direction to {home} is not north east",
            "light level of block above bot is less than 8",
            "age of nearest wheat is 7",
            "nearest wheat is fully grown",
            "nearest oak door is not open",
            "block below bot is solid and block above bot is air",
            "block below bot is air or water",
            "{home} is loaded",
            "bot can see nearest player",
            "bot can't reach 1, 2, 3",
            "bot is sneaking or bot is on the ground",
            "bot is not in water",
            "nearest player is burning",
            "bot has stopped moving",
            "\"Steve\" is online",
            "chunk of bot is chunk of {home}",
            "bot's ping is at most 100",
            "x-coord of bot is greater than 5",
        ] {
            parse(&format!("if {cond}:\n\tjump")).unwrap_or_else(|e| panic!("{cond}: {e}"));
        }
        for wrong in ["walk 5 blocks", "turn", "sneak for 5", "jump high"] {
            assert!(parse(wrong).is_err(), "{wrong}");
        }
        assert!(parse("if nearest cow can see bot:\n\tjump").is_err());
    }
}
