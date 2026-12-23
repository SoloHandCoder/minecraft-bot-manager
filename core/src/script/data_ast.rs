//! Lists, texts, numbers, time and the finer points of control flow.

use super::{
    args::{Pattern, Type},
    ast::{Cond, Expr, Line, Statement, VarRef},
};

#[derive(Debug)]
pub enum DataExpr {
    /// `5 of {_item}`.
    ItemsOf(Expr, Expr),
    /// The second one if the first isn't set.
    Otherwise(Expr, Expr),
    /// The first if the condition holds, or else the second.
    Choice(Cond, Expr, Expr),
    Whether(Cond),
    /// Compares true if any of them does.
    AnyOf(Expr),
    /// Keeps the indexes when put in a list.
    Keyed(Expr),
    Order(Order, Expr),
    Elements(Which, Expr),
    /// The indexes of a list, sorted by value if asked: true is descending.
    Indexes(Expr, Option<bool>),
    PositionOf {
        what: Expr,
        of: Expr,
        which: Which,
    },
    Except(Expr, Expr),
    Where(Expr, Cond),
    Mapped(Expr, Expr),
    Input,
    InputIndex,
    /// The last one is true for whole numbers only.
    Numbers(Expr, Expr, bool),
    DeepSize(VarRef),

    Join(Expr, Option<Expr>),
    Split {
        text: Expr,
        at: Expr,
        same_case: bool,
        /// Leaves out an empty text at the end.
        trim: bool,
    },
    Words(Expr),
    Case(Case, Expr),
    Trimmed(Expr),
    Repeated(Expr, Expr),
    Characters(Which, Expr),
    /// From one character to another, as one text.
    Substring(Expr, Expr, Expr),
    ParsedAs(Expr, Type),
    ParsedWith(Expr, Pattern),

    Now,
    UnixTime(Option<Expr>),
    FromUnix(Expr),
    Since(Expr),
    Until(Expr),
    /// A date moved by a time. The number is 1 or -1.
    Moved(Option<Expr>, Expr, f64),
    Formatted(Expr, Option<Expr>),
    /// How many whole units of this many seconds.
    In(Expr, f64),
    Difference(Expr, Expr),
    Rounded(Expr, fn(f64) -> f64),

    LoopCount(usize),
    LoopPrevious(usize),
    LoopNext(usize),
    /// What was written after a command.
    Args(Option<Which>),
    BuiltIn(String, Vec<Expr>),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Order {
    Sorted,
    ByLetter,
    Reversed,
    Shuffled,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Case {
    Upper,
    Lower,
    /// Only makes the first letter of each word large.
    Proper,
    /// Makes the others small too.
    StrictProper,
}

/// Which of several things.
#[derive(Debug)]
pub enum Which {
    All,
    First,
    Last,
    FirstOf(Expr),
    LastOf(Expr),
    At(Expr),
    /// Counted from the end.
    AtLast(Expr),
    Between(Expr, Expr),
    /// True for no element twice.
    Random(Expr, bool),
}

#[derive(Debug)]
pub enum DataCond {
    /// The last one is true for the end.
    Starts(Expr, Expr, bool),
    Between(Expr, Expr, Expr),
    In(Expr, Expr),
    All(Vec<Cond>),
    Any(Vec<Cond>),
}

#[derive(Debug)]
pub enum DataStatement {
    /// An effect with an `if` after it.
    OnlyIf(Cond, Box<Statement>),
    DoWhile(Cond, Vec<Line>),
    For {
        index: Option<VarRef>,
        value: Option<VarRef>,
        list: Expr,
        body: Vec<Line>,
    },
    RemoveAll(Expr, VarRef),
    Delete(Vec<VarRef>),
    Replace {
        what: Expr,
        with: Expr,
        var: VarRef,
        first: bool,
        same_case: bool,
    },
    Sort {
        var: VarRef,
        descending: bool,
        by: Option<Expr>,
    },
    Map(VarRef, Expr),
}
