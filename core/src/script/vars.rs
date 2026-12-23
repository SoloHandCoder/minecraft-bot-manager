//! Variables, kept the way Skript keeps them: `{x}` belongs to every script and
//! bot and is saved, `{-x}` is shared but not saved, and `{_x}` is the trigger's
//! own. A list is a branch, so `{x}` and `{x::*}` can both exist.

use std::{
    cmp::Ordering,
    collections::BTreeMap,
    fs,
    io::ErrorKind,
    path::{Path, PathBuf},
    sync::Arc,
    thread,
    time::{Duration, Instant},
};

use parking_lot::Mutex;
use serde::{Deserialize, Serialize};

use super::value::{Trade, Value};
use crate::store::write_atomic;

pub type List = Vec<(String, Value)>;

pub const LIST_LIMIT: usize = 100_000;
pub const TOO_LONG: &str = "this list has become too long";
const NAME_LIMIT: usize = 1000;
/// Roughly how many bytes all shared variables, or those of one trigger, may use.
const SIZE_LIMIT: usize = 50_000_000;
/// What each part of a name costs besides its letters.
const OVERHEAD: usize = 100;
/// Changes are collected this long before they are written.
const SAVE_AFTER: Duration = Duration::from_secs(2);

/// One part of a name. Numbers inside it count as numbers, so 10 comes after 9.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Key(String);

impl Ord for Key {
    fn cmp(&self, other: &Self) -> Ordering {
        natural(self.0.as_bytes(), other.0.as_bytes())
    }
}

impl PartialOrd for Key {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// Skript's order for the names in a list.
fn natural(a: &[u8], b: &[u8]) -> Ordering {
    let digits = |s: &[u8], from: usize| {
        let end = s[from..].iter().position(|c| !c.is_ascii_digit());
        end.map_or(s.len(), |n| from + n)
    };
    let (mut i, mut j) = (0, 0);
    let (mut negative, mut after_point) = (false, false);
    while i < a.len() && j < b.len() {
        if !(a[i].is_ascii_digit() && b[j].is_ascii_digit()) {
            if a[i] != b[j] {
                return a[i].cmp(&b[j]);
            }
            if a[i] != b'.' {
                (negative, after_point) = (false, false);
            }
            i += 1;
            j += 1;
            continue;
        }
        let before = negative;
        negative = i > 0 && a[i - 1] == b'-';
        let (end_a, end_b) = (digits(a, i), digits(b, j));
        let (mut from_a, mut from_b) = (i, j);
        if !after_point {
            while from_a + 1 < end_a && a[from_a] == b'0' {
                from_a += 1;
            }
            while from_b + 1 < end_b && b[from_b] == b'0' {
                from_b += 1;
            }
        }
        let (x, y) = (&a[from_a..end_a], &b[from_b..end_b]);
        let order = if after_point {
            x.cmp(y)
        } else {
            x.len().cmp(&y.len()).then_with(|| x.cmp(y))
        };
        // 01 comes after 1.
        let order = order.then_with(|| (from_a - i).cmp(&(from_b - j)));
        if order != Ordering::Equal {
            return if negative || before {
                order.reverse()
            } else {
                order
            };
        }
        after_point = true;
        (i, j) = (end_a, end_b);
    }
    let order = (a.len() - i).cmp(&(b.len() - j));
    if negative { order.reverse() } else { order }
}

/// The number a key stands for, if it is written the way `add` writes it.
fn index(key: &str) -> Option<u64> {
    let plain = !key.starts_with(['0', '+']);
    key.parse().ok().filter(|_| plain)
}

#[derive(Clone, Debug, Default)]
struct Node {
    value: Option<Value>,
    list: Option<Box<Branch>>,
}

#[derive(Clone, Debug)]
struct Branch {
    entries: BTreeMap<Key, Node>,
    /// The first number that isn't used as a key.
    free: u64,
}

impl Default for Branch {
    fn default() -> Self {
        Self {
            entries: BTreeMap::new(),
            free: 1,
        }
    }
}

impl Branch {
    fn get(&self, key: &str) -> Option<&Node> {
        self.entries.get(&Key(key.to_owned()))
    }

    fn insert(&mut self, key: &str) -> &mut Node {
        if index(key) == Some(self.free) {
            self.free += 1;
            while self.get(&self.free.to_string()).is_some() {
                self.free += 1;
            }
        }
        self.entries.entry(Key(key.to_owned())).or_default()
    }

    fn remove(&mut self, key: &str) {
        self.entries.remove(&Key(key.to_owned()));
        if let Some(i) = index(key) {
            self.free = self.free.min(i);
        }
    }

    /// `prefix` is the name up to and including the last `::`.
    fn walk(&self, prefix: &str, visit: &mut impl FnMut(&str, &Value)) {
        for (key, node) in &self.entries {
            let mut name = format!("{prefix}{}", key.0);
            if let Some(value) = &node.value {
                visit(&name, value);
            }
            if let Some(list) = &node.list {
                name.push_str("::");
                list.walk(&name, visit);
            }
        }
    }
}

fn cost(name: &str, value: &Value) -> usize {
    let text = match value {
        Value::Text(t) => t.len(),
        Value::Stack(s) => {
            let lines = s.lore.iter().chain(&s.custom_name);
            lines.map(|l| l.len() + OVERHEAD).sum::<usize>() + s.enchantments.len() * OVERHEAD
        }
        _ => 0,
    };
    OVERHEAD * name.split("::").count() + name.len() + text
}

#[derive(Clone, Debug, Default)]
pub struct Vars {
    root: Branch,
    bytes: usize,
}

impl Vars {
    fn branch(&self, list: &str) -> Option<&Branch> {
        let mut at = &self.root;
        for key in list.split("::") {
            at = at.get(key)?.list.as_deref()?;
        }
        Some(at)
    }

    pub fn get(&self, name: &str) -> Option<&Value> {
        let (branch, key) = match name.rsplit_once("::") {
            Some((list, key)) => (self.branch(list)?, key),
            None => (&self.root, name),
        };
        branch.get(key)?.value.as_ref()
    }

    /// What is directly in a list, in order. Lists inside it don't count.
    pub fn list(&self, list: &str) -> List {
        let Some(branch) = self.branch(list) else {
            return vec![];
        };
        let entries = branch.entries.iter();
        entries
            .filter_map(|(k, n)| Some((k.0.clone(), n.value.clone()?)))
            .collect()
    }

    /// How many things are in a list and the lists inside it.
    pub fn deep_size(&self, list: &str) -> usize {
        let mut size = 0;
        if let Some(branch) = self.branch(list) {
            branch.walk("", &mut |_, _| size += 1);
        }
        size
    }

    /// Sets a variable, or deletes it if the value isn't set.
    pub fn set(&mut self, name: &str, value: Value) -> Result<(), String> {
        if name.len() > NAME_LIMIT {
            return Err("the name of this variable is too long".into());
        }
        let keys: Vec<&str> = name.split("::").collect();
        let last = *keys.last().expect("split gives at least one");
        if keys.len() > 1 && last == "*" {
            return Err("this name stands for a whole list".into());
        }
        let old = self.get(name).map_or(0, |v| cost(name, v));
        if !value.is_set() {
            clear(&mut self.root, &keys, &mut |node| node.value = None);
            self.bytes -= old;
            return Ok(());
        }
        let new = cost(name, &value);
        if new > old && self.bytes - old + new > SIZE_LIMIT {
            return Err("the variables take up too much space. Delete some first".into());
        }
        let list = name.rsplit_once("::").and_then(|(l, _)| self.branch(l));
        if list.is_some_and(|b| b.entries.len() >= LIST_LIMIT && b.get(last).is_none()) {
            return Err(TOO_LONG.into());
        }
        let mut at = &mut self.root;
        for key in &keys[..keys.len() - 1] {
            at = at.insert(key).list.get_or_insert_default();
        }
        at.insert(last).value = Some(value);
        self.bytes = self.bytes - old + new;
        Ok(())
    }

    /// Empties a list and the lists inside it.
    pub fn clear_list(&mut self, list: &str) {
        let mut bytes = 0;
        if let Some(branch) = self.branch(list) {
            branch.walk(&format!("{list}::"), &mut |name, value| {
                bytes += cost(name, value);
            });
        }
        self.bytes -= bytes;
        let keys: Vec<&str> = list.split("::").collect();
        clear(&mut self.root, &keys, &mut |node| node.list = None);
    }

    /// Replaces a list.
    pub fn set_list(&mut self, list: &str, entries: List) -> Result<(), String> {
        self.clear_list(list);
        for (key, value) in entries {
            self.set(&format!("{list}::{key}"), value)?;
        }
        Ok(())
    }

    /// Adds to a list under the first number that is free.
    pub fn push(&mut self, list: &str, value: Value) -> Result<(), String> {
        let free = self.branch(list).map_or(1, |b| b.free);
        self.set(&format!("{list}::{free}"), value)
    }
}

/// Changes a node that may be there, then drops what is empty.
fn clear(branch: &mut Branch, keys: &[&str], change: &mut impl FnMut(&mut Node)) {
    let Some(node) = branch.entries.get_mut(&Key(keys[0].to_owned())) else {
        return;
    };
    if keys.len() == 1 {
        change(node);
    } else if let Some(list) = &mut node.list {
        clear(list, &keys[1..], change);
        if list.entries.is_empty() {
            node.list = None;
        }
    }
    if node.value.is_none() && node.list.is_none() {
        branch.remove(keys[0]);
    }
}

/// How a value looks in the file.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Saved {
    Bool(bool),
    Number(f64),
    Text(String),
    /// In seconds.
    Time(f64),
    /// In milliseconds since 1970.
    Date(i64),
    Kind(String),
    Item(String, i32),
    Place([f64; 3]),
    Block([i32; 3], String),
    Trade((String, i32), (String, i32), Option<(String, i32)>, i32),
}

/// Players become their name. Mobs and dropped items aren't saved: they are
/// different ones the next time.
fn to_saved(value: &Value) -> Option<Saved> {
    // Every kind is named here, so that a new one can't be forgotten.
    Some(match value {
        Value::Bool(b) => Saved::Bool(*b),
        Value::Number(n) if n.is_finite() => Saved::Number(*n),
        Value::Text(t) => Saved::Text(t.clone()),
        Value::Span(n) if n.is_finite() => Saved::Time(*n),
        Value::Date(n) => Saved::Date(*n),
        Value::Kind(k) => Saved::Kind(k.clone()),
        Value::Item(name, n) => Saved::Item(name.clone(), *n),
        // What else is known about it is only true for the item the bot has now.
        Value::Stack(s) => Saved::Item(s.name.clone(), s.count),
        Value::Place(p) if p.iter().all(|n| n.is_finite()) => Saved::Place(*p),
        Value::Block { pos, name } => Saved::Block(*pos, name.clone()),
        Value::Entity(e) if e.kind == "player" => Saved::Text(e.name.clone()?),
        // A bot can be found again by its name.
        Value::Bot(bot) => Saved::Text(bot.name.clone()),
        Value::Trade(t) => {
            Saved::Trade(t.result.clone(), t.price.clone(), t.price_b.clone(), t.left)
        }
        Value::Number(_)
        | Value::Span(_)
        | Value::Place(_)
        | Value::Entity(_)
        | Value::List(_)
        | Value::None => return None,
    })
}

fn from_saved(saved: Saved) -> Value {
    match saved {
        Saved::Bool(b) => Value::Bool(b),
        Saved::Number(n) => Value::Number(n),
        Saved::Text(t) => Value::Text(t),
        Saved::Time(n) => Value::Span(n),
        Saved::Date(n) => Value::Date(n),
        Saved::Kind(k) => Value::Kind(k),
        Saved::Item(name, n) => Value::Item(name, n),
        Saved::Place(p) => Value::Place(p),
        Saved::Block(pos, name) => Value::Block { pos, name },
        Saved::Trade(result, price, price_b, left) => Value::Trade(Box::new(Trade {
            result,
            price,
            price_b,
            left,
        })),
    }
}

#[derive(Serialize)]
struct FileOut {
    version: u32,
    variables: BTreeMap<String, Saved>,
}

#[derive(Deserialize)]
struct FileIn {
    variables: BTreeMap<String, serde_json::Value>,
}

/// The variables all scripts share.
#[derive(Debug, Default)]
pub struct Variables {
    /// `None` keeps them in memory only.
    file: Option<PathBuf>,
    state: Mutex<State>,
    /// Held while writing, so that an older state never replaces a newer one.
    saving: Mutex<()>,
    problem: Mutex<Option<String>>,
}

#[derive(Debug, Default)]
struct State {
    vars: Vars,
    changed: bool,
    save_planned: bool,
    /// How long the last save took.
    took: Duration,
}

impl Variables {
    /// Reads the saved variables. A file that can't be understood is put aside,
    /// never lost.
    pub fn open(file: PathBuf) -> Arc<Self> {
        let mut problem = None;
        let mut vars = Vars::default();
        let mut keep = true;
        let not_saved = "so variables won't be saved until the app is started again";
        match fs::read(&file) {
            Ok(bytes) => {
                if !load(&bytes, &mut vars) {
                    problem = Some(match put_aside(&file, &bytes) {
                        Ok(to) => format!(
                            "Some saved variables couldn't be read. The old file was kept as {}",
                            to.display()
                        ),
                        Err(e) => {
                            keep = false;
                            let file = file.display();
                            format!("{file} is damaged and couldn't be copied ({e}), {not_saved}")
                        }
                    });
                }
            }
            Err(e) if e.kind() == ErrorKind::NotFound => {}
            Err(e) => {
                keep = false;
                problem = Some(format!(
                    "Couldn't read {} ({e}), {not_saved}",
                    file.display()
                ));
            }
        }
        Arc::new(Self {
            file: keep.then_some(file),
            state: Mutex::new(State {
                vars,
                ..Default::default()
            }),
            saving: Default::default(),
            problem: Mutex::new(problem),
        })
    }

    pub fn read<R>(&self, read: impl FnOnce(&Vars) -> R) -> R {
        read(&self.state.lock().vars)
    }

    /// Changes variables in one go: no other script can come in between.
    pub fn change<R>(self: &Arc<Self>, name: &str, change: impl FnOnce(&mut Vars) -> R) -> R {
        let mut state = self.state.lock();
        let result = change(&mut state.vars);
        if self.file.is_none() || !is_saved(name) {
            return result;
        }
        state.changed = true;
        if !state.save_planned {
            state.save_planned = true;
            // Saving often is pointless if each time takes long.
            let delay = SAVE_AFTER.max(state.took * 20);
            drop(state);
            let variables = self.clone();
            let thread = thread::Builder::new().name("save-variables".into());
            let spawned = thread.spawn(move || {
                thread::sleep(delay);
                variables.save();
            });
            if spawned.is_err() {
                self.state.lock().save_planned = false;
            }
        }
        result
    }

    /// Writes what has changed, if anything has.
    pub fn save(&self) {
        let Some(file) = &self.file else { return };
        let _saving = self.saving.lock();
        let start = Instant::now();
        let mut variables = Vec::new();
        {
            let mut state = self.state.lock();
            state.save_planned = false;
            if !state.changed {
                return;
            }
            state.changed = false;
            state.vars.root.walk("", &mut |name, value| {
                if is_saved(name)
                    && let Some(saved) = to_saved(value)
                {
                    variables.push((name.to_owned(), saved));
                }
            });
        }
        let out = FileOut {
            version: 1,
            variables: variables.into_iter().collect(),
        };
        let bytes = serde_json::to_vec_pretty(&out).expect("our types always serialise");
        let result = write_atomic(file, &bytes, false);
        let mut state = self.state.lock();
        state.took = start.elapsed();
        if let Err(e) = result {
            // Tried again at the next change, or when the app closes.
            state.changed = true;
            *self.problem.lock() = Some(format!("The variables couldn't be saved. {e}"));
        }
    }

    /// Something the user should know about, once.
    pub fn take_problem(&self) -> Option<String> {
        self.problem.lock().take()
    }
}

fn is_saved(name: &str) -> bool {
    !name.starts_with('-')
}

/// Returns false if something had to be left out.
fn load(bytes: &[u8], vars: &mut Vars) -> bool {
    let Ok(file) = serde_json::from_slice::<FileIn>(bytes) else {
        return false;
    };
    let mut complete = true;
    for (name, saved) in file.variables {
        let read = serde_json::from_value(saved)
            .ok()
            .and_then(|saved| vars.set(&name, from_saved(saved)).ok());
        complete &= read.is_some();
    }
    complete
}

/// Keeps a copy that no later one replaces.
fn put_aside(file: &Path, bytes: &[u8]) -> std::io::Result<PathBuf> {
    let now = chrono::Local::now().format("%Y-%m-%d %H-%M-%S");
    let mut to = file.with_file_name(format!("variables damaged {now}.json"));
    let mut n = 1;
    while to.exists() {
        n += 1;
        to = file.with_file_name(format!("variables damaged {now} ({n}).json"));
    }
    fs::write(&to, bytes)?;
    Ok(to)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::script::value::Entity;

    fn n(n: f64) -> Value {
        Value::Number(n)
    }

    fn keys(vars: &Vars, list: &str) -> Vec<String> {
        vars.list(list).into_iter().map(|(k, _)| k).collect()
    }

    #[test]
    fn keys_are_in_skripts_order() {
        let sorted = [
            "-10", "-2", "-1.5", "-1", "0", "1", "1.5", "1.9", "01", "2", "9", "10", "10a", "a",
            "a1", "a2", "a10", "b",
        ];
        for (i, a) in sorted.iter().enumerate() {
            for (j, b) in sorted.iter().enumerate() {
                assert_eq!(natural(a.as_bytes(), b.as_bytes()), i.cmp(&j), "{a} {b}");
            }
        }
    }

    #[test]
    fn lists_and_variables_are_separate() {
        let mut vars = Vars::default();
        vars.set("a", n(1.0)).unwrap();
        vars.set("a::x", n(2.0)).unwrap();
        vars.set("a::x::deep", n(3.0)).unwrap();
        vars.set("a::only::deep", n(4.0)).unwrap();
        assert_eq!(keys(&vars, "a"), ["x"]);
        assert_eq!(vars.deep_size("a"), 3);
        vars.set("a", Value::None).unwrap();
        assert_eq!(keys(&vars, "a"), ["x"]);
        vars.set("a", n(1.0)).unwrap();
        vars.clear_list("a");
        assert_eq!(vars.get("a"), Some(&n(1.0)));
        assert_eq!(vars.get("a::x::deep"), None);
        vars.set("a", Value::None).unwrap();
        assert!(vars.root.entries.is_empty());
        assert_eq!(vars.bytes, 0);
    }

    #[test]
    fn adding_uses_the_first_free_number() {
        let mut vars = Vars::default();
        for i in 0..12 {
            vars.push("l", n(f64::from(i))).unwrap();
        }
        vars.set("l::3", Value::None).unwrap();
        vars.set("l::7", Value::None).unwrap();
        vars.set("l::x", n(0.0)).unwrap();
        for _ in 0..3 {
            vars.push("l", n(99.0)).unwrap();
        }
        let numbers: Vec<String> = (1..=13).map(|i| i.to_string()).collect();
        assert_eq!(keys(&vars, "l")[..13], numbers);
        assert_eq!(vars.get("l::3"), Some(&n(99.0)));
    }

    #[test]
    fn there_is_a_limit() {
        let mut vars = Vars::default();
        let big = Value::Text("x".repeat(100_000));
        let error = (0..).find_map(|i| vars.set(&format!("l::{i}"), big.clone()).err());
        assert!(error.unwrap().contains("too much space"));
        assert!(vars.bytes <= SIZE_LIMIT);
        vars.clear_list("l");
        assert_eq!(vars.bytes, 0);
        for _ in 0..LIST_LIMIT {
            vars.push("l", n(1.0)).unwrap();
        }
        assert_eq!(vars.push("l", n(1.0)).unwrap_err(), TOO_LONG);
        assert!(vars.set(&"x".repeat(2000), n(1.0)).is_err());
        assert!(vars.set("l::*", n(1.0)).is_err());
    }

    #[test]
    fn everything_that_can_last_is_saved() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("variables.json");
        let values = [
            ("bool", Value::Bool(true)),
            ("number", n(0.1 + 0.2)),
            ("text", Value::Text("a \"b\"\n%c%".into())),
            ("time", Value::Span(1.5)),
            ("date", Value::Date(1_700_000_000_123)),
            ("kind", Value::Kind("stone".into())),
            ("item", Value::Item("dirt".into(), 3)),
            ("place::a::b", Value::Place([1.0, -2.5, 3.0])),
            (
                "block",
                Value::Block {
                    pos: [1, 2, 3],
                    name: "stone".into(),
                },
            ),
        ];
        let entity = |kind: &str, name: Option<&str>| {
            Value::Entity(Box::new(Entity {
                id: 1,
                kind: kind.into(),
                name: name.map(str::to_owned),
                profession: None,
                item: None,
                pos: [0.0; 3],
            }))
        };
        let variables = Variables::open(file.clone());
        let set = |name: &str, value: Value| {
            let done = variables.change(name, |v| v.set(name, value));
            done.unwrap();
        };
        for (name, value) in values.clone() {
            set(name, value);
        }
        set("player", entity("player", Some("Steve")));
        set("mob", entity("cow", None));
        set("-memory", n(1.0));
        // Nothing is written right away.
        assert!(!file.exists());
        variables.save();
        let again = Variables::open(file);
        again.read(|vars| {
            for (name, value) in values {
                assert_eq!(vars.get(name), Some(&value), "{name}");
            }
            assert_eq!(vars.get("player"), Some(&Value::Text("Steve".into())));
            assert_eq!(vars.get("mob"), None);
            assert_eq!(vars.get("-memory"), None);
        });
        assert_eq!(again.take_problem(), None);
    }

    #[test]
    fn changes_are_written_by_themselves() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("variables.json");
        let variables = Variables::open(file.clone());
        variables.change("x", |v| v.set("x", n(1.0))).unwrap();
        for _ in 0..100 {
            if file.exists() {
                return;
            }
            thread::sleep(Duration::from_millis(100));
        }
        panic!("nothing was saved");
    }

    #[test]
    fn a_damaged_file_is_kept_and_reported() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("variables.json");
        for (content, x) in [
            ("{oops", None),
            (
                r#"{"variables":{"x":{"number":1},"y":{"new_thing":2}}}"#,
                Some(n(1.0)),
            ),
        ] {
            fs::write(&file, content).unwrap();
            let variables = Variables::open(file.clone());
            assert_eq!(variables.read(|v| v.get("x").cloned()), x);
            assert!(variables.take_problem().unwrap().contains("kept as"));
            assert_eq!(variables.take_problem(), None);
            variables.change("z", |v| v.set("z", n(1.0))).unwrap();
            variables.save();
            let kept = fs::read_dir(dir.path()).unwrap().any(|f| {
                let path = f.unwrap().path();
                path != file && fs::read_to_string(path).unwrap() == content
            });
            assert!(kept, "{content}");
        }
    }

    #[test]
    fn a_failed_save_is_reported_and_tried_again() {
        let dir = tempfile::tempdir().unwrap();
        let folder = dir.path().join("gone");
        let file = folder.join("variables.json");
        let variables = Variables::open(file.clone());
        variables.change("x", |v| v.set("x", n(1.0))).unwrap();
        variables.save();
        assert!(variables.take_problem().unwrap().contains("saved"));
        fs::create_dir(&folder).unwrap();
        variables.save();
        assert!(file.exists());
    }

    #[test]
    fn no_change_is_lost_between_threads() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("variables.json");
        let variables = Variables::open(file.clone());
        let threads: Vec<_> = (0..4)
            .map(|_| {
                let variables = variables.clone();
                thread::spawn(move || {
                    for i in 0..1000 {
                        variables.change("x", |v| {
                            let old = v.get("x").and_then(Value::number).unwrap_or(0.0);
                            v.set("x", n(old + 1.0)).unwrap();
                            v.push("l", n(1.0)).unwrap();
                        });
                        if i % 100 == 0 {
                            variables.save();
                        }
                    }
                })
            })
            .collect();
        for thread in threads {
            thread.join().unwrap();
        }
        variables.save();
        Variables::open(file).read(|v| {
            assert_eq!(v.get("x"), Some(&n(4000.0)));
            assert_eq!(v.list("l").len(), 4000);
        });
    }
}
