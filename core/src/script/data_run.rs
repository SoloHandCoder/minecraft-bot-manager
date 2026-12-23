//! Runs lists, texts, numbers, time, commands and the finer points of control
//! flow.

use std::{cmp::Ordering, ops::Range, rc::Rc};

use super::*;
use crate::script::{
    args::{Answer, Type, words},
    data_ast::*,
    time,
};

/// Comparing every pair takes too long beyond this.
const PAIRS_LIMIT: usize = 20_000_000;

/// Where a loop is.
pub(super) struct Turn {
    pub index: String,
    pub value: Value,
    pub count: usize,
    /// Everything it goes over, if that is a list.
    pub list: Option<Rc<List>>,
}

impl Turn {
    /// For loops that only count.
    pub fn count(count: usize) -> Self {
        Self {
            index: count.to_string(),
            value: Value::Number(count as f64),
            count,
            list: None,
        }
    }

    pub fn of(list: &Rc<List>, at: usize) -> Self {
        let (index, value) = list[at].clone();
        Self {
            index,
            value,
            count: at + 1,
            list: Some(list.clone()),
        }
    }

    fn other(&self, step: isize) -> Value {
        let at = (self.count - 1).checked_add_signed(step);
        at.and_then(|at| self.list.as_ref()?.get(at))
            .map_or(Value::None, |(_, v)| v.clone())
    }
}

/// The index of a list as a value: a number if it looks like one.
pub(super) fn index_value(index: &str) -> Value {
    match index.parse::<f64>() {
        Ok(n) if n.is_finite() && n.to_string() == index => Value::Number(n),
        _ => Value::Text(index.to_owned()),
    }
}

/// Numbers things from 1.
pub(super) fn numbered(values: impl IntoIterator<Item = Value>) -> List {
    let values = values.into_iter().enumerate();
    values.map(|(i, v)| ((i + 1).to_string(), v)).collect()
}

fn values(list: List) -> Value {
    Value::List(list.into_iter().map(|(_, v)| v).collect())
}

/// What an `if` makes of how its lines ended.
pub(super) fn after_if(flow: Flow) -> Flow {
    match flow {
        Flow::EndSection | Flow::Leave(0 | 1) => Flow::Next,
        Flow::Leave(n) => Flow::Leave(n - 1),
        Flow::Continue(n) => Flow::Continue(n.saturating_sub(1)),
        other => other,
    }
}

/// The same for a loop. Nothing means that it goes on.
pub(super) fn after_turn(flow: Flow) -> Option<Flow> {
    match flow {
        Flow::Next | Flow::EndSection | Flow::Continue(0) => None,
        Flow::Continue(n) => Some(Flow::Continue(n - 1)),
        Flow::Leave(0 | 1) => Some(Flow::Next),
        Flow::Leave(n) => Some(Flow::Leave(n - 1)),
        other => Some(other),
    }
}

/// Sums with dates.
pub(super) fn date_math(a: &Value, op: char, b: &Value) -> Option<Value> {
    let ms = |seconds: f64| (seconds * 1000.0) as i64;
    match (a, op, b) {
        (Value::Date(a), '-', Value::Date(b)) => {
            Some(Value::Span(a.saturating_sub(*b) as f64 / 1000.0))
        }
        (Value::Date(d), '+', Value::Span(s)) | (Value::Span(s), '+', Value::Date(d)) => {
            Some(Value::Date(d.saturating_add(ms(*s))))
        }
        (Value::Date(d), '-', Value::Span(s)) => Some(Value::Date(d.saturating_sub(ms(*s)))),
        // How often one fits in the other.
        (Value::Span(a), '/', Value::Span(b)) if *b != 0.0 => Some(Value::Number(a / b)),
        _ => None,
    }
}

/// Used to sort: numbers first, then dates, then everything else by name.
type SortKey = (u8, f64, String);

fn sort_key(value: &Value) -> SortKey {
    match value {
        Value::Number(n) | Value::Span(n) => (0, *n, String::new()),
        Value::Date(n) => (1, *n as f64, String::new()),
        other => (2, 0.0, other.to_string().to_lowercase()),
    }
}

fn by_key(a: &SortKey, b: &SortKey) -> Ordering {
    (a.0.cmp(&b.0))
        .then(a.1.total_cmp(&b.1))
        .then_with(|| a.2.cmp(&b.2))
}

fn sorted(list: List, descending: bool) -> List {
    let keys = list.iter().map(|(_, v)| sort_key(v)).collect();
    sorted_by(list, keys, descending)
}

fn sorted_by(list: List, keys: Vec<SortKey>, descending: bool) -> List {
    let mut pairs: Vec<_> = keys.into_iter().zip(list).collect();
    pairs.sort_by(|(a, _), (b, _)| {
        let order = by_key(a, b);
        if descending { order.reverse() } else { order }
    });
    pairs.into_iter().map(|(_, entry)| entry).collect()
}

/// Where one text is in another. Unless asked, capital letters don't matter.
fn find_text(text: &str, part: &str, same_case: bool, most: usize) -> Vec<Range<usize>> {
    if part.is_empty() {
        return vec![];
    }
    // One letter stays one letter, so that both can be walked side by side.
    let fold = |text: &str| -> String {
        let lower = |c: char| {
            if same_case {
                c
            } else {
                c.to_lowercase().next().unwrap_or(c)
            }
        };
        text.chars().map(lower).collect()
    };
    let (folded, part) = (fold(text), fold(part));
    let letters = part.chars().count();
    let mut found = Vec::new();
    let mut walk = text.char_indices().zip(folded.char_indices());
    for (at, _) in folded.match_indices(&part).take(most) {
        let Some(((start, c), _)) = walk.find(|(_, (i, _))| *i == at) else {
            break;
        };
        let end = match letters {
            1 => start + c.len_utf8(),
            n => walk
                .nth(n - 2)
                .map_or(text.len(), |((i, c), _)| i + c.len_utf8()),
        };
        found.push(start..end);
    }
    found
}

fn replaced(
    text: &str,
    what: &str,
    with: &str,
    first: bool,
    same_case: bool,
) -> Did<Option<String>> {
    let found = find_text(text, what, same_case, if first { 1 } else { usize::MAX });
    if found.is_empty() {
        return Ok(None);
    }
    let mut out = String::new();
    let mut from = 0;
    for part in found {
        out.push_str(&text[from..part.start]);
        out.push_str(with);
        from = part.end;
        if out.len() > TEXT_LIMIT {
            return Err(TEXT_TOO_LONG.into());
        }
    }
    out.push_str(&text[from..]);
    if out.len() > TEXT_LIMIT {
        return Err(TEXT_TOO_LONG.into());
    }
    Ok(Some(out))
}

fn split(text: &str, at: &str, same_case: bool, trim: bool) -> Did<Vec<Value>> {
    let mut parts: Vec<&str> = if at.is_empty() {
        text.split("").filter(|c| !c.is_empty()).collect()
    } else {
        let mut parts = Vec::new();
        let mut from = 0;
        for part in find_text(text, at, same_case, usize::MAX) {
            parts.push(&text[from..part.start]);
            from = part.end;
        }
        parts.push(&text[from..]);
        parts
    };
    if trim && parts.last() == Some(&"") {
        parts.pop();
    }
    limited(parts.len())?;
    Ok(parts.into_iter().map(|p| Value::Text(p.into())).collect())
}

fn limited(len: usize) -> Did {
    if len > LIST_LIMIT {
        return Err(TOO_LONG.into());
    }
    Ok(())
}

fn change_case(text: &str, case: Case) -> String {
    match case {
        Case::Upper => text.to_uppercase(),
        Case::Lower => text.to_lowercase(),
        Case::Proper | Case::StrictProper => {
            let mut start = true;
            let mut out = String::with_capacity(text.len());
            for c in text.chars() {
                if start {
                    out.extend(c.to_uppercase());
                } else if case == Case::StrictProper {
                    out.extend(c.to_lowercase());
                } else {
                    out.push(c);
                }
                start = c.is_whitespace();
            }
            out
        }
    }
}

/// The same thing done to one text or to each in a list.
fn each_text(value: Value, change: impl Fn(&str) -> Value) -> Value {
    let one = |v: &Value| match v {
        Value::None => Value::None,
        Value::Text(t) => change(t),
        other => change(&other.to_string()),
    };
    match value {
        Value::List(list) => Value::List(list.iter().map(one).filter(Value::is_set).collect()),
        value => one(&value),
    }
}

/// Characters from one place to another, counted from 1.
fn characters(text: &str, from: f64, to: f64) -> Value {
    let from = from.max(1.0);
    if to < from {
        return Value::None;
    }
    let (skip, take) = (from as usize - 1, to as usize - from as usize + 1);
    let part: String = text.chars().skip(skip).take(take).collect();
    if part.is_empty() {
        Value::None
    } else {
        Value::Text(part)
    }
}

fn round_to(n: f64, places: f64) -> f64 {
    let places = places.clamp(-15.0, 15.0) as i32;
    let factor = 10f64.powi(places);
    // 1.005 is stored as a little less than that.
    let exact = n * factor;
    let up = (exact + exact.signum() * exact.abs() * 1e-14).round();
    up / factor
}

fn to_base(n: f64, base: f64) -> Did<Value> {
    if !(2.0..=36.0).contains(&base) {
        return Err("a base is a number from 2 to 36".into());
    }
    let (mut left, base) = (n.abs() as u64, base as u64);
    let mut digits = Vec::new();
    while left > 0 || digits.is_empty() {
        digits.push(char::from_digit((left % base) as u32, base as u32).unwrap_or('0'));
        left /= base;
    }
    if n < 0.0 {
        digits.push('-');
    }
    Ok(Value::Text(digits.into_iter().rev().collect()))
}

/// Puts a comma after each thousand.
fn grouped(n: f64) -> String {
    let text = Value::Number(n).to_string();
    let (whole, rest) = match text.split_once('.') {
        Some((whole, rest)) => (whole, format!(".{rest}")),
        None => (&*text, String::new()),
    };
    let (sign, digits) = match whole.strip_prefix('-') {
        Some(digits) => ("-", digits),
        None => ("", whole),
    };
    let mut out = sign.to_owned();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out + &rest
}

fn built_in(name: &str, args: Vec<Value>) -> Did<Value> {
    if name == "concat" {
        let text = args.iter().map(Value::to_string).collect::<String>();
        if text.len() > TEXT_LIMIT {
            return Err(TEXT_TOO_LONG.into());
        }
        return Ok(Value::Text(text));
    }
    if name == "frombase" {
        let base = args.get(1).and_then(Value::number).unwrap_or(0.0);
        let text = args[0].to_string();
        let read = (2.0..=36.0).contains(&base);
        let n = read.then(|| i64::from_str_radix(text.trim(), base as u32));
        return Ok(match n {
            Some(Ok(n)) => Value::Number(n as f64),
            _ => Value::None,
        });
    }
    let mut n = Vec::with_capacity(args.len());
    // A list of numbers may stand among them.
    for arg in args.into_iter().flat_map(Value::into_list) {
        n.push(arg.number().ok_or_else(|| missing(&arg, "a number"))?);
    }
    let result = match (name, n.as_slice()) {
        ("sum", n) => n.iter().sum(),
        ("product", n) => n.iter().product(),
        ("min", n) if !n.is_empty() => n.iter().copied().fold(f64::INFINITY, f64::min),
        ("max", n) if !n.is_empty() => n.iter().copied().fold(f64::NEG_INFINITY, f64::max),
        ("min" | "max", _) => return Ok(Value::None),
        ("clamp", [values @ .., a, b]) => {
            let clamp = |n: &f64| Value::Number(n.clamp(a.min(*b), a.max(*b)));
            return Ok(match values {
                [n] => clamp(n),
                values => Value::List(values.iter().map(clamp).collect()),
            });
        }
        ("round", [n]) => n.round(),
        ("round", [n, places]) => round_to(*n, *places),
        ("floor", [n]) => n.floor(),
        ("ceil" | "ceiling", [n]) => n.ceil(),
        ("abs", [n]) => n.abs(),
        ("sqrt", [n]) if *n >= 0.0 => n.sqrt(),
        ("sqrt", [_]) => return Err("negative numbers have no square root".into()),
        ("mod", [_, 0.0]) => return Err("can't divide by 0".into()),
        ("mod", [a, b]) => a.rem_euclid(*b),
        ("exp", [n]) => n.exp(),
        ("ln", [n]) if *n > 0.0 => n.ln(),
        ("log", [n]) if *n > 0.0 => n.log10(),
        ("log", [n, base]) if *n > 0.0 && *base > 0.0 && *base != 1.0 => n.log10() / base.log10(),
        ("ln" | "log", _) => return Err("only numbers above 0 have a logarithm".into()),
        ("sin", [n]) => n.to_radians().sin(),
        ("cos", [n]) => n.to_radians().cos(),
        ("tan", [n]) => n.to_radians().tan(),
        ("asin", [n]) if n.abs() <= 1.0 => n.asin().to_degrees(),
        ("acos", [n]) if n.abs() <= 1.0 => n.acos().to_degrees(),
        ("asin" | "acos", _) => return Err("this only works from -1 to 1".into()),
        ("atan", [n]) => n.atan().to_degrees(),
        // Skript takes x first.
        ("atan2", [x, y]) => y.atan2(*x).to_degrees(),
        ("calcexperience", [level]) => {
            let level = level.floor();
            match level {
                ..=0.0 => 0.0,
                ..=15.0 => level * level + 6.0 * level,
                ..=30.0 => 2.5 * level * level - 40.5 * level + 360.0,
                _ => 4.5 * level * level - 162.5 * level + 2220.0,
            }
        }
        ("tobase", [n, base]) => return to_base(*n, *base),
        ("formatnumber", [n]) => return Ok(Value::Text(grouped(*n))),
        ("date", n) if (3..=7).contains(&n.len()) => {
            let mut parts = [0.0; 7];
            parts[..n.len()].copy_from_slice(n);
            let date = time::date(parts).ok_or("there is no such date")?;
            return Ok(Value::Date(date));
        }
        _ => return Err(format!("{name} takes one value at a time, not a list")),
    };
    if !result.is_finite() {
        return Err("this number has become too large".into());
    }
    Ok(Value::Number(result))
}

/// Whether putting this in a list keeps its indexes.
fn keeps_indexes(expr: &Expr) -> bool {
    matches!(expr, Expr::Data(data)
        if matches!(**data, DataExpr::Keyed(_) | DataExpr::ParsedWith(..) | DataExpr::Args(None)))
}

fn in_order(value: &Value, compare: Compare, other: &Value) -> bool {
    compared(value, compare, other)
}

impl<'p, B: Body> Run<'p, B> {
    /// Fills in what the script gives variables that aren't set yet.
    pub(super) async fn set_defaults(&self) {
        let frame = Frame::new(None, 0);
        for (name, value) in &self.program.defaults {
            match self.eval(value, &frame).await {
                Ok(value) => {
                    if let [name] = &name[..] {
                        let done = self.globals.change(name, |vars| match vars.get(name) {
                            None => vars.set(name, value),
                            Some(_) => Ok(()),
                        });
                        if let Err(e) = done {
                            self.body.log(format!("{{{name}}}: {e}"));
                        }
                    } else {
                        self.defaults.borrow_mut().push((name, value));
                    }
                }
                Err(e) => self.body.log(format!("{{{}}}: {e}", name.join("%"))),
            }
        }
    }

    /// The default for `{money::%player%}` and the like.
    pub(super) fn default(&self, name: &str) -> Value {
        let fits = |pieces: &[String]| {
            let (first, rest) = pieces.split_first()?;
            let mut left = name.strip_prefix(first.as_str())?;
            for (i, piece) in rest.iter().enumerate() {
                let at = if i + 1 == rest.len() {
                    left.len().checked_sub(piece.len())?
                } else {
                    left.char_indices()
                        .skip(1)
                        .find(|(i, _)| left[*i..].starts_with(piece.as_str()))?
                        .0
                };
                if at == 0 || !left.is_char_boundary(at) || left[..at].contains("::") {
                    return None;
                }
                left = left[at..].strip_prefix(piece.as_str())?;
            }
            Some(())
        };
        let defaults = self.defaults.borrow();
        let found = defaults.iter().find(|(name, _)| fits(name).is_some());
        found.map_or(Value::None, |(_, value)| value.clone())
    }

    /// Whether an event is what this trigger waits for.
    pub(super) fn wants(&self, wanted: Event, event: &GameEvent) -> bool {
        match (wanted, event) {
            (Event::Command(i), GameEvent::Chat { message, .. }) => {
                let answer = self.program.commands[i].answer(message);
                !matches!(answer, Answer::Other)
            }
            _ => matches(wanted, event),
        }
    }

    /// Reads the arguments of a command, or explains how to use it. Returns
    /// whether its trigger should run.
    pub(super) async fn prepare_command(&self, index: usize, line: &str, frame: &Frame) -> bool {
        let command = &self.program.commands[index];
        let args = match command.answer(line) {
            Answer::Other => return false,
            Answer::Args(args) => args,
            Answer::WrongUsage => {
                if let Some(GameEvent::Chat { sender, .. }) = &frame.event {
                    let _ = self
                        .body
                        .say(&format!("/msg {sender} {}", command.usage))
                        .await;
                } else {
                    self.body.log(command.usage.clone());
                }
                return false;
            }
        };
        for (arg, value) in command.pattern.args.iter().zip(args) {
            let value = match (value, &arg.default) {
                (Some(value), _) => value,
                (None, Some(default)) => match self.eval(default, frame).await {
                    Ok(value) => value,
                    Err(e) => {
                        self.body.log(e);
                        Value::None
                    }
                },
                (None, None) => Value::None,
            };
            if let Some(name) = &arg.name {
                let _ = frame.vars.borrow_mut().set(name, value.clone());
            }
            frame.args.borrow_mut().push(value);
        }
        true
    }

    /// Runs a function that is written in the script.
    pub(super) async fn call_function(
        &self,
        function: &'p Function,
        args: &[Expr],
        frame: &Frame,
    ) -> Did<Value> {
        let name = &function.name;
        if frame.depth >= CALL_DEPTH {
            return Err(format!("{name} calls itself too many times"));
        }
        let inner = Frame::new(None, frame.depth + 1);
        for (i, param) in function.params.iter().enumerate() {
            // Defaults may not use what belongs to the caller.
            let (expr, frame) = match (args.get(i), &param.default) {
                (Some(arg), _) => (arg, frame),
                (None, Some(default)) => (default, &inner),
                (None, None) => continue,
            };
            let is_list = match expr {
                Expr::Var(var) => var.list,
                _ => false,
            };
            let mut list = self.entries(expr, frame).await?;
            if !keeps_indexes(expr) {
                list = numbered(list.into_iter().map(|(_, v)| v));
            }
            for (_, value) in &mut list {
                let given = std::mem::replace(value, Value::None);
                *value = param.kind.convert(given.clone()).ok_or_else(|| {
                    format!(
                        "{name} needs {} for {}, not {given}",
                        param.kind.name(),
                        param.name
                    )
                })?;
            }
            let many = param.many || (param.kind == Type::Any && (is_list || list.len() != 1));
            let mut vars = inner.vars.borrow_mut();
            if many {
                vars.set_list(&param.name, list)?;
            } else if list.len() > 1 {
                return Err(format!(
                    "{name} takes one value for {}, not a list",
                    param.name
                ));
            } else if let Some((_, value)) = list.pop() {
                vars.set(&param.name, value)?;
            }
        }
        Ok(match self.lines(&function.body, &inner).await {
            Flow::Return(value) => value,
            _ => Value::None,
        })
    }

    /// Entries for a list variable, numbered anew unless asked not to.
    pub(super) async fn entries_to_set(&self, expr: &Expr, frame: &Frame) -> Did<List> {
        let list = self.entries(expr, frame).await?;
        Ok(if keeps_indexes(expr) {
            list
        } else {
            numbered(list.into_iter().map(|(_, v)| v))
        })
    }

    async fn text_of(&self, expr: &Expr, frame: &Frame) -> Did<String> {
        Ok(self.eval(expr, frame).await?.to_string())
    }

    async fn date_of(&self, expr: &Expr, frame: &Frame) -> Did<i64> {
        match self.eval(expr, frame).await? {
            Value::Date(date) => Ok(date),
            other => Err(missing(&other, "a date")),
        }
    }

    async fn span_of(&self, expr: &Expr, frame: &Frame) -> Did<f64> {
        match self.eval(expr, frame).await? {
            Value::Span(seconds) => Ok(seconds),
            other => Err(missing(&other, "a length of time")),
        }
    }

    /// Works something out with each thing in a list as the `input`.
    async fn with_input<T>(
        &self,
        (index, value): (String, Value),
        frame: &Frame,
        work: Later<'_, Did<T>>,
    ) -> Did<T> {
        self.breathe().await;
        frame.inputs.borrow_mut().push((index, value));
        let result = work.await;
        frame.inputs.borrow_mut().pop();
        result
    }

    /// Picks things out of a list.
    async fn pick(&self, which: &Which, mut list: List, frame: &Frame) -> Did<List> {
        // Positions count from 1.
        let at = |n: f64| (n >= 1.0).then(|| n as usize - 1);
        Ok(match which {
            Which::All => list,
            Which::First => {
                list.truncate(1);
                list
            }
            Which::Last => list.pop().into_iter().collect(),
            Which::FirstOf(n) => {
                list.truncate(self.number(n, frame).await?.max(0.0) as usize);
                list
            }
            Which::LastOf(n) => {
                let n = self.number(n, frame).await?.max(0.0) as usize;
                list.split_off(list.len().saturating_sub(n))
            }
            Which::At(n) => {
                let i = at(self.number(n, frame).await?).filter(|i| *i < list.len());
                i.map(|i| list.swap_remove(i)).into_iter().collect()
            }
            Which::AtLast(n) => {
                let n = at(self.number(n, frame).await?);
                let i = n.and_then(|n| list.len().checked_sub(n + 1));
                i.map(|i| list.swap_remove(i)).into_iter().collect()
            }
            Which::Between(low, high) => {
                let low = self.number(low, frame).await?;
                let high = self.number(high, frame).await?;
                let (low, high) = (low.min(high).max(1.0), low.max(high).max(0.0));
                let take = (high as usize + 1).saturating_sub(low as usize);
                list.into_iter().skip(low as usize - 1).take(take).collect()
            }
            Which::Random(n, distinct) => {
                let n = self.number(n, frame).await?.max(0.0) as usize;
                if *distinct {
                    shuffle(&mut list);
                    list.truncate(n);
                    list
                } else {
                    limited(n)?;
                    let n = if list.is_empty() { 0 } else { n };
                    let pick = |_| list[rand::random_range(0..list.len())].1.clone();
                    numbered((0..n).map(pick))
                }
            }
        })
    }

    /// The values that are lists, with their indexes.
    pub(super) fn data_entries<'a>(
        &'a self,
        expr: &'a DataExpr,
        frame: &'a Frame,
    ) -> Later<'a, Did<Option<List>>> {
        use DataExpr as D;
        Box::pin(async move {
            Ok(Some(match expr {
                D::Keyed(list) | D::AnyOf(list) => self.entries(list, frame).await?,
                D::Order(order, list) => {
                    let mut list = self.entries(list, frame).await?;
                    match order {
                        Order::Sorted => list = sorted(list, false),
                        Order::ByLetter => {
                            let key = |(_, v): &(_, Value)| (0, 0.0, v.to_string().to_lowercase());
                            let keys = list.iter().map(key).collect();
                            list = sorted_by(list, keys, false);
                        }
                        Order::Reversed => list.reverse(),
                        Order::Shuffled => shuffle(&mut list),
                    }
                    list
                }
                D::Elements(which, list) => {
                    let list = self.entries(list, frame).await?;
                    self.pick(which, list, frame).await?
                }
                D::Except(list, without) => {
                    let mut list = self.entries(list, frame).await?;
                    let without = self.eval(without, frame).await?.into_list();
                    pairs(list.len(), without.len())?;
                    list.retain(|(_, v)| !without.iter().any(|w| w.same(v)));
                    list
                }
                D::Where(list, condition) => {
                    let mut kept = Vec::new();
                    for entry in self.entries(list, frame).await? {
                        let work = self.cond(condition, frame);
                        if self.with_input(entry.clone(), frame, work).await? {
                            kept.push(entry);
                        }
                    }
                    kept
                }
                D::Mapped(list, by) => {
                    let mut list = self.entries(list, frame).await?;
                    for (index, value) in &mut list {
                        let work = self.eval(by, frame);
                        let entry = (index.clone(), value.clone());
                        *value = self.with_input(entry, frame, work).await?;
                    }
                    // An `input` that turns into nothing or a list isn't one thing.
                    list.into_iter()
                        .flat_map(|(i, v)| v.into_list().into_iter().map(move |v| (i.clone(), v)))
                        .collect()
                }
                D::ParsedWith(text, pattern) => {
                    let text = self.text_of(text, frame).await?;
                    let found = pattern.read(&text).unwrap_or_default();
                    let found = found.into_iter().enumerate();
                    found
                        .filter_map(|(i, v)| Some(((i + 1).to_string(), v?)))
                        .collect()
                }
                D::Args(None | Some(Which::All)) => {
                    let mut args = numbered(frame.args.borrow().iter().cloned());
                    args.retain(|(_, v)| v.is_set());
                    args
                }
                D::Indexes(list, order) => {
                    let list = self.entries(list, frame).await?;
                    let list = match order {
                        Some(descending) => sorted(list, *descending),
                        None => list,
                    };
                    numbered(list.iter().map(|(i, _)| index_value(i)))
                }
                D::Numbers(low, high, whole) => {
                    let from = self.number(low, frame).await?;
                    let to = self.number(high, frame).await?;
                    let (mut low, mut high) = (from.min(to), from.max(to));
                    if *whole {
                        (low, high) = (low.ceil(), high.floor());
                    }
                    if high - low >= LIST_LIMIT as f64 {
                        return Err(format!("{TOO_LONG}. To repeat often, use loop 5 times"));
                    }
                    let count = (high - low).floor() + 1.0;
                    let number = |i| Value::Number(low + f64::from(i));
                    let mut list: Vec<Value> = (0..count.max(0.0) as u32).map(number).collect();
                    if from > to {
                        list.reverse();
                    }
                    numbered(list)
                }
                D::Words(text) => {
                    let texts = self.eval(text, frame).await?.into_list();
                    let texts = texts.iter().map(Value::to_string);
                    let words: Vec<Value> = texts.flat_map(|t| words(&t)).collect();
                    limited(words.len())?;
                    numbered(words)
                }
                D::Split {
                    text,
                    at,
                    same_case,
                    trim,
                } => {
                    let text = self.eval(text, frame).await?;
                    let at = self.text_of(at, frame).await?;
                    if !text.is_set() {
                        return Ok(Some(vec![]));
                    }
                    numbered(split(&text.to_string(), &at, *same_case, *trim)?)
                }
                _ => return Ok(None),
            }))
        })
    }

    pub(super) fn data_expr<'a>(
        &'a self,
        expr: &'a DataExpr,
        frame: &'a Frame,
    ) -> Later<'a, Did<Value>> {
        use DataExpr as D;
        Box::pin(async move {
            Ok(match expr {
                D::Elements(which, _) => {
                    let mut list = self.data_entries(expr, frame).await?.unwrap_or_default();
                    match which {
                        Which::First | Which::Last | Which::At(_) | Which::AtLast(_) => {
                            list.pop().map_or(Value::None, |(_, v)| v)
                        }
                        _ => values(list),
                    }
                }
                D::Otherwise(value, other) => match self.eval(value, frame).await? {
                    value if value.is_set() => value,
                    _ => self.eval(other, frame).await?,
                },
                D::Choice(condition, yes, no) => {
                    let chosen = if self.cond(condition, frame).await? {
                        yes
                    } else {
                        no
                    };
                    self.eval(chosen, frame).await?
                }
                D::ItemsOf(count, item) => {
                    let count = self.number(count, frame).await?;
                    let item = self.eval(item, frame).await?;
                    Value::Item(item_name(&item)?, whole(count))
                }
                D::Whether(condition) => Value::Bool(self.cond(condition, frame).await?),
                D::Input => {
                    let inputs = frame.inputs.borrow();
                    inputs.last().map_or(Value::None, |(_, v)| v.clone())
                }
                D::InputIndex => {
                    let inputs = frame.inputs.borrow();
                    inputs.last().map_or(Value::None, |(i, _)| index_value(i))
                }
                D::DeepSize(var) => {
                    let name = self.var_name(var, frame).await?;
                    let size = self.read_vars(var, frame, |vars| vars.deep_size(&name));
                    Value::Number(size as f64)
                }
                D::PositionOf { what, of, which } => self.position(what, of, which, frame).await?,
                D::Join(list, with) => {
                    let list = self.eval(list, frame).await?.into_list();
                    let with = match with {
                        Some(with) => self.text_of(with, frame).await?,
                        None => String::new(),
                    };
                    let mut text = String::new();
                    for (i, value) in list.iter().enumerate() {
                        if i > 0 {
                            text.push_str(&with);
                        }
                        text.push_str(&value.to_string());
                        if text.len() > TEXT_LIMIT {
                            return Err(TEXT_TOO_LONG.into());
                        }
                    }
                    Value::Text(text)
                }
                D::Case(case, text) => {
                    let text = self.eval(text, frame).await?;
                    each_text(text, |t| Value::Text(change_case(t, *case)))
                }
                D::Trimmed(text) => {
                    let text = self.eval(text, frame).await?;
                    each_text(text, |t| Value::Text(t.trim().to_owned()))
                }
                D::Repeated(text, times) => {
                    let text = self.text_of(text, frame).await?;
                    let times = self.number(times, frame).await?.max(0.0) as usize;
                    if text.len().saturating_mul(times) > TEXT_LIMIT {
                        return Err(TEXT_TOO_LONG.into());
                    }
                    Value::Text(text.repeat(times))
                }
                D::Characters(which, text) => {
                    let text = self.eval(text, frame).await?;
                    self.characters(which, text, frame).await?
                }
                D::Substring(text, low, high) => {
                    let low = self.number(low, frame).await?;
                    let high = self.number(high, frame).await?;
                    let text = self.eval(text, frame).await?;
                    each_text(text, |t| characters(t, low.min(high), low.max(high)))
                }
                D::ParsedAs(text, kind) => {
                    let text = self.eval(text, frame).await?;
                    each_text(text, |t| kind.read(t).unwrap_or(Value::None))
                }
                D::Now => Value::Date(time::now()),
                D::UnixTime(date) => {
                    let date = match date {
                        Some(date) => self.date_of(date, frame).await?,
                        None => time::now(),
                    };
                    Value::Number(date.div_euclid(1000) as f64)
                }
                D::FromUnix(seconds) => {
                    Value::Date((self.number(seconds, frame).await? * 1000.0) as i64)
                }
                D::Since(date) => {
                    let passed = time::now().saturating_sub(self.date_of(date, frame).await?);
                    Value::Span(passed.max(0) as f64 / 1000.0)
                }
                D::Until(date) => {
                    let left = (self.date_of(date, frame).await?).saturating_sub(time::now());
                    Value::Span(left.max(0) as f64 / 1000.0)
                }
                D::Moved(date, span, sign) => {
                    let date = match date {
                        Some(date) => self.date_of(date, frame).await?,
                        None => time::now(),
                    };
                    let moved = self.span_of(span, frame).await? * 1000.0 * sign;
                    Value::Date(date.saturating_add(moved as i64))
                }
                D::Formatted(date, how) => {
                    let date = self.date_of(date, frame).await?;
                    let how = match how {
                        Some(how) => self.text_of(how, frame).await?,
                        None => "yyyy-MM-dd HH:mm:ss z".into(),
                    };
                    Value::Text(time::format_date(date, &how)?)
                }
                D::In(span, unit) => {
                    // A little more, so that 3 ticks aren't 2.9999.
                    let units = self.span_of(span, frame).await? / unit;
                    Value::Number((units + 1e-9).floor())
                }
                D::Difference(a, b) => {
                    let a = self.eval(a, frame).await?;
                    let b = self.eval(b, frame).await?;
                    match math(&a, '-', &b)? {
                        Value::Span(n) => Value::Span(n.abs()),
                        Value::Number(n) => Value::Number(n.abs()),
                        other => other,
                    }
                }
                D::Rounded(number, how) => Value::Number(how(self.number(number, frame).await?)),
                D::LoopCount(depth) => {
                    let loops = frame.loops.borrow();
                    let count = loops.get(*depth).map(|l| Value::Number(l.count as f64));
                    count.unwrap_or(Value::None)
                }
                D::LoopPrevious(depth) | D::LoopNext(depth) => {
                    let step = if matches!(expr, D::LoopNext(_)) {
                        1
                    } else {
                        -1
                    };
                    let loops = frame.loops.borrow();
                    loops.get(*depth).map_or(Value::None, |l| l.other(step))
                }
                D::Args(Some(which)) if !matches!(which, Which::All) => {
                    // One that was left out still has its number.
                    let args = numbered(frame.args.borrow().iter().cloned());
                    let mut found = self.pick(which, args, frame).await?;
                    match which {
                        Which::First | Which::Last | Which::At(_) | Which::AtLast(_) => {
                            found.pop().map_or(Value::None, |(_, v)| v)
                        }
                        _ => {
                            found.retain(|(_, v)| v.is_set());
                            values(found)
                        }
                    }
                }
                D::BuiltIn(name, args) => {
                    let mut found = Vec::with_capacity(args.len());
                    for arg in args {
                        found.push(self.eval(arg, frame).await?);
                    }
                    built_in(name, found)?
                }
                _ => values(self.data_entries(expr, frame).await?.unwrap_or_default()),
            })
        })
    }

    async fn characters(&self, which: &Which, text: Value, frame: &Frame) -> Did<Value> {
        let whole = |t: &str| t.chars().count() as f64;
        Ok(match which {
            Which::First => each_text(text, |t| characters(t, 1.0, 1.0)),
            Which::FirstOf(n) => {
                let n = self.number(n, frame).await?;
                each_text(text, |t| characters(t, 1.0, n))
            }
            Which::Last | Which::LastOf(_) => {
                let n = match which {
                    Which::LastOf(n) => self.number(n, frame).await?,
                    _ => 1.0,
                };
                each_text(text, |t| characters(t, whole(t) - n + 1.0, whole(t)))
            }
            Which::At(at) => {
                let at = self.eval(at, frame).await?;
                let one = |n: &Value| {
                    let n = n.number().ok_or_else(|| missing(n, "a number"))?;
                    Ok::<_, String>(each_text(text.clone(), |t| match n {
                        1.0.. => characters(t, n, n),
                        _ => Value::None,
                    }))
                };
                match at {
                    Value::List(list) => {
                        pairs(list.len(), text.to_string().len())?;
                        let found: Vec<Value> = list.iter().map(one).collect::<Did<_>>()?;
                        Value::List(found.into_iter().flat_map(Value::into_list).collect())
                    }
                    at => one(&at)?,
                }
            }
            Which::AtLast(n) => {
                let n = self.number(n, frame).await?;
                each_text(text, |t| {
                    let at = whole(t) - n + 1.0;
                    if n >= 1.0 && at >= 1.0 {
                        characters(t, at, at)
                    } else {
                        Value::None
                    }
                })
            }
            _ => return Err("this doesn't work with characters".into()),
        })
    }

    async fn position(&self, what: &Expr, of: &Expr, which: &Which, frame: &Frame) -> Did<Value> {
        let what = self.eval(what, frame).await?;
        let is_list = matches!(of, Expr::Var(var) if var.list);
        let list = self.entries(of, frame).await?;
        let mut found: Vec<Value> = match &list[..] {
            [(_, Value::Text(text))] if !is_list => {
                let part = what.to_string();
                let found = find_text(text, &part, false, usize::MAX);
                let mut starts = found.iter().map(|r| r.start).peekable();
                let letters = text.char_indices().enumerate();
                letters
                    .filter(|(_, (at, _))| starts.next_if_eq(at).is_some())
                    .map(|(n, _)| Value::Number(n as f64 + 1.0))
                    .collect()
            }
            list => list
                .iter()
                .filter(|(_, v)| v.same(&what))
                .map(|(i, _)| index_value(i))
                .collect(),
        };
        Ok(match which {
            Which::All => Value::List(found),
            Which::Last => found.pop().unwrap_or(Value::None),
            _ if found.is_empty() => Value::None,
            _ => found.swap_remove(0),
        })
    }

    /// What a side of a comparison may be: one value, or `any of` several.
    pub(super) async fn choices(&self, expr: &Expr, frame: &Frame) -> Did<Vec<Value>> {
        if let Expr::Data(data) = expr
            && let DataExpr::AnyOf(list) = &**data
        {
            return Ok(self.eval(list, frame).await?.into_list());
        }
        Ok(vec![self.eval(expr, frame).await?])
    }

    pub(super) fn data_cond<'a>(
        &'a self,
        condition: &'a DataCond,
        frame: &'a Frame,
    ) -> Later<'a, Did<bool>> {
        Box::pin(async move {
            match condition {
                DataCond::Starts(text, with, end) => {
                    let text = self.eval(text, frame).await?;
                    let with = self.eval(with, frame).await?.into_list();
                    if !text.is_set() {
                        return Ok(false);
                    }
                    let text = text.to_string().to_lowercase();
                    Ok(with.iter().map(|w| w.to_string().to_lowercase()).any(|w| {
                        if *end {
                            text.ends_with(&w)
                        } else {
                            text.starts_with(&w)
                        }
                    }))
                }
                DataCond::Between(value, low, high) => {
                    let value = self.eval(value, frame).await?;
                    let low = self.eval(low, frame).await?;
                    let high = self.eval(high, frame).await?;
                    let within = |low: &Value, high: &Value| {
                        in_order(&value, Compare::AtLeast, low)
                            && in_order(&value, Compare::AtMost, high)
                    };
                    Ok(within(&low, &high) || within(&high, &low))
                }
                DataCond::In(value, list) => {
                    let value = self.eval(value, frame).await?.into_list();
                    let list = self.eval(list, frame).await?;
                    if value.is_empty() {
                        return Ok(false);
                    }
                    if let Value::Text(text) = &list {
                        let text = text.to_lowercase();
                        let part = |v: &Value| text.contains(&v.to_string().to_lowercase());
                        return Ok(value.iter().all(part));
                    }
                    let list = list.into_list();
                    pairs(value.len(), list.len())?;
                    Ok(value.iter().all(|v| list.iter().any(|l| l.same(v))))
                }
                DataCond::All(conditions) => {
                    for condition in conditions {
                        if !self.cond(condition, frame).await? {
                            return Ok(false);
                        }
                    }
                    Ok(true)
                }
                DataCond::Any(conditions) => {
                    for condition in conditions {
                        if self.cond(condition, frame).await? {
                            return Ok(true);
                        }
                    }
                    Ok(false)
                }
            }
        })
    }

    /// Replaces a list with one worked out from it. If another script changes
    /// it meanwhile, it is worked out again.
    async fn sort(&self, var: &VarRef, descending: bool, by: Option<&Expr>, frame: &Frame) -> Did {
        let name = self.var_name(var, frame).await?;
        loop {
            let list = self.read_vars(var, frame, |vars| vars.list(&name));
            let mut keys = Vec::with_capacity(list.len());
            for entry in &list {
                keys.push(match by {
                    Some(by) => {
                        let work = self.eval(by, frame);
                        sort_key(&self.with_input(entry.clone(), frame, work).await?)
                    }
                    None => sort_key(&entry.1),
                });
            }
            let sorted = sorted_by(list.clone(), keys, descending);
            let done = self.change_vars(var, &name, frame, |vars| {
                if vars.list(&name) != list {
                    return Ok(false);
                }
                let sorted = numbered(sorted.into_iter().map(|(_, v)| v));
                vars.set_list(&name, sorted).map(|()| true)
            })?;
            if done {
                return Ok(());
            }
            sleep(Duration::from_millis(5)).await;
        }
    }

    async fn map(&self, var: &VarRef, by: &Expr, frame: &Frame) -> Did {
        let name = self.var_name(var, frame).await?;
        for (index, value) in self.read_vars(var, frame, |vars| vars.list(&name)) {
            let entry = format!("{name}::{index}");
            let mut old = value;
            loop {
                let work = self.eval(by, frame);
                let new = self
                    .with_input((index.clone(), old.clone()), frame, work)
                    .await?;
                if matches!(new, Value::List(_)) {
                    return Err("each thing has to become one thing, not a list".into());
                }
                let now = self.change_vars(var, &entry, frame, |vars| match vars.get(&entry) {
                    Some(now) if *now != old => Ok(Some(now.clone())),
                    Some(_) => vars.set(&entry, new).map(|()| None),
                    None => Ok(None),
                })?;
                match now {
                    Some(now) => old = now,
                    None => break,
                }
            }
        }
        Ok(())
    }

    /// Takes values out of a list, each once or as often as it is there.
    pub(super) async fn take_out(
        &self,
        var: &VarRef,
        what: &Value,
        all: bool,
        frame: &Frame,
    ) -> Did {
        let name = self.var_name(var, frame).await?;
        let what = what.clone().into_list();
        self.change_vars(var, &name, frame, |vars| {
            let mut list = vars.list(&name);
            pairs(list.len(), what.len())?;
            for value in &what {
                while let Some(i) = list.iter().position(|(_, v)| v.same(value)) {
                    let (index, _) = list.remove(i);
                    vars.set(&format!("{name}::{index}"), Value::None)?;
                    if !all {
                        break;
                    }
                }
            }
            Ok(())
        })
    }

    pub(super) fn data_statement<'a>(
        &'a self,
        statement: &'a DataStatement,
        frame: &'a Frame,
    ) -> Later<'a, Did<Flow>> {
        use DataStatement as D;
        Box::pin(async move {
            match statement {
                D::OnlyIf(condition, statement) => {
                    if self.cond(condition, frame).await? {
                        return self.line(statement, frame).await;
                    }
                }
                D::DoWhile(condition, body) => {
                    for count in 1.. {
                        let flow = self.turn(body, frame, Turn::count(count)).await;
                        if let Some(flow) = after_turn(flow) {
                            return Ok(flow);
                        }
                        self.breathe().await;
                        if !self.cond(condition, frame).await? {
                            break;
                        }
                    }
                }
                D::For {
                    index,
                    value,
                    list,
                    body,
                } => {
                    let list = Rc::new(self.entries(list, frame).await?);
                    for at in 0..list.len() {
                        let turn = Turn::of(&list, at);
                        if let Some(index) = index {
                            let entry = numbered([index_value(&turn.index)]);
                            self.set(index, entry, frame).await?;
                        }
                        if let Some(value) = value {
                            self.set(value, numbered([turn.value.clone()]), frame)
                                .await?;
                        }
                        if let Some(flow) = after_turn(self.turn(body, frame, turn).await) {
                            return Ok(flow);
                        }
                        self.breathe().await;
                    }
                }
                D::RemoveAll(what, var) => {
                    let what = self.eval(what, frame).await?;
                    if !var.list {
                        self.remove(var, &what, frame).await?;
                    } else {
                        self.take_out(var, &what, true, frame).await?;
                    }
                }
                D::Delete(vars) => {
                    for var in vars {
                        self.set(var, vec![], frame).await?;
                    }
                }
                D::Replace {
                    what,
                    with,
                    var,
                    first,
                    same_case,
                } => {
                    let what = self.eval(what, frame).await?.into_list();
                    let what: Vec<String> = what.iter().map(Value::to_string).collect();
                    let with = self.text_of(with, frame).await?;
                    let name = self.var_name(var, frame).await?;
                    self.change_vars(var, &name, frame, |vars| {
                        let texts = if var.list {
                            let list = vars.list(&name).into_iter();
                            list.map(|(i, v)| (format!("{name}::{i}"), v)).collect()
                        } else {
                            let value = vars.get(&name).cloned();
                            vec![(name.clone(), value.unwrap_or(Value::None))]
                        };
                        for (name, value) in texts {
                            let Value::Text(mut text) = value else {
                                continue;
                            };
                            for what in &what {
                                if let Some(new) = replaced(&text, what, &with, *first, *same_case)?
                                {
                                    text = new;
                                }
                            }
                            vars.set(&name, Value::Text(text))?;
                        }
                        Ok::<_, String>(())
                    })?;
                }
                D::Sort {
                    var,
                    descending,
                    by,
                } => self.sort(var, *descending, by.as_ref(), frame).await?,
                D::Map(var, by) => self.map(var, by, frame).await?,
            }
            Ok(Flow::Next)
        })
    }
}

fn pairs(a: usize, b: usize) -> Did {
    if a.saturating_mul(b) > PAIRS_LIMIT {
        return Err("these lists are too long to compare".into());
    }
    Ok(())
}

fn shuffle(list: &mut List) {
    for i in (1..list.len()).rev() {
        list.swap(i, rand::random_range(0..=i));
    }
}
