use super::{
    act_ast::{ActCond, ActEffect, ActEvent, ActExpr, ActProp},
    args::{Command, Type},
    data_ast::{DataCond, DataExpr, DataStatement},
    move_ast::{Move, WorldCond, WorldExpr},
    near::{NearCond, NearExpr},
    value::Value,
};

#[derive(Debug, Default)]
pub struct Program {
    pub triggers: Vec<Trigger>,
    pub functions: Vec<Function>,
    pub commands: Vec<Command>,
    pub defaults: Vec<(DefaultName, Expr)>,
}

/// The name of a variable, split where any value fits.
pub type DefaultName = Vec<String>;

#[derive(Debug)]
pub struct Trigger {
    pub event: Event,
    /// What the event is limited to, such as `diamond_ore`. Empty for anything.
    pub about: Vec<String>,
    pub body: Vec<Line>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    Start,
    Chat,
    Death,
    Damage,
    PlayerJoin,
    PlayerQuit,
    /// A line was typed in the console.
    Console,
    BotJoined,
    BotLeft,
    /// In seconds.
    Every(f64),
    Act(ActEvent),
    /// One of the program's commands.
    Command(usize),
}

/// Bots of ours.
#[derive(Debug)]
pub enum TeamExpr {
    /// The one that the event happened to.
    Event,
    /// The one that `bot` stands for.
    Current,
    /// All that are online.
    All,
    Named(Box<Expr>),
}

#[derive(Debug)]
pub enum TeamStatement {
    /// Does the lines as each of the bots, one after the other.
    As(Expr, Vec<Line>),
    /// One effect, which all the bots do at once.
    Make(Expr, Box<Statement>),
}

/// A function's name, after its script if that is another one.
pub type FunctionKey = (Option<String>, String);

#[derive(Debug)]
pub struct Function {
    pub name: String,
    /// The script it comes from, if that is another one.
    pub script: Option<String>,
    pub params: Vec<Param>,
    /// The type it gives back, and whether that is a list.
    pub gives: Option<(Type, bool)>,
    pub body: Vec<Line>,
}

#[derive(Debug)]
pub struct Param {
    pub name: String,
    pub kind: Type,
    /// Takes a list.
    pub many: bool,
    pub default: Option<Expr>,
}

#[derive(Debug)]
pub struct Line {
    pub number: usize,
    pub kind: Statement,
}

#[derive(Debug)]
pub enum Statement {
    If(Vec<(Cond, Vec<Line>)>, Vec<Line>),
    While(Cond, Vec<Line>),
    LoopTimes(Expr, Vec<Line>),
    LoopList(Expr, Vec<Line>),
    /// Stops the trigger unless it holds.
    Require(Cond),
    /// Ends this many of the sections it is in.
    Leave(usize),
    /// Goes on with the loop outside this many sections.
    Continue(usize),
    Stop,
    StopScript,
    Return(Option<Expr>),
    Team(TeamStatement),
    Call(Expr),

    Set(VarRef, Expr),
    Add(Expr, VarRef),
    Remove(Expr, VarRef),

    Say(Expr),
    Whisper(Expr, Expr),
    Print(Expr),
    Wait(Expr),
    WaitUntil(Cond, Option<Expr>),

    GoTo {
        target: Expr,
        /// How far away it may stop.
        range: Option<Expr>,
        dig: bool,
        limit: Option<Expr>,
    },
    Follow {
        target: Expr,
        distance: Option<Expr>,
        time: Option<Expr>,
    },
    StopMoving,
    Jump,
    LookAt(Expr),
    Mine(Expr),
    Use(Expr),
    Attack(Expr),
    Collect(Option<Expr>),
    Hold(Expr),
    Eat(Expr),
    UseHeld,
    Drop(Amount),
    Open(Expr),
    CloseChest,
    Take(Amount),
    Put(Amount),
    Buy {
        what: Amount,
        from: Expr,
        max_price: Option<Expr>,
    },
    Sell {
        what: Amount,
        to: Expr,
    },
    Act(Box<ActEffect>),
    Move(Box<Move>),
    Data(Box<DataStatement>),
}

#[derive(Debug)]
pub enum Amount {
    Everything,
    AllOf(Expr),
    Some(Expr),
}

#[derive(Debug)]
pub struct VarRef {
    pub local: bool,
    pub name: Vec<Part>,
    /// Ended in `::*`, which isn't part of the name.
    pub list: bool,
}

/// A piece of text: either fixed, or worked out when the script runs.
#[derive(Debug)]
pub enum Part {
    Fixed(String),
    Expr(Expr),
}

#[derive(Debug)]
pub enum Expr {
    Const(Value),
    Text(Vec<Part>),
    Var(VarRef),
    Math(Box<Expr>, char, Box<Expr>),
    /// A number and the seconds in its unit.
    Span(Box<Expr>, f64),
    Items(Box<Expr>, String),
    Place(Box<[Expr; 3]>),
    Many(Vec<Expr>),
    Bot,
    EventValue(EventValue),
    LoopValue(usize),
    LoopIndex(usize),
    Nearest(Find, Option<Box<Expr>>),
    All(Find, Option<Box<Expr>>),
    Player(Box<Expr>),
    BlockAt(Box<Expr>),
    /// A place some blocks higher (or lower).
    Above(Box<Expr>, f64),
    Distance(Box<Expr>, Box<Expr>),
    Random(Box<Expr>, Box<Expr>, bool),
    RandomOf(Box<Expr>),
    CountCarried(Box<Expr>),
    CountInChest(Box<Expr>),
    Size(Box<Expr>),
    ChestItems,
    Trades(Box<Expr>),
    FailureReason,
    Prop(Prop, Box<Expr>),
    Call(FunctionKey, Vec<Expr>),
    Team(TeamExpr),
    Act(ActExpr),
    World(Box<WorldExpr>),
    Data(Box<DataExpr>),
    Near(Box<NearExpr>),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum EventValue {
    Message,
    Player,
    Damage,
    World,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Prop {
    World,
    Health,
    Food,
    Level,
    Position,
    X,
    Y,
    Z,
    Name,
    Type,
    Amount,
    Profession,
    Inventory,
    HeldItem,
    Result,
    Price,
    Left,
    Length,
    Lowercase,
    Uppercase,
    Act(ActProp),
}

#[derive(Debug)]
pub enum Find {
    Block(String),
    /// `None` finds any kind.
    Entity(Option<String>),
    Monster,
    Villager(Option<String>),
    Dropped(Option<String>),
    /// A name that is only known when the script runs.
    Named(Box<Expr>),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Compare {
    Is,
    Greater,
    Less,
    AtLeast,
    AtMost,
}

#[derive(Debug)]
pub enum Cond {
    /// True if it holds for any of the values on the right.
    Compare(Expr, Compare, Vec<Expr>),
    Contains(Expr, Expr),
    IsSet(Expr),
    Has(Expr),
    HasRoom,
    Holding(Expr),
    Alive(Expr),
    Within(Expr, Expr, Expr),
    /// Out of 100.
    Chance(Expr),
    Worked,
    Truthy(Expr),
    Not(Box<Cond>),
    And(Box<Cond>, Box<Cond>),
    Or(Box<Cond>, Box<Cond>),
    Act(ActCond),
    World(Box<WorldCond>),
    Data(Box<DataCond>),
    Near(Box<NearCond>),
}
