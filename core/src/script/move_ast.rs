//! The parts of a script about moving, places and the world.

use super::ast::{Cond, Expr, VarRef};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Compass {
    North,
    East,
    South,
    West,
    NorthEast,
    SouthEast,
    SouthWest,
    NorthWest,
}

/// Which way something is from something else.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Side {
    Up,
    Down,
    Compass(Compass),
    Front,
    Behind,
    Left,
    Right,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Key {
    Sneak,
    Sprint,
    Jump,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Coord {
    X,
    Y,
    Z,
    Yaw,
    Pitch,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Change {
    Set,
    Add,
    Remove,
}

/// How long to do something for.
#[derive(Debug)]
pub enum HowLong {
    /// Until it is told to stop.
    Open,
    Time(Expr),
    Times(Expr),
}

#[derive(Debug)]
pub enum Move {
    /// Hold a key down, or let it go again.
    Hold(Key, bool, Option<Expr>),
    /// Walk without looking for a way.
    Step {
        side: Side,
        /// Holds blocks or a time.
        far: Option<Expr>,
        jump: bool,
        sprint: bool,
    },
    JumpTimes(Expr),
    SwimUp,
    /// Look this way.
    Face(Side),
    FaceAngles(Option<Expr>, Option<Expr>),
    /// Turn by this many degrees.
    Turn(Side, Expr),
    Change(Change, Coord, Option<VarRef>, Expr),
    GoColumn {
        x: Expr,
        z: Expr,
        dig: bool,
        limit: Option<Expr>,
    },
    GoHeight {
        y: Expr,
        dig: bool,
        limit: Option<Expr>,
    },
    /// Go there while the script carries on.
    StartGoing {
        target: Expr,
        range: Option<Expr>,
        dig: bool,
        limit: Option<Expr>,
    },
    Flee {
        from: Expr,
        distance: Option<Expr>,
        limit: Option<Expr>,
    },
    Stay {
        near: Expr,
        range: Expr,
        time: Option<Expr>,
    },
    Patrol(Expr, HowLong),
    Circle {
        around: Expr,
        radius: Option<Expr>,
        long: HowLong,
    },
    Dismount,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Light {
    Any,
    Sky,
    Block,
}

/// What `now` tells about the world.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum WorldFact {
    Time,
    Hour,
    Ticks,
    Days,
    Weather,
    Difficulty,
    OnlinePlayers,
    ServerAddress,
}

#[derive(Debug)]
pub enum WorldExpr {
    Offset(Expr, Side, Expr),
    /// `~`, the bot's own coordinate.
    Own(Coord),
    /// A coordinate with its decimals.
    Exact(Coord, Expr),
    Middle(Expr),
    Midpoint(Expr, Expr),
    FlatDistance(Expr, Expr),
    HeightDistance(Expr, Expr),
    Direction(Expr, Expr),
    Line(Expr, Expr),
    Box(Expr, Expr),
    Highest(Expr),
    Biome(Expr),
    Light(Light, Expr),
    Chunk(Expr),
    State(Expr, Expr),
    /// A state everyone knows, such as `age`.
    NamedState(&'static str, Expr),
    Facing(Expr),
    Ping(Expr),
    TargetBlock,
    TargetEntity,
    Vehicle,
    Fact(WorldFact),
}

/// Something that is true of a block or entity or not.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Quality {
    Solid,
    Air,
    Liquid,
    Transparent,
    Passable,
    Loaded,
    Grown,
    Open,
    Closed,
    Powered,
    Lit,
    Waterlogged,

    Sneaking,
    Sprinting,
    OnGround,
    InWater,
    InLava,
    Burning,
    Moving,
    Falling,
    Jumping,
    Swimming,
    Gliding,
    Climbing,
    Riding,
    Online,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Sky {
    Day,
    Night,
    Raining,
    Thundering,
    Clear,
}

#[derive(Debug)]
pub enum WorldCond {
    Is(Expr, Quality),
    CanSee(Expr),
    CanReach(Expr),
    Sky(Sky),
}

impl From<WorldCond> for Cond {
    fn from(cond: WorldCond) -> Self {
        Cond::World(Box::new(cond))
    }
}

impl From<WorldExpr> for Expr {
    fn from(expr: WorldExpr) -> Self {
        Expr::World(Box::new(expr))
    }
}

impl Compass {
    pub const NAMES: [(&'static str, Compass); 8] = [
        ("north", Compass::North),
        ("north-east", Compass::NorthEast),
        ("east", Compass::East),
        ("south-east", Compass::SouthEast),
        ("south", Compass::South),
        ("south-west", Compass::SouthWest),
        ("west", Compass::West),
        ("north-west", Compass::NorthWest),
    ];

    /// One step this way, in x and z.
    pub fn step(self) -> [f64; 2] {
        match self {
            Self::North => [0.0, -1.0],
            Self::NorthEast => [1.0, -1.0],
            Self::East => [1.0, 0.0],
            Self::SouthEast => [1.0, 1.0],
            Self::South => [0.0, 1.0],
            Self::SouthWest => [-1.0, 1.0],
            Self::West => [-1.0, 0.0],
            Self::NorthWest => [-1.0, -1.0],
        }
    }

    pub fn yaw(self) -> f64 {
        let [x, z] = self.step();
        yaw_towards(x, z)
    }
}

/// The yaw of someone looking this way: 0 is south, 90 west.
pub fn yaw_towards(x: f64, z: f64) -> f64 {
    (-x).atan2(z).to_degrees().rem_euclid(360.0)
}

/// The name of the nearest of the eight directions.
pub fn compass_name(yaw: f64) -> &'static str {
    let turned = (yaw - 180.0).rem_euclid(360.0);
    let eighth = (turned / 45.0).round() as usize % 8;
    Compass::NAMES[eighth].0
}
