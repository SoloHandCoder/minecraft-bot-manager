use std::fmt;

use super::{groups, item::Stack};

#[derive(Clone, Debug, PartialEq)]
pub struct Entity {
    pub id: i32,
    pub kind: String,
    /// A player's name.
    pub name: Option<String>,
    /// A villager's job.
    pub profession: Option<String>,
    /// What a dropped item is.
    pub item: Option<(String, i32)>,
    pub pos: [f64; 3],
}

#[derive(Clone, Debug, PartialEq)]
pub struct Trade {
    pub result: (String, i32),
    pub price: (String, i32),
    pub price_b: Option<(String, i32)>,
    pub left: i32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct BotName {
    pub id: String,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    None,
    Bool(bool),
    Number(f64),
    Text(String),
    /// In seconds.
    Span(f64),
    /// The name of a kind of block, item or mob.
    Kind(String),
    Item(String, i32),
    Place([f64; 3]),
    Block {
        pos: [i32; 3],
        name: String,
    },
    Entity(Box<Entity>),
    Trade(Box<Trade>),
    List(Vec<Value>),
    /// One of our bots.
    Bot(Box<BotName>),
    /// An item the bot can see, with all there is to know about it.
    Stack(Box<Stack>),
    /// In milliseconds since 1970.
    Date(i64),
}

fn plain(name: &str) -> String {
    if let Some(group) = name.strip_prefix('#') {
        return format!("any {}", plain(group));
    }
    name.replace('_', " ")
}

fn number(n: f64) -> String {
    // Two decimals is what Skript shows too.
    let rounded = (n * 100.0).round() / 100.0;
    // Avoids "-0".
    format!("{}", rounded + 0.0)
}

impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::None => f.write_str("<none>"),
            Self::Bool(b) => write!(f, "{b}"),
            Self::Number(n) => f.write_str(&number(*n)),
            Self::Text(t) => f.write_str(t),
            Self::Span(s) => f.write_str(&super::time::show_span(*s)),
            Self::Kind(name) => f.write_str(&plain(name)),
            Self::Item(name, count) => write!(f, "{count} {}", plain(name)),
            Self::Stack(s) => write!(f, "{} {}", s.count, plain(&s.name)),
            Self::Place([x, y, z]) => {
                write!(f, "{}, {}, {}", number(*x), number(*y), number(*z))
            }
            Self::Block { name, .. } => f.write_str(&plain(name)),
            Self::Entity(e) => match (&e.name, &e.item, &e.profession) {
                (Some(name), ..) => f.write_str(name),
                (_, Some((item, count)), _) => write!(f, "{count} {}", plain(item)),
                (_, _, Some(job)) if job != "none" => write!(f, "{} villager", plain(job)),
                _ => f.write_str(&plain(&e.kind)),
            },
            Self::Trade(t) => {
                write!(f, "{} {} for ", t.result.1, plain(&t.result.0))?;
                write!(f, "{} {}", t.price.1, plain(&t.price.0))?;
                if let Some((name, count)) = &t.price_b {
                    write!(f, " and {count} {}", plain(name))?;
                }
                Ok(())
            }
            Self::Bot(bot) => f.write_str(&bot.name),
            Self::List(items) => {
                for (i, item) in items.iter().enumerate() {
                    if i > 0 {
                        f.write_str(if i + 1 == items.len() { " and " } else { ", " })?;
                    }
                    write!(f, "{item}")?;
                }
                if items.is_empty() {
                    f.write_str("<none>")?;
                }
                Ok(())
            }
            Self::Date(date) => f.write_str(&super::time::show_date(*date)),
        }
    }
}

impl Value {
    pub fn number(&self) -> Option<f64> {
        match self {
            Self::Number(n) | Self::Span(n) => Some(*n),
            Self::Text(t) => t.trim().parse().ok().filter(|n: &f64| n.is_finite()),
            Self::Item(_, n) => Some(f64::from(*n)),
            Self::Stack(s) => Some(f64::from(s.count)),
            _ => None,
        }
    }

    pub fn is_set(&self) -> bool {
        match self {
            Self::None => false,
            Self::List(l) => !l.is_empty(),
            _ => true,
        }
    }

    /// The name of the kind of thing this is.
    pub fn kind(&self) -> Option<&str> {
        match self {
            Self::Kind(name) | Self::Item(name, _) | Self::Block { name, .. } => Some(name),
            Self::Stack(s) => Some(&s.name),
            Self::Entity(e) => Some(e.item.as_ref().map_or(&e.kind, |(item, _)| item)),
            _ => None,
        }
    }

    pub fn place(&self) -> Option<[f64; 3]> {
        match self {
            Self::Place(p) => Some(*p),
            Self::Block { pos, .. } => Some(pos.map(|n| f64::from(n) + 0.5)),
            Self::Entity(e) => Some(e.pos),
            _ => None,
        }
    }

    pub fn into_list(self) -> Vec<Value> {
        match self {
            Self::None => vec![],
            Self::List(l) => l,
            other => vec![other],
        }
    }

    /// Equality as a script writer means it: "Steve" is the player Steve, and
    /// a block is `stone` if that is what it is made of.
    pub fn same(&self, other: &Value) -> bool {
        match (self, other) {
            (Self::Text(a), Self::Text(b)) => a.to_lowercase() == b.to_lowercase(),
            (Self::Entity(a), Self::Entity(b)) => a.id == b.id,
            (Self::Block { pos: a, .. }, Self::Block { pos: b, .. }) => a == b,
            (Self::Entity(e), Self::Kind(k)) | (Self::Kind(k), Self::Entity(e)) => {
                e.kind == *k
                    || e.item
                        .as_ref()
                        .is_some_and(|(item, _)| groups::fits(item, k))
            }
            (Self::Kind(k), v) | (v, Self::Kind(k)) if v.kind().is_some() => v
                .kind()
                .is_some_and(|kind| groups::fits(kind, k) || groups::fits(k, kind)),
            (Self::Text(t), v) | (v, Self::Text(t)) => {
                v.is_set() && v.to_string().to_lowercase() == t.to_lowercase()
            }
            (a, b) => match (a.number(), b.number()) {
                (Some(x), Some(y)) => (x - y).abs() < 1e-9 && a.kind() == b.kind(),
                _ => a == b,
            },
        }
    }
}
