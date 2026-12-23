//! Looks for things around a place while a script runs.

use super::*;
use crate::script::near::{self, *};

/// How many things a script can look at together.
pub(super) const LIMIT: usize = 50_000;
/// Servers don't send blocks much further away than this.
const FARTHEST: f64 = 128.0;
/// A connected group of blocks is followed up to this many.
const CONNECTED_LIMIT: usize = 1024;
/// Looking for the nearest that fits starts with a few.
const FEW: usize = 256;

/// Holds what a `where [...]` looks at. Taking it away when dropped keeps it
/// right even if a time limit ends this halfway.
struct Looking<'a> {
    frame: &'a Frame,
    depth: usize,
}

impl<'a> Looking<'a> {
    fn at(frame: &'a Frame, index: String, value: Value) -> Self {
        let mut inputs = frame.inputs.borrow_mut();
        let depth = inputs.len();
        inputs.push((index, value));
        Self { frame, depth }
    }
}

impl Drop for Looking<'_> {
    fn drop(&mut self) {
        self.frame.inputs.borrow_mut().truncate(self.depth);
    }
}

/// Where a search looks.
struct Area {
    from: [f64; 3],
    /// The nearest cow to a cow is another one.
    not: Value,
    radius: f64,
    shape: Shape,
    heights: (f64, f64),
}

impl Area {
    fn holds(&self, pos: [f64; 3]) -> Option<f64> {
        let y = pos[1].floor();
        self.shape
            .measure(self.from, pos)
            .filter(|d| *d <= self.radius && y >= self.heights.0 && y <= self.heights.1)
    }
}

fn input(frame: &Frame, depth: usize) -> Option<(String, Value)> {
    let inputs = frame.inputs.borrow();
    match depth {
        INNERMOST => inputs.last(),
        depth => inputs.get(depth),
    }
    .cloned()
}

/// A loop's index, which is a number where it can be.
fn index_value(index: &str) -> Value {
    index
        .parse()
        .map_or(Value::Text(index.to_owned()), Value::Number)
}

fn numbered(values: Vec<Value>) -> List {
    values
        .into_iter()
        .enumerate()
        .map(|(i, v)| ((i + 1).to_string(), v))
        .collect()
}

fn values(list: List) -> Vec<Value> {
    list.into_iter().map(|(_, v)| v).collect()
}

fn found_block(found: FoundBlock) -> Value {
    Value::Block {
        pos: found.pos,
        name: found.name.to_owned(),
    }
}

impl<'p, B: Body> Run<'p, B> {
    pub(super) fn near<'a>(
        &'a self,
        expr: &'a NearExpr,
        frame: &'a Frame,
    ) -> Later<'a, Did<Value>> {
        Box::pin(async move {
            Ok(match expr {
                NearExpr::Search(search) => {
                    let mut found = self.search(search, frame).await?;
                    match search.pick {
                        Pick::All | Pick::Nearest(Some(_)) | Pick::Furthest(Some(_)) => {
                            Value::List(found)
                        }
                        _ if found.is_empty() => Value::None,
                        _ => found.swap_remove(0),
                    }
                }
                NearExpr::Input(depth) => input(frame, *depth).map_or(Value::None, |(_, v)| v),
                NearExpr::InputIndex(depth) => {
                    input(frame, *depth).map_or(Value::None, |(i, _)| index_value(&i))
                }
                list => Value::List(values(self.near_entries(list, frame).await?)),
            })
        })
    }

    /// The same with its indexes, which a list from a variable keeps.
    pub(super) fn near_entries<'a>(
        &'a self,
        expr: &'a NearExpr,
        frame: &'a Frame,
    ) -> Later<'a, Did<List>> {
        Box::pin(async move {
            Ok(match expr {
                NearExpr::Filter(list, cond) => {
                    let list = Box::pin(self.entries(list, frame)).await?;
                    let mut kept = Vec::new();
                    for (index, value) in list {
                        if self.holds(cond, &index, &value, frame).await? {
                            kept.push((index, value));
                        }
                    }
                    kept
                }
                NearExpr::Sorted(list, order) => {
                    let list = Box::pin(self.entries(list, frame)).await?;
                    self.sorted(list, order, frame).await?
                }
                NearExpr::Each(prop, list) => {
                    let list = Box::pin(self.entries(list, frame)).await?;
                    let each = |v| self.prop(*prop, v);
                    list.into_iter().map(|(i, v)| (i, each(v))).collect()
                }
                NearExpr::Distances(list, from) => {
                    let list = Box::pin(self.entries(list, frame)).await?;
                    let from = self.eval(from, frame).await?;
                    list.into_iter()
                        .map(|(i, v)| {
                            let distance = self.distance(&v, &from);
                            (i, distance.map_or(Value::None, Value::Number))
                        })
                        .collect()
                }
                NearExpr::Connected(how, from) => {
                    let from = self.eval(from, frame).await?;
                    if !from.is_set() {
                        return Ok(vec![]);
                    }
                    numbered(self.connected(*how, block_pos(&from)?).await)
                }
                single => numbered(self.near(single, frame).await?.into_list()),
            })
        })
    }

    async fn holds(&self, cond: &Cond, index: &str, value: &Value, frame: &Frame) -> Did<bool> {
        self.breathe().await;
        let _looking = Looking::at(frame, index.to_owned(), value.clone());
        self.cond(cond, frame).await
    }

    async fn sorted(&self, list: List, order: &Order, frame: &Frame) -> Did<List> {
        let from = match &order.from {
            Some(from) => self.eval(from, frame).await?,
            None => self.body.position().map_or(Value::None, Value::Place),
        };
        let mut keyed: Vec<(Option<f64>, String, (String, Value))> = list
            .into_iter()
            .map(|(index, value)| {
                let (number, text) = self.sort_key(order.by, &value, &from);
                (number, text, (index, value))
            })
            .collect();
        keyed.sort_by(|a, b| {
            // What has no such thing goes last either way.
            let unknown = (a.0.is_none()).cmp(&b.0.is_none());
            let by = a.0.unwrap_or(0.0).total_cmp(&b.0.unwrap_or(0.0));
            let by = by.then_with(|| a.1.cmp(&b.1));
            unknown.then(if order.down { by.reverse() } else { by })
        });
        Ok(keyed.into_iter().map(|(_, _, entry)| entry).collect())
    }

    fn sort_key(&self, by: By, value: &Value, from: &Value) -> (Option<f64>, String) {
        let number = match by {
            By::Distance => self.distance(value, from),
            By::Health => self.prop(Prop::Health, value.clone()).number(),
            By::Height => self.place_now(value).map(|p| p[1]),
            By::Amount => self.prop(Prop::Amount, value.clone()).number(),
            By::Name => return (Some(0.0), value.to_string().to_lowercase()),
        };
        (number, String::new())
    }

    async fn area(&self, search: &Search, frame: &Frame) -> Did<Option<Area>> {
        let mut not = Value::None;
        let from = match &search.center {
            None | Some(Expr::Bot) => self.body.position(),
            Some(center) => {
                let center = self.target(center, frame).await?;
                let from = self.place_now(&center);
                if !matches!(search.pick, Pick::All) {
                    not = center;
                }
                from
            }
        };
        let radius = match &search.radius {
            Radius::Usual => DEFAULT_RANGE,
            Radius::Nearby => NEARBY,
            Radius::Any => f64::INFINITY,
            Radius::Blocks(radius) => self.number(radius, frame).await?,
        };
        if radius < 0.0 || radius.is_nan() {
            return Err("a radius can't be less than 0".into());
        }
        let any = (f64::NEG_INFINITY, f64::INFINITY);
        let heights = match &search.heights {
            None => any,
            Some(Heights::At(y)) => {
                let y = self.number(y, frame).await?.floor();
                (y, y)
            }
            Some(Heights::Between(a, b)) => {
                let a = self.number(a, frame).await?.floor();
                let b = self.number(b, frame).await?.floor();
                (a.min(b), a.max(b))
            }
            Some(Heights::Above(y)) => (self.number(y, frame).await?.floor() + 1.0, any.1),
            Some(Heights::Below(y)) => (any.0, self.number(y, frame).await?.floor() - 1.0),
        };
        Ok(from.map(|from| Area {
            from,
            not,
            radius,
            shape: search.shape,
            heights,
        }))
    }

    async fn search(&self, search: &Search, frame: &Frame) -> Did<Vec<Value>> {
        let count = match &search.pick {
            Pick::Nearest(Some(n)) | Pick::Furthest(Some(n)) | Pick::Nth(n) => {
                self.number(n, frame).await?.clamp(0.0, LIMIT as f64) as usize
            }
            Pick::Nearest(None) | Pick::Furthest(None) => 1,
            Pick::All | Pick::Most(..) => usize::MAX,
        };
        let Some(area) = self.area(search, frame).await? else {
            return Ok(vec![]);
        };
        if count == 0 {
            return Ok(vec![]);
        }
        let nearest = matches!(search.pick, Pick::Nearest(_) | Pick::Nth(_));
        // Going through a few is enough most of the time.
        let mut limit = if nearest {
            match search.only {
                Some(_) => FEW.max(count),
                // One may be the thing this is measured from.
                None => count.saturating_add(1),
            }
        } else {
            LIMIT
        };
        let mut kept;
        loop {
            let (found, more) = self.candidates(search, &area, limit, frame).await?;
            kept = Vec::new();
            for value in found {
                let itself = matches!(value, Value::Entity(_) | Value::Block { .. });
                if itself && area.not.is_set() && value.same(&area.not) {
                    continue;
                }
                let holds = match &search.only {
                    Some(cond) => {
                        let index = (kept.len() + 1).to_string();
                        self.holds(cond, &index, &value, frame).await?
                    }
                    None => true,
                };
                if holds {
                    kept.push(value);
                    if nearest && kept.len() >= count {
                        break;
                    }
                }
            }
            if !more || (nearest && kept.len() >= count) {
                break;
            }
            if limit >= LIMIT {
                return Err(format!(
                    "there are more than {LIMIT} of those. Use a smaller radius"
                ));
            }
            limit = LIMIT;
        }
        match &search.pick {
            Pick::All | Pick::Nearest(_) => {}
            Pick::Furthest(_) => {
                kept.reverse();
                kept.truncate(count);
            }
            Pick::Nth(_) => kept = kept.into_iter().skip(count - 1).take(1).collect(),
            Pick::Most(by, down) => {
                let order = Order {
                    by: *by,
                    from: None,
                    down: *down,
                };
                kept = values(self.sorted(numbered(kept), &order, frame).await?);
                kept.truncate(1);
            }
        }
        Ok(kept)
    }

    /// What could be meant, nearest first, and whether there is more.
    async fn candidates(
        &self,
        search: &Search,
        area: &Area,
        limit: usize,
        frame: &Frame,
    ) -> Did<(Vec<Value>, bool)> {
        let mut blocks: Vec<BlockKinds> = Vec::new();
        let mut entities: Vec<Entity> = Vec::new();
        let mut add = |found: Vec<Entity>| {
            for entity in found {
                if !entities.iter().any(|e| e.id == entity.id) {
                    entities.push(entity);
                }
            }
        };
        let all = |wanted: Wanted| self.body.find_entities(wanted, f64::INFINITY);
        for kind in &search.kinds {
            match kind {
                Kind::Blocks(kinds) => blocks.push(kinds.clone()),
                Kind::Known(Find::Block(name)) => {
                    blocks.push(BlockKinds::Named(vec![name.clone()]));
                }
                Kind::Known(Find::Named(name)) => {
                    let value = self.eval(name, frame).await?;
                    let name = match &value {
                        Value::Text(t) => names::exact(t),
                        other => other.kind().map(str::to_owned),
                    };
                    match name {
                        Some(name) if names::is_block(&name) => {
                            blocks.push(BlockKinds::Named(vec![name]));
                        }
                        Some(name) if names::is_entity(&name) => add(all(Wanted::Kind(&name))),
                        _ => return Err(missing(&value, "a kind of block or mob")),
                    }
                }
                Kind::Known(Find::Entity(None)) => add(all(Wanted::Any)),
                Kind::Known(Find::Entity(Some(name))) => add(all(Wanted::Kind(name))),
                Kind::Known(Find::Monster) => add(all(Wanted::Monster)),
                Kind::Known(Find::Villager(job)) => add(all(Wanted::Villager(job.as_deref()))),
                Kind::Known(Find::Dropped(item)) => add(all(Wanted::Dropped(item.as_deref()))),
                other => {
                    let mut found = all(Wanted::Any);
                    found.retain(|e| is_a(other, &e.kind));
                    add(found);
                }
            }
        }
        let mut found: Vec<(f64, Value)> = entities
            .into_iter()
            .filter_map(|e| Some((area.holds(e.pos)?, Value::Entity(Box::new(e)))))
            .collect();
        let mut more = false;
        if !blocks.is_empty() {
            let range = if area.radius.is_infinite() {
                DEFAULT_RANGE
            } else {
                area.radius
            };
            if range > FARTHEST {
                return Err(format!(
                    "blocks can be looked for up to {FARTHEST} blocks away, not {}",
                    Value::Number(range)
                ));
            }
            let spots = blocks == [BlockKinds::Spot];
            let kinds: Vec<&BlockKinds> = blocks.iter().collect();
            let mut list = self.body.search_blocks(&BlockSearch {
                kinds: &kinds,
                from: area.from,
                range,
                shape: area.shape,
                heights: area.heights,
                exposed: search.exposed,
                surface: search.surface,
                limit: limit + 1,
            })?;
            more = list.len() > limit;
            list.truncate(limit);
            found.extend(list.into_iter().map(|block| {
                let [x, y, z] = block.pos.map(f64::from);
                let center = [x + 0.5, y + 0.5, z + 0.5];
                let distance = area.shape.measure(area.from, center).unwrap_or(0.0);
                let value = if spots {
                    Value::Place([x + 0.5, y, z + 0.5])
                } else {
                    found_block(block)
                };
                (distance, value)
            }));
        }
        found.sort_by(|a, b| a.0.total_cmp(&b.0));
        Ok((found.into_iter().map(|(_, v)| v).collect(), more))
    }

    /// The blocks that touch each other, corners too, starting from one.
    async fn connected(&self, how: Connected, start: [i32; 3]) -> Vec<Value> {
        let Some(first) = self.body.block_at(start) else {
            return vec![];
        };
        let tree = how == Connected::Tree;
        if near::is_air(&first) || (tree && !near::is_log(&first)) {
            return vec![];
        }
        let belongs = |name: &str| match how {
            Connected::Same => name == first,
            Connected::Vein => near::same_vein(name, &first),
            Connected::Tree => near::is_log(name),
        };
        let mut seen = std::collections::HashSet::from([start]);
        let mut found = vec![(start, first.clone())];
        let mut at = 0;
        while at < found.len() && found.len() < CONNECTED_LIMIT {
            let [x, y, z] = found[at].0;
            at += 1;
            self.breathe().await;
            for i in 0..27 {
                let [Some(x), Some(y), Some(z)] = [
                    x.checked_add(i % 3 - 1),
                    y.checked_add(i / 3 % 3 - 1),
                    z.checked_add(i / 9 - 1),
                ] else {
                    continue;
                };
                let pos = [x, y, z];
                // Trees that touch are followed only so far sideways.
                let away = (x - start[0]).abs().max((z - start[2]).abs());
                if (tree && away > 8) || !seen.insert(pos) {
                    continue;
                }
                if let Some(name) = self.body.block_at(pos)
                    && belongs(&name)
                    && found.len() < CONNECTED_LIMIT
                {
                    found.push((pos, name));
                }
            }
        }
        if tree {
            // From the bottom up, which is how a bot can reach them.
            found.sort_by_key(|(pos, _)| pos[1]);
        }
        found
            .into_iter()
            .map(|(pos, name)| Value::Block { pos, name })
            .collect()
    }

    pub(super) fn near_cond<'a>(
        &'a self,
        cond: &'a NearCond,
        frame: &'a Frame,
    ) -> Later<'a, Did<bool>> {
        Box::pin(async move {
            Ok(match cond {
                NearCond::Some(list, holds) | NearCond::Every(list, holds) => {
                    let every = matches!(cond, NearCond::Every(..));
                    let list = self.entries(list, frame).await?;
                    if list.is_empty() {
                        return Ok(false);
                    }
                    for (index, value) in &list {
                        if self.holds(holds, index, value, frame).await? != every {
                            return Ok(!every);
                        }
                    }
                    every
                }
                NearCond::Sees(what) => {
                    let what = self.eval(what, frame).await?;
                    self.is_seen(&what)
                }
                NearCond::LooksAt(who, at) => {
                    let who = self.entity(who, frame).await?;
                    if matches!(at, Expr::Bot) {
                        return Ok(self.body.looks_at(who.id, None));
                    }
                    let at = self.target(at, frame).await?;
                    self.body.looks_at(who.id, Some(&at))
                }
                NearCond::IsA(what, kinds) => {
                    let what = self.eval(what, frame).await?;
                    kinds.iter().any(|kind| self.is_kind(&what, kind))
                }
                NearCond::InShape(what, shape, radius, from) => {
                    let what = self.eval(what, frame).await?;
                    let radius = self.number(radius, frame).await?;
                    let from = self.eval(from, frame).await?;
                    match (self.place_now(&what), self.place_now(&from)) {
                        (Some(what), Some(from)) => {
                            shape.measure(from, what).is_some_and(|d| d <= radius)
                        }
                        _ => false,
                    }
                }
            })
        })
    }

    fn is_seen(&self, what: &Value) -> bool {
        match what {
            Value::List(list) => !list.is_empty() && list.iter().all(|v| self.is_seen(v)),
            Value::Text(name) => match self.body.find_player(name) {
                Some(player) => self.body.sees(&Value::Entity(Box::new(player))),
                None => false,
            },
            what => self.body.sees(what),
        }
    }

    fn is_kind(&self, what: &Value, kind: &Kind) -> bool {
        match (what, kind) {
            (Value::Entity(e), kind) => is_a(kind, &e.kind),
            // A name is a player's as long as the bot sees one called that.
            (Value::Text(name), Kind::Known(Find::Entity(Some(kind)))) => {
                kind == "player" && self.body.find_player(name).is_some()
            }
            (Value::Kind(name), Kind::Blocks(BlockKinds::Named(names))) => names.contains(name),
            (Value::Kind(name), kind) => is_a(kind, name),
            (Value::Block { name, .. }, Kind::Blocks(BlockKinds::Named(names))) => {
                names.contains(name)
            }
            (Value::Block { pos, name }, Kind::Blocks(BlockKinds::Ripe(_))) => {
                let kinds = BlockKinds::Ripe(vec![name.clone()]);
                let found = self.body.search_blocks(&BlockSearch {
                    kinds: &[&kinds],
                    from: pos.map(|n| f64::from(n) + 0.5),
                    range: 0.0,
                    shape: Shape::Cube,
                    heights: (f64::NEG_INFINITY, f64::INFINITY),
                    exposed: false,
                    surface: false,
                    limit: 1,
                });
                found.is_ok_and(|found| !found.is_empty())
            }
            _ => false,
        }
    }
}

/// Whether the name of an entity belongs to a kind.
fn is_a(kind: &Kind, name: &str) -> bool {
    match kind {
        Kind::Known(Find::Monster) => names::is_monster(name),
        Kind::Known(Find::Entity(Some(kind))) => kind == name,
        Kind::Animal => near::is_animal(name),
        Kind::Mob => near::is_mob(name),
        Kind::Entities(endings) => endings.iter().any(|end| name.ends_with(end.as_str())),
        _ => false,
    }
}
