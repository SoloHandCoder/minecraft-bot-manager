//! Reads everything that looks for things around a place, and what can follow
//! a list, such as `where [...]`.

use super::*;
use crate::script::near::{self, *};

const NEAREST: &[&str] = &["nearest", "closest"];
const FURTHEST: &[&str] = &["furthest", "farthest"];
const UNITS: &[&str] = &["blocks", "block", "meters", "meter", "metres", "metre"];
const SEEN: &[&str] = &[
    "that the bot can see",
    "that bot can see",
    "the bot can see",
    "bot can see",
    "visible to the bot",
    "visible to bot",
    "in view",
    "in sight",
];
/// What a value in a `where [...]` may be called.
const INPUTS: &[&str] = &[
    "block", "entity", "mob", "monster", "animal", "villager", "item", "player",
];

/// What was said about where to look and what to keep.
#[derive(Default)]
struct Tail {
    radius: Option<Radius>,
    shape: Option<Shape>,
    center: Option<Expr>,
    heights: Option<Heights>,
    only: Option<Cond>,
}

impl Tail {
    fn keep(&mut self, cond: Cond) {
        self.only = Some(match self.only.take() {
            Some(old) => Cond::And(Box::new(old), Box::new(cond)),
            None => cond,
        });
    }
}

/// What to look for, with the words that go before it.
#[derive(Default)]
struct Kinds {
    list: Vec<Kind>,
    exposed: bool,
    surface: bool,
    visible: bool,
}

impl Kinds {
    fn described(&self) -> bool {
        self.exposed || self.surface || self.visible
    }

    /// Whether an older script could have written this.
    fn plain(&self) -> bool {
        matches!(self.list[..], [Kind::Known(_)]) && !self.described()
    }
}

fn near(expr: NearExpr) -> Expr {
    Expr::Near(Box::new(expr))
}

fn not(cond: Cond) -> Cond {
    Cond::Not(Box::new(cond))
}

/// Tries to read something, and goes back if it isn't there.
fn peek<T>(line: &mut Phrase, read: impl FnOnce(&mut Phrase) -> Option<T>) -> Option<T> {
    let start = line.at;
    let found = read(line);
    if found.is_none() {
        line.at = start;
    }
    found
}

fn follows(line: &mut Phrase, phrases: &[&str]) -> bool {
    let start = line.at;
    let found = line.one_of(phrases);
    line.at = start;
    found
}

/// Whether this gives several things, so that `amount of` counts them.
pub(super) fn is_list(expr: &Expr) -> bool {
    match expr {
        Expr::All(..) => true,
        Expr::Near(near) => match &**near {
            NearExpr::Search(search) => !picks_one(&search.pick),
            NearExpr::Input(_) | NearExpr::InputIndex(_) => false,
            _ => true,
        },
        _ => false,
    }
}

fn picks_one(pick: &Pick) -> bool {
    !matches!(
        pick,
        Pick::All | Pick::Nearest(Some(_)) | Pick::Furthest(Some(_))
    )
}

/// Whether something like `where [` comes some tokens from here.
pub(super) fn ending_follows(line: &Phrase, skip: usize) -> bool {
    let mut rest = Phrase::new(line.tokens);
    rest.at = line.at + skip;
    (rest.word("where") && matches!(rest.peek(), Some(Token::Sign("[" | "("))))
        || rest.one_of(&[
            "that match",
            "that matches",
            "whose",
            "except",
            "excluding",
            "not including",
            "other than",
            "sorted by",
        ])
}

/// Single values such as `5 dirt` have nothing to leave out.
pub(super) fn can_filter(value: &Expr) -> bool {
    !matches!(value, Expr::Const(_) | Expr::Text(_) | Expr::Bot)
}

/// The names a loop over this gives its value.
pub(super) fn labels(expr: &NearExpr) -> HashSet<String> {
    let mut words: Vec<&str> = Vec::new();
    match expr {
        NearExpr::Search(search) => {
            for kind in &search.kinds {
                match kind {
                    Kind::Known(find) => match find {
                        Find::Block(name) => words.extend(["block", name]),
                        Find::Entity(Some(name)) => words.extend(["entity", name]),
                        Find::Entity(None) => words.extend(["entity", "mob"]),
                        Find::Monster => words.extend(["entity", "mob", "monster"]),
                        Find::Villager(_) => words.extend(["entity", "villager"]),
                        Find::Dropped(_) => words.extend(["entity", "item"]),
                        Find::Named(_) => words.push("anything"),
                    },
                    Kind::Mob => words.extend(["entity", "mob"]),
                    Kind::Animal => words.extend(["entity", "mob", "animal"]),
                    Kind::Entities(names) => {
                        words.push("entity");
                        words.extend(names.iter().map(String::as_str));
                    }
                    Kind::Blocks(BlockKinds::Spot) => {
                        words.extend(["spot", "place", "location", "position"]);
                    }
                    Kind::Blocks(kinds) => {
                        words.push("block");
                        if let BlockKinds::Named(names) | BlockKinds::Ripe(names) = kinds {
                            words.extend(names.iter().map(String::as_str));
                            for family in ["ore", "log", "crop", "bed", "sign", "container"] {
                                if *names == near::block_family(family) {
                                    words.push(family);
                                }
                            }
                        }
                    }
                }
            }
        }
        NearExpr::Filter(list, _) | NearExpr::Sorted(list, _) => return super::labels(list),
        NearExpr::Each(Prop::Position, _) => words.extend(["location", "position", "place"]),
        NearExpr::Distances(..) => words.extend(["distance", "number"]),
        NearExpr::Connected(..) => words.extend(["block", "ore", "log"]),
        _ => words.push("anything"),
    }
    words.into_iter().map(|w| w.replace('_', "-")).collect()
}

impl Scope {
    /// Something to look for, if the line goes on with that.
    pub(super) fn near(&mut self, line: &mut Phrase) -> Parsed<Option<Expr>> {
        let start = line.at;
        if let Some(input) = self.input(line) {
            return Ok(Some(input));
        }
        if let Some(found) = self.nearest(line)? {
            return Ok(Some(found));
        }
        line.at = start;
        if let Some(found) = self.each(line)? {
            return Ok(Some(found));
        }
        line.at = start;
        if let Some(found) = self.connected(line)? {
            return Ok(Some(found));
        }
        line.at = start;
        let nearby = line.word("nearby");
        let all = !nearby && line.word("all");
        if all {
            line.one_of(&["of the", "the"]);
            if follows(line, &["items in chest", "items in the chest"]) {
                line.at = start;
                return Ok(None);
            }
        }
        // "player" alone is the one an event is about.
        let bare = !all && !nearby;
        if bare && follows(line, &["player", "block", "item", "entity", "mob"]) {
            return Ok(None);
        }
        let everywhere = follows(
            line,
            &["players", "entities", "mobs", "monsters", "animals"],
        );
        let named = matches!(line.peek(), Some(Token::Text(_) | Token::Var(_)));
        let kinds = if bare && named {
            None
        } else {
            self.kinds(line, true)?
        };
        let Some(mut kinds) =
            kinds.filter(|k| !bare || everywhere || k.described() || starts_area(line))
        else {
            line.at = start;
            return Ok(None);
        };
        if nearby || follows(line, &["nearby"]) {
            without_air(&mut kinds.list);
        }
        let mut tail = self.tail(line, start, false)?;
        if nearby && tail.radius.is_none() {
            tail.radius = Some(Radius::Nearby);
        }
        if all && kinds.plain() {
            return Ok(Some(old_form(kinds, tail, Pick::All)));
        }
        Ok(Some(near(search(kinds, tail, Pick::All))))
    }

    fn input(&self, line: &mut Phrase) -> Option<Expr> {
        let depth = self.inputs.checked_sub(1)?;
        peek(line, |line| {
            if line.phrase("input index") {
                return Some(near(NearExpr::InputIndex(depth)));
            }
            if line.word("input") {
                return Some(near(NearExpr::Input(depth)));
            }
            // `block input`, and `block` for short.
            let word = line.any_word()?.to_lowercase();
            if line.word("input") {
                return Some(near(NearExpr::Input(depth)));
            }
            let taken = word == "player"
                && matches!(
                    self.event,
                    Some(Event::Chat | Event::PlayerJoin | Event::PlayerQuit)
                );
            let ends = matches!(line.peek(), None | Some(Token::Sign("'s" | "]" | ")")))
                || starts_comparison(line);
            (INPUTS.contains(&word.as_str()) && !taken && ends)
                .then(|| near(NearExpr::Input(depth)))
        })
    }

    /// `nearest`, `2nd nearest`, `3 furthest`, `weakest` and so on.
    fn nearest(&mut self, line: &mut Phrase) -> Parsed<Option<Expr>> {
        let start = line.at;
        let mut nth = None;
        let mut many = None;
        if let Some(Token::Number(n)) = line.peek() {
            line.at += 1;
            let number = Expr::Const(Value::Number(*n));
            if line.one_of(&["st", "nd", "rd", "th"]) {
                nth = Some(number);
            } else {
                many = Some(number);
            }
        } else {
            const ORDER: &[&str] = &["first", "second", "third", "fourth", "fifth"];
            if let Some(i) = ORDER.iter().position(|w| line.word(w)) {
                nth = Some(Expr::Const(Value::Number(i as f64 + 1.0)));
            }
        }
        let closest = line.one_of(NEAREST);
        let furthest = !closest && line.one_of(FURTHEST);
        let most = if closest || furthest || nth.is_some() || many.is_some() {
            None
        } else {
            [
                ("weakest", By::Health, false),
                ("strongest", By::Health, true),
                ("lowest", By::Height, false),
                ("highest", By::Height, true),
            ]
            .into_iter()
            .find(|(word, ..)| line.word(word))
        };
        if (!closest && !furthest && most.is_none()) || (furthest && nth.is_some()) {
            line.at = start;
            return Ok(None);
        }
        // `nearest 5 cows`, `nearest {_n} cows`
        if most.is_none() && nth.is_none() && many.is_none() {
            many = match line.peek() {
                Some(Token::Number(n)) => {
                    line.at += 1;
                    Some(Expr::Const(Value::Number(*n)))
                }
                Some(Token::Var(name)) => {
                    let here = line.at;
                    line.at += 1;
                    let counts = self.kinds(line, false)?.is_some();
                    line.at = here;
                    if counts {
                        line.at += 1;
                        Some(Expr::Var(self.var_ref(name)?))
                    } else {
                        None
                    }
                }
                _ => None,
            };
        }
        let one = many.is_none();
        let Some(mut kinds) = self.kinds(line, !one)? else {
            line.at = start;
            return Ok(None);
        };
        // The nearest block being the air around the bot would be no use.
        without_air(&mut kinds.list);
        if most.is_some() && line.word("at") {
            line.at = start;
            return Ok(None);
        }
        let plain = closest && one && nth.is_none() && kinds.plain();
        let pick = match (nth, most) {
            (Some(nth), _) => Pick::Nth(nth),
            (_, Some((_, by, down))) => Pick::Most(by, down),
            _ if furthest => Pick::Furthest(many),
            _ => Pick::Nearest(many),
        };
        let tail = self.tail(line, start, true)?;
        if plain {
            return Ok(Some(old_form(kinds, tail, pick)));
        }
        Ok(Some(near(search(kinds, tail, pick))))
    }

    /// One kind of thing or several. `and` only joins them where several are
    /// wanted.
    fn kinds(&mut self, line: &mut Phrase, several: bool) -> Parsed<Option<Kinds>> {
        let mut kinds = Kinds::default();
        let start = line.at;
        let plain = self.kind(line)?.map(|k| (k, line.at));
        line.at = start;
        loop {
            if line.word("visible") {
                kinds.visible = true;
            } else if line.word("exposed") {
                kinds.exposed = true;
            } else if line.word("surface") {
                kinds.surface = true;
            } else {
                break;
            }
        }
        // "exposed copper" is a block of its own, but "exposed copper ore"
        // isn't.
        let described = if line.at > start {
            self.kind(line)?.map(|k| (k, line.at))
        } else {
            None
        };
        let (first, end) = match (plain, described) {
            (Some(plain), described) if described.as_ref().is_none_or(|d| d.1 <= plain.1) => {
                kinds = Kinds::default();
                plain
            }
            (_, Some(described)) => described,
            _ => {
                line.at = start;
                return Ok(None);
            }
        };
        line.at = end;
        kinds.list.push(first);
        self.more_kinds(line, several, &mut kinds.list)?;
        Ok(Some(kinds))
    }

    fn more_kinds(&mut self, line: &mut Phrase, several: bool, list: &mut Vec<Kind>) -> Parsed<()> {
        loop {
            let start = line.at;
            let mut more = Vec::new();
            let mut joined = false;
            while several && line.sign(",") {
                if follows(line, &["and", "or"]) {
                    break;
                }
                match self.more_kind(line)? {
                    Some(kind) => more.push(kind),
                    None => break,
                }
            }
            if line.word("or") || (several && line.word("and")) {
                line.word("the");
                if let Some(kind) = self.more_kind(line)? {
                    more.push(kind);
                    joined = true;
                }
            }
            if !joined {
                line.at = start;
                return Ok(());
            }
            list.append(&mut more);
        }
    }

    /// Another kind after `and` or `or`, unless that starts something else.
    fn more_kind(&mut self, line: &mut Phrase) -> Parsed<Option<Kind>> {
        if follows(line, &["player", "block", "item"])
            || matches!(line.peek(), Some(Token::Text(_) | Token::Var(_)))
        {
            return Ok(None);
        }
        let kind = self.kind(line)?;
        let other = matches!(line.peek(), Some(Token::Sign(s)) if *s == "'s");
        Ok(kind.filter(|_| !other))
    }

    fn kind(&mut self, line: &mut Phrase) -> Parsed<Option<Kind>> {
        let words = |names: &[&str]| names.iter().map(|n| (*n).to_owned()).collect::<Vec<_>>();
        if line.one_of(&["items", "item", "item drops"]) {
            return Ok(Some(Kind::Known(Find::Dropped(None))));
        }
        if line.one_of(&["solid blocks", "solid block"]) {
            return Ok(Some(Kind::Blocks(BlockKinds::Solid)));
        }
        if line.one_of(&["blocks", "block"]) {
            return Ok(Some(Kind::Blocks(BlockKinds::Any)));
        }
        if line.one_of(&[
            "free spots",
            "free spot",
            "places to stand",
            "place to stand",
            "spots to stand",
            "spot to stand",
        ]) {
            return Ok(Some(Kind::Blocks(BlockKinds::Spot)));
        }
        if line.one_of(&["animals", "animal"]) {
            return Ok(Some(Kind::Animal));
        }
        if line.one_of(&["mobs", "mob"]) {
            return Ok(Some(Kind::Mob));
        }
        if line.one_of(&["hostiles", "hostile"]) {
            line.one_of(&["mobs", "mob", "entities", "entity"]);
            return Ok(Some(Kind::Known(Find::Monster)));
        }
        for liquid in ["water", "lava"] {
            for ending in ["sources", "source"] {
                if line.phrase(&format!("{liquid} {ending}")) {
                    line.one_of(&["blocks", "block"]);
                    return Ok(Some(Kind::Blocks(BlockKinds::Source(liquid.to_owned()))));
                }
            }
        }
        if line.one_of(&["ripe", "fully grown", "grown"]) {
            if line.one_of(&["crops", "crop"]) {
                return Ok(Some(Kind::Blocks(BlockKinds::Ripe(words(near::CROPS)))));
            }
            let name = line
                .name(names::is_block)
                .ok_or_else(|| format!("there is no crop called {}", line.rest()))?;
            return Ok(Some(Kind::Blocks(BlockKinds::Ripe(
                if name.starts_with('#') {
                    near::block_family(&name)
                } else {
                    vec![name]
                },
            ))));
        }
        let start = line.at;
        // `any diamond ore` is the one in deepslate too.
        let any = line.word("any");
        if any && let Some(name) = line.name(names::is_block) {
            return Ok(Some(Kind::Blocks(BlockKinds::Named(near::block_family(
                &name,
            )))));
        }
        if !any && let Ok(find) = self.find(line) {
            return Ok(Some(match find {
                Find::Block(name) if name.starts_with('#') => {
                    Kind::Blocks(BlockKinds::Named(near::block_family(&name)))
                }
                find => Kind::Known(find),
            }));
        }
        line.at = start + usize::from(any);
        if let Some(name) = line.name(|n| !near::block_family(n).is_empty()) {
            let family = near::block_family(&name);
            return Ok(Some(Kind::Blocks(BlockKinds::Named(family))));
        }
        for (one, several, ending) in [
            ("boat", "boats", "_boat"),
            ("minecart", "minecarts", "minecart"),
            ("golem", "golems", "_golem"),
        ] {
            if line.one_of(&[several, one]) {
                return Ok(Some(Kind::Entities(vec![ending.to_owned()])));
            }
        }
        line.at = start;
        Ok(None)
    }

    /// Everything after what to look for. `start` is where that began.
    fn tail(&mut self, line: &mut Phrase, start: usize, relative: bool) -> Parsed<Tail> {
        let mut tail = Tail::default();
        loop {
            if tail.radius.is_none() && self.area(line, &mut tail)? {
                continue;
            }
            if tail.center.is_none() && line.word("around") {
                tail.center = Some(self.inner_place(line)?);
                continue;
            }
            if tail.center.is_none() && line.word("near") {
                tail.center = Some(self.inner_place(line)?);
                if tail.radius.is_none() && !starts_area(line) {
                    tail.radius = Some(Radius::Nearby);
                }
                continue;
            }
            if tail.center.is_none()
                && relative
                && (line.phrase("relative to") || (says_to(line, start) && line.word("to")))
            {
                tail.center = Some(self.inner_place(line)?);
                continue;
            }
            if tail.radius.is_none() && line.word("nearby") {
                tail.radius = Some(Radius::Nearby);
                continue;
            }
            if tail.heights.is_none()
                && let Some(heights) = self.heights(line)?
            {
                tail.heights = Some(heights);
                continue;
            }
            match self.only(line)? {
                Some(cond) => tail.keep(cond),
                None => return Ok(tail),
            }
        }
    }

    /// `in radius 5 of bot`, `within 10 blocks`, `in a cube of 3 around {home}`.
    fn area(&mut self, line: &mut Phrase, tail: &mut Tail) -> Parsed<bool> {
        let Some((shape, sized)) = area_start(line) else {
            return Ok(false);
        };
        let radius = self.held(line, Self::sum)?;
        line.one_of(UNITS);
        if !sized {
            line.word("radius");
        }
        tail.radius = Some(Radius::Blocks(radius));
        tail.shape = Some(shape);
        if tail.center.is_none() {
            let from =
                matches!(line.peek(), Some(Token::Word(w)) if w.eq_ignore_ascii_case("from"));
            // In `remove all cows within 5 blocks from {list::*}` the list
            // isn't where the cows are.
            let place = line.one_of(&["of", "around"]) || (from && !ends_effect(line, "remove"));
            if place {
                if from {
                    line.word("from");
                }
                tail.center = Some(self.inner_place(line)?);
            }
        }
        Ok(true)
    }

    fn heights(&mut self, line: &mut Phrase) -> Parsed<Option<Heights>> {
        if line.one_of(&["between y", "from y"]) {
            let low = self.held(line, Self::sum)?;
            line.expect(&["and", "to"])?;
            line.word("y");
            return Ok(Some(Heights::Between(low, self.held(line, Self::sum)?)));
        }
        for (words, heights) in [
            (["at y", "on y"], Heights::At as fn(Expr) -> Heights),
            (["at layer", "in layer"], Heights::At),
            (["above y", "over y"], Heights::Above),
            (["below y", "under y"], Heights::Below),
        ] {
            if line.one_of(&words) {
                return Ok(Some(heights(self.held(line, Self::sum)?)));
            }
        }
        Ok(None)
    }

    /// A place that leaves any `where [...]` after it to the search.
    fn inner_place(&mut self, line: &mut Phrase) -> Parsed<Expr> {
        self.held(line, Self::place)
    }

    fn held<T>(
        &mut self,
        line: &mut Phrase,
        read: impl FnOnce(&mut Self, &mut Phrase) -> Parsed<T>,
    ) -> Parsed<T> {
        let before = std::mem::replace(&mut self.held, true);
        let result = read(self, line);
        self.held = before;
        result
    }

    /// Reads something that is about the values of a list.
    fn about<T>(
        &mut self,
        line: &mut Phrase,
        read: impl FnOnce(&mut Self, &mut Phrase, Expr) -> Parsed<T>,
    ) -> Parsed<T> {
        let held = std::mem::take(&mut self.held);
        self.inputs += 1;
        let input = near(NearExpr::Input(self.inputs - 1));
        let result = read(self, line, input);
        self.inputs -= 1;
        self.held = held;
        result
    }

    /// Which of the things to keep.
    fn only(&mut self, line: &mut Phrase) -> Parsed<Option<Cond>> {
        if line.one_of(SEEN) {
            return self
                .about(line, |_, _, input| {
                    Ok(Cond::Near(Box::new(NearCond::Sees(input))))
                })
                .map(Some);
        }
        if line.phrase("looking at") {
            return self
                .about(line, |scope, line, input| {
                    let at = scope.inner_place(line)?;
                    Ok(Cond::Near(Box::new(NearCond::LooksAt(input, at))))
                })
                .map(Some);
        }
        if line.one_of(&["where", "that match", "that matches"]) {
            let close = if line.sign("[") {
                "]"
            } else if line.sign("(") {
                ")"
            } else {
                return Err("write what to keep in square brackets, such as \
                     where [input is not \"Steve\"]"
                    .into());
            };
            return self
                .about(line, |scope, line, _| {
                    let cond = scope.cond(line)?;
                    if !line.sign(close) {
                        return Err(format!("a [ is missing its ]{}", line.before()));
                    }
                    Ok(cond)
                })
                .map(Some);
        }
        if line.word("whose") {
            return self
                .about(line, |scope, line, input| {
                    let prop =
                        prop(line).ok_or_else(|| format!("didn't understand {}", line.rest()))?;
                    let left = Expr::Prop(prop, Box::new(input));
                    scope.whole_comparison(left, line)
                })
                .map(Some);
        }
        if line.one_of(&["that", "who", "which"]) {
            return self
                .about(line, |scope, line, input| {
                    scope.whole_comparison(input, line)
                })
                .map(Some);
        }
        if line.one_of(&[
            "except for",
            "except",
            "excluding",
            "not including",
            "other than",
            "but not",
        ]) {
            return self
                .about(line, |scope, line, input| {
                    let mut unwanted = vec![scope.held(line, Self::expr)?];
                    while let Some(another) = scope.another(line)? {
                        unwanted.push(another);
                    }
                    Ok(not(Cond::Near(Box::new(NearCond::Some(
                        Expr::Many(unwanted),
                        Cond::Compare(
                            input,
                            Compare::Is,
                            vec![near(NearExpr::Input(scope.inputs))],
                        ),
                    )))))
                })
                .map(Some);
        }
        Ok(None)
    }

    fn whole_comparison(&mut self, left: Expr, line: &mut Phrase) -> Parsed<Cond> {
        match self.held(line, |scope, line| scope.comparison(left, line))? {
            Cond::Truthy(_) => Err(format!("expected \"is\"{}", line.before())),
            cond => Ok(cond),
        }
    }

    /// One more name after `except "Steve"`. Only names, since an `and` may
    /// also start something new.
    fn another(&mut self, line: &mut Phrase) -> Parsed<Option<Expr>> {
        let start = line.at;
        line.sign(",");
        line.one_of(&["and", "or"]);
        if line.at == start {
            return Ok(None);
        }
        let end = line.at;
        let single = matches!(line.peek(), Some(Token::Text(_) | Token::Var(_)));
        let name = if single {
            line.at += 1;
            None
        } else {
            line.name(any_name)
        };
        let new = starts_comparison(line) || (!single && name.is_none());
        if new {
            line.at = start;
            return Ok(None);
        }
        if let Some(name) = name {
            return Ok(Some(Expr::Const(Value::Kind(name))));
        }
        line.at = end;
        self.primary(line).map(Some)
    }

    /// What follows a list that isn't a search.
    pub(super) fn ending(&mut self, value: Expr, line: &mut Phrase) -> Parsed<Expr> {
        let start = line.at;
        if line.phrase("sorted by") {
            return self.sorted(value, line, start);
        }
        match self.only(line)? {
            Some(cond) => Ok(near(NearExpr::Filter(value, cond))),
            None => Err(format!("didn't understand {}", line.rest())),
        }
    }

    fn sorted(&mut self, value: Expr, line: &mut Phrase, start: usize) -> Parsed<Expr> {
        let by = [
            (&["distance"][..], By::Distance),
            (&["health"], By::Health),
            (&["name"], By::Name),
            (&["height", "y-coordinate", "y"], By::Height),
            (&["amount", "count"], By::Amount),
        ]
        .into_iter()
        .find(|(words, _)| line.one_of(words))
        .map(|(_, by)| by)
        .ok_or("things can be sorted by distance, health, name, height or amount")?;
        // Looked for first, or `from highest` would be a place.
        let mut down = order(line);
        let from = down.is_none()
            && by == By::Distance
            && ((says_to(line, start) && line.word("to"))
                || (!ends_effect(line, "remove") && line.word("from")));
        let from = from.then(|| self.inner_place(line)).transpose()?;
        if down.is_none() {
            down = order(line);
        }
        let down = down.unwrap_or(false);
        Ok(near(NearExpr::Sorted(value, Order { by, from, down })))
    }

    /// `names of all players`, `distances to all cows`.
    fn each(&mut self, line: &mut Phrase) -> Parsed<Option<Expr>> {
        const EACH: &[(&[&str], Prop)] = &[
            (&["positions", "locations"], Prop::Position),
            (&["names"], Prop::Name),
            (&["types", "kinds"], Prop::Type),
            (&["healths"], Prop::Health),
            (&["amounts", "counts"], Prop::Amount),
            (&["professions", "jobs"], Prop::Profession),
        ];
        if line.word("distances") {
            line.expect(&["to", "of", "from"])?;
            let list = self.held(line, Self::power)?;
            let from = line.word("from") || (says_to(line, line.at) && line.word("to"));
            let from = if from {
                self.inner_place(line)?
            } else {
                Expr::Bot
            };
            return Ok(Some(near(NearExpr::Distances(list, from))));
        }
        for (words, prop) in EACH {
            if line.one_of(words) {
                if !line.word("of") {
                    return Ok(None);
                }
                let list = self.power(line)?;
                return Ok(Some(near(NearExpr::Each(*prop, list))));
            }
        }
        Ok(None)
    }

    fn connected(&mut self, line: &mut Phrase) -> Parsed<Option<Expr>> {
        line.one_of(&["all of the", "all the", "all", "the"]);
        let how = if line.word("vein") {
            line.expect(&["of", "at"])?;
            Connected::Vein
        } else if line.one_of(&["whole tree", "tree"]) {
            line.expect(&["at", "of"])?;
            Connected::Tree
        } else if line.one_of(&["blocks connected to", "connected blocks of"]) {
            Connected::Same
        } else {
            return Ok(None);
        };
        let from = self.inner_place(line)?;
        Ok(Some(near(NearExpr::Connected(how, from))))
    }

    /// Conditions that start with what is looked for.
    pub(super) fn near_cond(&mut self, line: &mut Phrase) -> Parsed<Option<Cond>> {
        let start = line.at;
        // `radius 10 of bot contains a player`
        line.word("the");
        if line.word("radius") {
            line.word("of");
            let radius = self.held(line, Self::sum)?;
            line.one_of(UNITS);
            line.expect(&["of", "around"])?;
            let center = self.inner_place(line)?;
            let none = line.one_of(&["doesn't contain", "does not contain", "has no"]);
            if !none {
                line.expect(&["contains", "contain", "has"])?;
            }
            let none = line.word("no") || none;
            line.one_of(&["any", "a", "an"]);
            let kinds = self.need_kinds(line)?;
            let mut tail = self.tail(line, start, false)?;
            tail.radius = Some(Radius::Blocks(radius));
            tail.center = Some(center);
            let found = Cond::IsSet(near(search(kinds, tail, Pick::Nearest(None))));
            return Ok(Some(if none { not(found) } else { found }));
        }
        line.at = start;
        if line.one_of(&["there is", "there are", "there isn't", "there aren't"]) {
            return self.there_is(line).map(Some);
        }
        let (every, none) = if line.word("any") {
            (false, false)
        } else if line.one_of(&["every", "each"]) || line.phrase("all of") {
            (true, false)
        } else if line.one_of(&["none", "no"]) {
            (false, true)
        } else {
            return Ok(None);
        };
        let of = line.word("of") || is_word(line, -1, "of");
        let list = if of {
            line.word("the");
            self.items(line)?
        } else {
            let Some(kinds) = self.kinds(line, false)? else {
                line.at = start;
                return Ok(None);
            };
            let mut tail = self.tail(line, start, false)?;
            tail.radius.get_or_insert(Radius::Any);
            near(search(kinds, tail, Pick::All))
        };
        // `if any player in radius 10 of bot`
        if !of && !every && !starts_comparison(line) {
            let found = Cond::IsSet(first_of(list));
            return Ok(Some(if none { not(found) } else { found }));
        }
        let cond = self.about(line, |scope, line, input| {
            scope.whole_comparison(input, line)
        })?;
        let found = Cond::Near(Box::new(if every {
            NearCond::Every(list, cond)
        } else {
            NearCond::Some(list, cond)
        }));
        Ok(Some(if none { not(found) } else { found }))
    }

    fn need_kinds(&mut self, line: &mut Phrase) -> Parsed<Kinds> {
        self.kinds(line, false)?
            .ok_or_else(|| format!("there is no block or mob called {}", line.rest()))
    }

    /// `there is a cow nearby`, `there are at least 3 zombies in radius 10`.
    fn there_is(&mut self, line: &mut Phrase) -> Parsed<Cond> {
        let start = line.at;
        let negate = matches!(line.tokens.get(line.at - 1), Some(Token::Word(w)) if w.ends_with("n't"))
            || line.word("not");
        let none = line.word("no");
        line.one_of(&["any", "a", "an"]);
        let compare = if line.one_of(&["at least", "a minimum of"]) {
            Some(Compare::AtLeast)
        } else if line.word("at") && line.word("most") {
            Some(Compare::AtMost)
        } else if line.phrase("more than") {
            Some(Compare::Greater)
        } else if line.one_of(&["less than", "fewer than"]) {
            Some(Compare::Less)
        } else {
            matches!(line.peek(), Some(Token::Number(_))).then_some(Compare::Is)
        };
        let Some(compare) = compare else {
            let kinds = self.need_kinds(line)?;
            let tail = self.tail(line, start, false)?;
            let found = Cond::IsSet(near(search(kinds, tail, Pick::Nearest(None))));
            return Ok(if none != negate { not(found) } else { found });
        };
        let number = match line.peek() {
            // Read alone, since `3 dirt` would be items.
            Some(Token::Number(n)) => {
                line.at += 1;
                Expr::Const(Value::Number(*n))
            }
            _ => Expr::Var(self.var(line)?),
        };
        let kinds = self.need_kinds(line)?;
        let tail = self.tail(line, start, false)?;
        let list = near(search(kinds, tail, Pick::All));
        let cond = Cond::Compare(Expr::Size(Box::new(list)), compare, vec![number]);
        Ok(if negate { not(cond) } else { cond })
    }

    /// What can follow `is`. Gives the value back if this isn't about places
    /// or kinds.
    pub(super) fn near_comparison(
        &mut self,
        left: Expr,
        line: &mut Phrase,
    ) -> Parsed<Result<Cond, Expr>> {
        let cond = |c: NearCond| Ok(Ok(Cond::Near(Box::new(c))));
        if line.one_of(&[
            "visible to the bot",
            "visible to bot",
            "visible",
            "in view",
            "in sight",
        ]) {
            return cond(NearCond::Sees(left));
        }
        if line.phrase("looking at") {
            let at = self.held(line, Self::place)?;
            return cond(NearCond::LooksAt(left, at));
        }
        let nearby = Expr::Const(Value::Number(NEARBY));
        if line.word("nearby") {
            return cond(NearCond::InShape(left, Shape::Sphere, nearby, Expr::Bot));
        }
        if line.word("near") {
            let place = self.place(line)?;
            return cond(NearCond::InShape(left, Shape::Sphere, nearby, place));
        }
        if let Some((shape, sized)) = area_start_shaped(line) {
            let radius = self.sum(line)?;
            line.one_of(UNITS);
            if !sized {
                line.word("radius");
            }
            let place = if line.one_of(&["of", "around", "from"]) {
                self.place(line)?
            } else {
                Expr::Bot
            };
            return cond(NearCond::InShape(left, shape, radius, place));
        }
        if let Some(kind) = group(line) {
            let mut kinds = vec![kind];
            loop {
                let start = line.at;
                match line.word("or").then(|| group(line)).flatten() {
                    Some(kind) => kinds.push(kind),
                    None => {
                        line.at = start;
                        return cond(NearCond::IsA(left, kinds));
                    }
                }
            }
        }
        Ok(Err(left))
    }
}

/// Which way to sort, if the line says so. True is from high to low.
fn order(line: &mut Phrase) -> Option<bool> {
    if line.one_of(&[
        "from highest to lowest",
        "in descending order",
        "descending",
        "highest first",
        "furthest first",
        "farthest first",
        "most first",
    ]) {
        return Some(true);
    }
    line.one_of(&[
        "from lowest to highest",
        "in ascending order",
        "ascending",
        "lowest first",
        "nearest first",
        "closest first",
        "least first",
    ])
    .then_some(false)
}

/// A kind of thing that is only a group of others: `a player`, `an animal`.
fn group(line: &mut Phrase) -> Option<Kind> {
    peek(line, |line| {
        let kind = if line.one_of(&["a player", "players"]) {
            Kind::Known(Find::Entity(Some("player".into())))
        } else if line.one_of(&["a monster", "monsters", "hostile", "a hostile mob"]) {
            Kind::Known(Find::Monster)
        } else if line.one_of(&["an animal", "animals"]) {
            Kind::Animal
        } else if line.one_of(&["a mob", "mobs"]) {
            Kind::Mob
        } else if line.one_of(&["an ore", "ores"]) {
            Kind::Blocks(BlockKinds::Named(near::block_family("ore")))
        } else if line.one_of(&["a log", "logs"]) {
            Kind::Blocks(BlockKinds::Named(near::block_family("log")))
        } else if line.one_of(&["ripe", "fully grown"]) {
            Kind::Blocks(BlockKinds::Ripe(vec![]))
        } else {
            return None;
        };
        // `a player named "Steve"` is someone in particular.
        (!follows(line, &["named", "called"])).then_some(kind)
    })
}

fn first_of(list: Expr) -> Expr {
    match list {
        Expr::Near(mut found) => {
            if let NearExpr::Search(search) = &mut *found {
                search.pick = Pick::Nearest(None);
            }
            Expr::Near(found)
        }
        other => other,
    }
}

/// The start of an area, up to its size. Also tells whether the word radius
/// was already there.
fn area_start(line: &mut Phrase) -> Option<(Shape, bool)> {
    peek(line, |line| {
        if let Some(shaped) = area_start_shaped(line) {
            return Some(shaped);
        }
        line.word("within").then_some((Shape::Sphere, false))
    })
}

fn area_start_shaped(line: &mut Phrase) -> Option<(Shape, bool)> {
    const SHAPES: &[(&[&str], Shape)] = &[
        (&["radius", "sphere", "ball"], Shape::Sphere),
        (&["cube", "square radius"], Shape::Cube),
        (
            &["horizontal radius", "flat radius", "disc", "disk", "circle"],
            Shape::Flat,
        ),
        (&["cylinder", "column"], Shape::Column),
    ];
    peek(line, |line| {
        if !line.one_of(&["in", "within", "inside"]) {
            return None;
        }
        let article = line.one_of(&["a", "an", "the"]);
        if let Some((_, shape)) = SHAPES.iter().find(|(words, _)| line.one_of(words)) {
            line.one_of(&["with radius", "with a radius", "of radius", "radius"]);
            line.word("of");
            return Some((*shape, true));
        }
        // `in a 10 block radius of bot`
        let sized = article && matches!(line.peek(), Some(Token::Number(_) | Token::Var(_)));
        sized.then_some((Shape::Sphere, false))
    })
}

/// Whether what follows says where to look.
fn starts_area(line: &mut Phrase) -> bool {
    let start = line.at;
    let found = area_start(line).is_some();
    line.at = start;
    found
        || follows(line, SEEN)
        || follows(
            line,
            &["around", "near", "nearby", "looking at", "between y"],
        )
}

/// Whether a `to` here is part of what is looked for, rather than of the line
/// around it: `add nearest cow to {cows::*}`, `distance from nearest cow to bot`.
fn says_to(line: &Phrase, start: usize) -> bool {
    let from = |back: usize| {
        start
            .checked_sub(back + 2)
            .is_some_and(|at| {
                matches!((&line.tokens[at], &line.tokens[at + 1]),
                    (Token::Word(a), Token::Word(b))
                        if a.eq_ignore_ascii_case("distance")
                            && (b.eq_ignore_ascii_case("from") || b.eq_ignore_ascii_case("between")))
            })
    };
    !from(0) && !from(1) && !ends_effect(line, "add")
}

/// Whether the variable that this effect changes is all that is left.
fn ends_effect(line: &Phrase, verb: &str) -> bool {
    matches!(line.tokens.first(), Some(Token::Word(w)) if w.eq_ignore_ascii_case(verb))
        && matches!(line.tokens.get(line.at + 1), Some(Token::Var(_)))
        && line.tokens.len() == line.at + 2
}

fn search(mut kinds: Kinds, mut tail: Tail, pick: Pick) -> NearExpr {
    if kinds.described() {
        without_air(&mut kinds.list);
    }
    if kinds.visible {
        tail.keep(Cond::Near(Box::new(NearCond::Sees(near(NearExpr::Input(
            INNERMOST,
        ))))));
    }
    NearExpr::Search(Box::new(Search {
        kinds: kinds.list,
        pick,
        shape: tail.shape.unwrap_or(Shape::Sphere),
        radius: tail.radius.unwrap_or(Radius::Usual),
        center: tail.center,
        heights: tail.heights,
        exposed: kinds.exposed,
        surface: kinds.surface,
        only: tail.only,
    }))
}

/// In `blocks in radius 5` there is air too, as in Skript, but nobody means
/// that by `visible blocks`.
fn without_air(kinds: &mut [Kind]) {
    for kind in kinds {
        if let Kind::Blocks(blocks @ BlockKinds::Any) = kind {
            *blocks = BlockKinds::NotAir;
        }
    }
}

/// Keeps to the older expressions where they say the same.
fn old_form(mut kinds: Kinds, tail: Tail, pick: Pick) -> Expr {
    let simple = matches!(tail.shape, None | Some(Shape::Sphere))
        && matches!(tail.radius, None | Some(Radius::Blocks(_)))
        && tail.center.is_none()
        && tail.heights.is_none()
        && tail.only.is_none();
    if !simple {
        return near(search(kinds, tail, pick));
    }
    let range = match tail.radius {
        Some(Radius::Blocks(range)) => Some(Box::new(range)),
        _ => None,
    };
    let Some(Kind::Known(find)) = kinds.list.pop() else {
        unreachable!("only plain kinds come here");
    };
    match pick {
        Pick::All => Expr::All(find, range),
        _ => Expr::Nearest(find, range),
    }
}
