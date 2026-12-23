//! Reads values from what people write: `"5" parsed as integer`, and the
//! arguments of commands. It doesn't matter where the line came from.

use std::collections::HashSet;

use super::{ast::Expr, names, time, value::Value};

/// Longer lines never match a pattern, as trying would take too long.
const LINE_LIMIT: usize = 500;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Type {
    Any,
    Text,
    Number,
    Integer,
    Bool,
    Time,
    Date,
    Place,
    Item,
    Block,
    Mob,
    Player,
}

/// Finds a type by its name, and whether that was plural.
pub fn named(name: &str) -> Option<(Type, bool)> {
    const NAMES: &[(&[&str], Type)] = &[
        (&["object", "value"], Type::Any),
        (&["text", "string"], Type::Text),
        (&["number"], Type::Number),
        (&["integer", "int", "whole number"], Type::Integer),
        (&["boolean", "bool"], Type::Bool),
        (&["time span", "timespan", "time"], Type::Time),
        (&["date"], Type::Date),
        (&["location", "place", "position"], Type::Place),
        (&["item", "item type", "itemtype", "itemstack"], Type::Item),
        (&["block"], Type::Block),
        (&["entity", "mob", "entity type", "entitytype"], Type::Mob),
        (&["player", "offline player", "offlineplayer"], Type::Player),
    ];
    let name = name.to_lowercase();
    let find = |name: &str| {
        let found = NAMES.iter().find(|(names, _)| names.contains(&name));
        found.map(|(_, kind)| *kind)
    };
    if name == "entities" {
        return Some((Type::Mob, true));
    }
    find(&name)
        .map(|t| (t, false))
        .or_else(|| Some((find(name.strip_suffix('s')?)?, true)))
}

impl Type {
    pub fn name(self) -> &'static str {
        match self {
            Self::Any => "a value",
            Self::Text => "a text",
            Self::Number => "a number",
            Self::Integer => "a whole number",
            Self::Bool => "true or false",
            Self::Time => "a length of time",
            Self::Date => "a date",
            Self::Place => "a place",
            Self::Item => "an item",
            Self::Block => "a block",
            Self::Mob => "a mob",
            Self::Player => "a player",
        }
    }

    /// Reads a value of this type, or nothing if the text isn't one.
    pub fn read(self, text: &str) -> Option<Value> {
        if self == Self::Text || self == Self::Any {
            return Some(Value::Text(text.to_owned()));
        }
        let text = text.trim();
        if text.is_empty() || text.len() > 100 {
            return None;
        }
        let lower = text.to_lowercase();
        let kind = |known: fn(&str) -> bool| names::exact(text).filter(|n| known(n));
        match self {
            Self::Text | Self::Any => unreachable!("handled above"),
            Self::Number => read_number(text).map(Value::Number),
            Self::Integer => read_number(text)
                .filter(|n| n.fract() == 0.0 && !text.contains('.'))
                .map(Value::Number),
            Self::Bool => match lower.as_str() {
                "true" | "yes" | "on" => Some(Value::Bool(true)),
                "false" | "no" | "off" => Some(Value::Bool(false)),
                _ => None,
            },
            Self::Time => time::read_span(&lower).map(Value::Span),
            Self::Date => time::read_date(text).map(Value::Date),
            Self::Place => {
                let axes: Vec<f64> = text
                    .split([',', ' '])
                    .filter(|p| !p.is_empty())
                    .map(read_number)
                    .collect::<Option<_>>()?;
                Some(Value::Place(axes.try_into().ok()?))
            }
            Self::Item => {
                if let Some(name) = kind(names::is_item) {
                    return Some(Value::Kind(name));
                }
                let (count, name) = lower.split_once(' ')?;
                let count = read_number(count).filter(|n| n.fract() == 0.0 && *n >= 0.0)?;
                let name = name.strip_prefix("of ").unwrap_or(name);
                let name = names::exact(name).filter(|n| names::is_item(n))?;
                Some(Value::Item(name, count as i32))
            }
            Self::Block => kind(names::is_block).map(Value::Kind),
            Self::Mob => kind(names::is_entity).map(Value::Kind),
            Self::Player => {
                let valid =
                    text.len() <= 16 && text.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
                valid.then(|| Value::Text(text.to_owned()))
            }
        }
    }

    /// Turns a value into this type if that makes sense.
    pub fn convert(self, value: Value) -> Option<Value> {
        let fits = match (self, &value) {
            (Self::Text, Value::Text(_)) => true,
            (Self::Text, _) => return Some(Value::Text(value.to_string())),
            (Self::Integer, Value::Number(n)) => return Some(Value::Number(n.trunc())),
            (Self::Any, _)
            | (Self::Number, Value::Number(_))
            | (Self::Bool, Value::Bool(_))
            | (Self::Time, Value::Span(_))
            | (Self::Date, Value::Date(_)) => true,
            (Self::Place, _) => value.place().is_some(),
            (Self::Item | Self::Block | Self::Mob, _) => value.kind().is_some(),
            (Self::Player, Value::Entity(e)) => e.kind == "player",
            _ => false,
        };
        match value {
            value if fits => Some(value),
            Value::Text(text) => self.read(&text),
            _ => None,
        }
    }
}

fn read_number(text: &str) -> Option<f64> {
    let plain = text
        .chars()
        .all(|c| c.is_ascii_digit() || "+-.".contains(c));
    text.parse().ok().filter(|n: &f64| plain && n.is_finite())
}

/// The words of a text.
pub fn words(text: &str) -> Vec<Value> {
    text.split_whitespace()
        .map(|w| Value::Text(w.to_owned()))
        .collect()
}

#[derive(Debug)]
pub struct Arg {
    /// It is also put in the local variable of this name.
    pub name: Option<String>,
    pub kind: Type,
    pub default: Option<Expr>,
}

#[derive(Debug)]
enum Step {
    Text(Vec<char>),
    Arg(usize),
    /// What follows, up to this step, may be left out.
    Maybe(usize),
}

/// What a line has to look like, such as `give <number> [<item>]`.
#[derive(Debug, Default)]
pub struct Pattern {
    steps: Vec<Step>,
    pub args: Vec<Arg>,
}

impl Pattern {
    /// Arguments stand between `open` and `close`; `arg` reads what is inside.
    pub fn new(
        source: &str,
        open: char,
        close: char,
        mut arg: impl FnMut(&str) -> Result<Arg, String>,
    ) -> Result<Self, String> {
        let mut pattern = Self::default();
        let mut optional = Vec::new();
        let mut rest = source.trim();
        while let Some(c) = rest.chars().next() {
            let mut used = c.len_utf8();
            if c == open {
                let end = rest[used..]
                    .find(close)
                    .ok_or(format!("a {open} is missing its {close}"))?;
                let made = arg(rest[used..used + end].trim())?;
                pattern.steps.push(Step::Arg(pattern.args.len()));
                pattern.args.push(made);
                used += end + close.len_utf8();
            } else if c == '[' {
                let start = pattern.steps.len();
                optional.push(start);
                pattern.steps.push(Step::Maybe(0));
                // The space before it can be left out as well.
                if let Some(before) = start.checked_sub(1)
                    && let Step::Text(text) = &mut pattern.steps[before]
                    && text.last() == Some(&' ')
                {
                    text.pop();
                    pattern.steps.push(Step::Text(vec![' ']));
                }
            } else if c == ']' {
                let start = optional.pop().ok_or("a ] is missing its [")?;
                pattern.steps[start] = Step::Maybe(pattern.steps.len());
                // What comes next doesn't belong to it.
                pattern.steps.push(Step::Text(vec![]));
            } else {
                let c = if c.is_whitespace() { ' ' } else { c };
                match pattern.steps.last_mut() {
                    Some(Step::Text(text)) if c == ' ' && text.last() == Some(&' ') => {}
                    Some(Step::Text(text)) => text.extend(c.to_lowercase()),
                    _ => pattern.steps.push(Step::Text(c.to_lowercase().collect())),
                }
            }
            rest = &rest[used..];
        }
        if !optional.is_empty() {
            return Err("a [ is missing its ]".into());
        }
        if pattern.steps.len() > 40 {
            return Err("this pattern is too long".into());
        }
        Ok(pattern)
    }

    /// The arguments in a line, or nothing if it doesn't match. One that was
    /// left out is `None`.
    pub fn read(&self, line: &str) -> Option<Vec<Option<Value>>> {
        let line: Vec<char> = line.trim().chars().collect();
        if line.len() > LINE_LIMIT {
            return None;
        }
        let mut found = vec![None; self.args.len()];
        self.step(0, &line, 0, &mut found, &mut HashSet::new())
            .then_some(found)
    }

    fn step(
        &self,
        at: usize,
        line: &[char],
        pos: usize,
        found: &mut Vec<Option<Value>>,
        failed: &mut HashSet<(usize, usize)>,
    ) -> bool {
        let Some(step) = self.steps.get(at) else {
            return pos == line.len();
        };
        if failed.contains(&(at, pos)) {
            return false;
        }
        let rest = &line[pos..];
        let matched = match step {
            Step::Text(text) => {
                let mut end = 0;
                let same = text.iter().all(|c| {
                    // Nothing was written before it.
                    if *c == ' ' && pos + end == 0 {
                        return true;
                    }
                    let same = rest
                        .get(end)
                        .is_some_and(|r| r.to_lowercase().next() == Some(*c));
                    end += 1;
                    if *c == ' ' {
                        while rest.get(end) == Some(&' ') {
                            end += 1;
                        }
                    }
                    same
                });
                same && self.step(at + 1, line, pos + end, found, failed)
            }
            Step::Maybe(after) => {
                self.step(at + 1, line, pos, found, failed)
                    || self.step(*after, line, pos, found, failed)
            }
            // The shortest that fits wins, so the last one gets what is left.
            Step::Arg(index) => (1..=rest.len()).any(|len| {
                if rest[0] == ' ' || rest[len - 1] == ' ' {
                    return false;
                }
                let text: String = rest[..len].iter().collect();
                let Some(value) = self.args[*index].kind.read(&text) else {
                    return false;
                };
                let matched = self.step(at + 1, line, pos + len, found, failed);
                if matched {
                    found[*index] = Some(value);
                }
                matched
            }),
        };
        if !matched {
            failed.insert((at, pos));
        }
        matched
    }
}

/// Something people can write to a bot, such as `!come`.
#[derive(Debug)]
pub struct Command {
    /// In small letters, with the sign in front.
    pub names: Vec<String>,
    pub pattern: Pattern,
    pub usage: String,
}

pub enum Answer {
    /// The line isn't about this command.
    Other,
    WrongUsage,
    Args(Vec<Option<Value>>),
}

impl Command {
    /// Checks a line from anywhere.
    pub fn answer(&self, line: &str) -> Answer {
        let line = line.trim();
        let (name, rest) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
        if !self.names.contains(&name.to_lowercase()) {
            return Answer::Other;
        }
        match self.pattern.read(rest) {
            Some(args) => Answer::Args(args),
            None => Answer::WrongUsage,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pattern(source: &str) -> Pattern {
        Pattern::new(source, '<', '>', |name| {
            let (kind, _) = named(name).ok_or("no such type")?;
            Ok(Arg {
                name: None,
                kind,
                default: None,
            })
        })
        .unwrap()
    }

    fn read(source: &str, line: &str) -> Option<Vec<String>> {
        let found = pattern(source).read(line)?;
        let show = |v: Option<Value>| v.map_or("-".into(), |v| v.to_string());
        Some(found.into_iter().map(show).collect())
    }

    #[test]
    fn values_are_read() {
        for (kind, text, expected) in [
            ("integer", " 5 ", "5"),
            ("number", "-2.5", "-2.5"),
            ("boolean", "Yes", "true"),
            (
                "time span",
                "1 minute and 5 seconds",
                "1 minute and 5 seconds",
            ),
            ("item", "5 oak logs", "5 oak log"),
            ("item", "diamond sword", "diamond sword"),
            ("block", "Stone", "stone"),
            ("mob", "zombies", "zombie"),
            ("location", "1, 2.5, -3", "1, 2.5, -3"),
            ("player", "Steve_1", "Steve_1"),
        ] {
            let value = named(kind).unwrap().0.read(text);
            assert_eq!(value.unwrap().to_string(), expected, "{kind} {text}");
        }
        for (kind, text) in [
            ("integer", "5.5"),
            ("integer", ""),
            ("integer", "five"),
            ("number", "nan"),
            ("number", "inf"),
            ("number", "1e5"),
            ("boolean", "maybe"),
            ("item", "excalibur"),
            ("item", "-1 dirt"),
            ("location", "1, 2"),
            ("player", "not a name"),
        ] {
            assert_eq!(named(kind).unwrap().0.read(text), None, "{kind} {text}");
        }
    }

    #[test]
    fn patterns_fill_their_arguments() {
        for (source, line, expected) in [
            ("give <number> <text>", "GIVE 5  big swords", "5|big swords"),
            (
                "<item> to <player>",
                "3 oak logs to Steve",
                "3 oak log|Steve",
            ),
            ("<text> <text>", "a b c", "a|b c"),
            ("<item> [<integer>]", "dirt", "dirt|-"),
            ("<item> [<integer>]", "dirt 5", "dirt|5"),
            ("<integer> [now] <text>", "5 dirt", "5|dirt"),
            ("<integer> [now] <text>", "5 now dirt", "5|dirt"),
            ("[<integer>] [<text>]", "", "-|-"),
            ("[<integer>] [<text>]", "hello", "-|hello"),
        ] {
            let found = read(source, line).unwrap_or_else(|| panic!("{source}: {line}"));
            assert_eq!(found.join("|"), expected, "{source}: {line}");
        }
        for (source, line) in [
            ("<integer>", "five"),
            ("<integer>", ""),
            ("", "extra"),
            ("give <number>", "take 5"),
        ] {
            assert_eq!(read(source, line), None, "{source}: {line}");
        }
    }

    #[test]
    fn hard_patterns_still_end() {
        let source = "<text> <text> <text> <text> <text> <text> <text> <integer>";
        let line = "a ".repeat(240);
        let start = std::time::Instant::now();
        assert_eq!(read(source, &line), None);
        assert!(start.elapsed().as_secs() < 5);
    }
}
