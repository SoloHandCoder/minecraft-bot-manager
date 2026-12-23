//! Parses lists, texts, numbers, time, commands and the finer points of
//! control flow.

use std::collections::hash_map::Entry;

use super::*;
use crate::script::{
    args::{self, Arg, Command, Pattern, Type},
    data_ast::*,
    time,
};

fn data(expr: DataExpr) -> Expr {
    Expr::Data(Box::new(expr))
}

/// A part of a text. In `word 2 of {_text} parsed as integer` it's the word
/// that is parsed, not the whole text.
fn part(text: Expr, part: impl FnOnce(Expr) -> DataExpr) -> Expr {
    match text {
        Expr::Data(inner) => match *inner {
            DataExpr::ParsedAs(text, kind) => data(DataExpr::ParsedAs(data(part(text)), kind)),
            DataExpr::ParsedWith(text, pattern) => {
                data(DataExpr::ParsedWith(data(part(text)), pattern))
            }
            other => data(part(data(other))),
        },
        text => data(part(text)),
    }
}

fn number(n: f64) -> Expr {
    Expr::Const(Value::Number(n))
}

pub(super) fn items_of(count: Expr, item: Expr) -> Expr {
    data(DataExpr::ItemsOf(count, item))
}

/// Whether an item or a unit of time may follow, as in `arg-1 dirt`.
pub(super) fn is_count(expr: &Expr) -> bool {
    match expr {
        Expr::Const(Value::Number(_)) | Expr::Var(_) | Expr::Call(..) => true,
        Expr::Data(data) => matches!(**data, DataExpr::Args(Some(_)) | DataExpr::BuiltIn(..)),
        _ => false,
    }
}

/// Whether this alone is already several things. Otherwise `sorted 3, 1 and 2`
/// has to look further.
pub(super) fn is_many(expr: &Expr) -> bool {
    match expr {
        Expr::Var(var) => var.list,
        Expr::All(..)
        | Expr::Many(_)
        | Expr::ChestItems
        | Expr::Trades(_)
        | Expr::Prop(Prop::Inventory, _) => true,
        Expr::Data(data) => matches!(
            **data,
            DataExpr::Keyed(_)
                | DataExpr::Order(..)
                | DataExpr::Elements(
                    Which::All
                        | Which::FirstOf(_)
                        | Which::LastOf(_)
                        | Which::Between(..)
                        | Which::Random(..),
                    _
                )
                | DataExpr::Indexes(..)
                | DataExpr::Mapped(..)
                | DataExpr::Numbers(..)
                | DataExpr::Split { .. }
                | DataExpr::Words(_)
                | DataExpr::ParsedWith(..)
                | DataExpr::Args(None)
        ),
        _ => near_syntax::is_list(expr),
    }
}

const UPPER: &[&str] = &["uppercase", "upper case", "upper-case"];
const LOWER: &[&str] = &["lowercase", "lower case", "lower-case"];
const PROPER: &[&str] = &[
    "proper case",
    "propercase",
    "title case",
    "titlecase",
    "lenient proper case",
    "lenient title case",
];
const STRICT: &[&str] = &["strict proper case", "strict title case"];
const CASES: &[(&[&str], Case)] = &[
    (UPPER, Case::Upper),
    (LOWER, Case::Lower),
    (STRICT, Case::StrictProper),
    (PROPER, Case::Proper),
];

fn case(line: &mut Phrase) -> Option<Case> {
    CASES
        .iter()
        .find(|(words, _)| line.one_of(words))
        .map(|(_, case)| *case)
}

/// The arguments a function takes.
#[derive(Clone)]
pub(super) struct Takes {
    /// The scripts it is in, if those are others. It can only be used when
    /// there is just one.
    scripts: Vec<String>,
    least: usize,
    most: usize,
    /// Its only argument is a list, so several values can be written.
    one_list: bool,
}

struct RawParam<'t> {
    name: String,
    kind: Type,
    many: bool,
    default: Option<&'t [Token]>,
}

struct Signature<'t> {
    name: String,
    params: Vec<RawParam<'t>>,
    gives: Option<(Type, bool)>,
}

/// `function name(a: text, b: number = 5) :: text`. The types are allowed but not
/// needed.
fn signature(tokens: &[Token]) -> Parsed<Signature<'_>> {
    let mut line = Phrase::new(tokens);
    line.word("local");
    line.word("function");
    let how = "write functions like function name(first, second):";
    let name = line.any_word().ok_or(how)?.to_lowercase();
    if !line.sign("(") {
        return Err(how.into());
    }
    let mut params: Vec<RawParam> = Vec::new();
    while !line.sign(")") {
        let name = line.any_word().ok_or(how)?.to_lowercase();
        if params.iter().any(|p| p.name == name) {
            return Err(format!("two values are called {name}"));
        }
        let (mut kind, mut many) = (Type::Any, false);
        if line.sign(":") {
            let mut words = vec![line.any_word().ok_or(how)?];
            words.extend(std::iter::from_fn(|| line.any_word()));
            // An unknown type is only a note for people.
            if let Some(found) = args::named(&words.join(" ")) {
                (kind, many) = found;
            }
        }
        let mut default = None;
        if line.sign("=") {
            let start = line.at;
            let mut depth = 0;
            while let Some(token) = line.peek() {
                match token {
                    Token::Sign("(") => depth += 1,
                    Token::Sign(")") if depth > 0 => depth -= 1,
                    Token::Sign(")" | ",") if depth == 0 => break,
                    _ => {}
                }
                line.at += 1;
            }
            default = Some(&line.tokens[start..line.at]);
        }
        params.push(RawParam {
            name,
            kind,
            many,
            default,
        });
        if !line.sign(",") && line.peek() != Some(&Token::Sign(")")) {
            return Err(how.into());
        }
    }
    // Skript puts the return type here.
    let typed = line.sign(":") | line.one_of(&["returns", "->"]);
    while line.sign(":") {}
    let words: Vec<&str> = std::iter::from_fn(|| line.any_word()).collect();
    line.end()?;
    let gives = args::named(&words.join(" ")).filter(|_| typed);
    Ok(Signature {
        name,
        params,
        gives,
    })
}

pub(super) fn function_name(block: &Block) -> Option<String> {
    Some(signature(&block.tokens).ok()?.name)
}

/// Whether other scripts can't use it.
pub(super) fn is_local(block: &Block) -> bool {
    block.starts_with("local")
}

pub(super) fn is_function(block: &Block) -> bool {
    block.starts_with("function")
        || (block.starts_with("local")
            && matches!(block.tokens.get(1), Some(Token::Word(w)) if w.eq_ignore_ascii_case("function")))
}

/// Lines whose text isn't an instruction, so it is kept as it is.
pub(super) fn raw_tokens(text: &str, depth: usize) -> Option<Vec<Token>> {
    let text = text.split(" #").next().unwrap_or_default().trim();
    let word = |w: &str| Token::Word(w.to_owned());
    if depth == 0 {
        let (first, rest) = text.split_once(char::is_whitespace)?;
        if !first.eq_ignore_ascii_case("command") {
            return None;
        }
        let header = rest.strip_suffix(':').unwrap_or(rest).trim();
        let mut tokens = vec![word("command"), Token::Text(header.to_owned())];
        if rest.ends_with(':') {
            tokens.push(Token::Sign(":"));
        }
        return Some(tokens);
    }
    let (key, value) = text.split_once(':')?;
    let key = key.trim().to_lowercase();
    let known = ["usage", "description", "aliases"].contains(&key.as_str());
    (depth == 1 && known).then(|| vec![word(&key), Token::Text(value.trim().to_owned())])
}

/// A command as it is written in chat. Players can't send a line that starts
/// with / to a bot, so ! takes its place.
fn command_name(name: &str) -> Parsed<String> {
    let name = name.trim().to_lowercase();
    let bare = name.strip_prefix('/').unwrap_or(&name);
    if bare.is_empty() || bare.contains(char::is_whitespace) {
        return Err("write commands like command /name <text>:".into());
    }
    Ok(if bare.starts_with(char::is_alphanumeric) {
        format!("!{bare}")
    } else {
        bare.to_owned()
    })
}

/// The least and most values a function that is built in takes.
fn built_in(name: &str) -> Option<(usize, usize)> {
    Some(match name {
        "round" | "log" => (1, 2),
        "floor" | "ceil" | "ceiling" | "abs" | "sqrt" | "exp" | "ln" | "sin" | "cos" | "tan"
        | "asin" | "acos" | "atan" | "calcexperience" | "formatnumber" => (1, 1),
        "mod" | "atan2" | "tobase" | "frombase" => (2, 2),
        "min" | "max" | "sum" | "product" | "concat" => (1, usize::MAX),
        "clamp" => (3, 3),
        "date" => (3, 7),
        _ => return None,
    })
}

impl Scope {
    /// Remembers which functions there are, as they can be used above where
    /// they are written.
    pub(super) fn announce(&mut self, block: &Block) -> Parsed<()> {
        let (name, takes) = Self::takes(block, None)?;
        if self.functions.insert(name.clone(), takes).is_some() {
            return Err(block.error(format!("there are two functions called {name}")));
        }
        Ok(())
    }

    /// The same for a function of another script. The script's own come first.
    pub(super) fn announce_other(&mut self, block: &Block, script: &str) {
        let Ok((name, takes)) = Self::takes(block, Some(script)) else {
            return;
        };
        match self.functions.entry(name) {
            Entry::Vacant(free) => {
                free.insert(takes);
            }
            Entry::Occupied(mut known) => {
                let scripts = &mut known.get_mut().scripts;
                if !scripts.is_empty() {
                    scripts.push(script.to_owned());
                }
            }
        }
    }

    fn takes(block: &Block, script: Option<&str>) -> Parsed<(String, Takes)> {
        let Signature { name, params, .. } =
            signature(&block.tokens).map_err(|e| block.error(e))?;
        let takes = Takes {
            scripts: script.map(str::to_owned).into_iter().collect(),
            least: params
                .iter()
                .rposition(|p| p.default.is_none())
                .map_or(0, |i| i + 1),
            most: params.len(),
            one_list: params.len() == 1 && params[0].many,
        };
        Ok((name, takes))
    }

    pub(super) fn function(&mut self, block: &Block) -> Parsed<Function> {
        let Signature {
            name,
            params: raw,
            gives,
        } = signature(&block.tokens).map_err(|e| block.error(e))?;
        block.need_body()?;
        self.event = None;
        let mut params = Vec::new();
        for param in raw {
            let default = param.default.map(|tokens| {
                let mut line = Phrase::new(tokens);
                let value = self.list(&mut line)?;
                line.end()?;
                Ok(value)
            });
            params.push(Param {
                name: param.name,
                kind: param.kind,
                many: param.many,
                default: default.transpose().map_err(|e: String| block.error(e))?,
            });
        }
        self.in_function = true;
        let body = self.body(&block.children);
        self.in_function = false;
        Ok(Function {
            name,
            script: None,
            params,
            gives,
            body: body?,
        })
    }

    /// `variables:` with a `{name} = value` on each line.
    pub(super) fn defaults(&mut self, block: &Block) -> Parsed<Vec<(DefaultName, Expr)>> {
        block.need_body()?;
        self.event = None;
        let mut defaults = Vec::new();
        for child in &block.children {
            let mut line = Phrase::new(&child.tokens);
            let mut read = || {
                let Some(Token::Var(name)) = line.peek() else {
                    return Err("write defaults like {name} = 5".into());
                };
                line.at += 1;
                let name = name.trim().to_lowercase();
                if name.starts_with('_') || name.ends_with("::*") {
                    return Err("only a single variable without _ can have a default".into());
                }
                // Finds mistakes, except in what is between percent signs.
                let pieces: Vec<String> = split_percent(&name)
                    .into_iter()
                    .step_by(2)
                    .map(str::to_owned)
                    .collect();
                self.var_ref(&pieces.join("x"))?;
                if !line.sign("=") {
                    return Err("write defaults like {name} = 5".into());
                }
                let value = self.expr(&mut line)?;
                line.end()?;
                Ok((pieces, value))
            };
            defaults.push(read().map_err(|e: String| child.error(e))?);
        }
        Ok(defaults)
    }

    /// `command /name <text>:` with a `trigger:` in it.
    pub(super) fn command(&mut self, block: &Block) -> Parsed<(Command, Vec<Line>)> {
        block.need_body()?;
        self.event = Some(Event::Chat);
        let Some(Token::Text(header)) = block.tokens.get(1) else {
            return Err(block.error("write commands like command /name <text>:"));
        };
        let quoted = header.strip_prefix('"').and_then(|h| h.strip_suffix('"'));
        let header = quoted.unwrap_or(header).trim();
        let (name, rest) = header
            .split_once(char::is_whitespace)
            .unwrap_or((header, ""));
        let mut names = vec![command_name(name).map_err(|e| block.error(e))?];
        let pattern = Pattern::new(rest, '<', '>', |arg| self.command_arg(arg))
            .map_err(|e| block.error(e))?;
        let mut usage = format!("Usage: {} {}", names[0], rest.trim());
        self.command = Some(pattern.args.iter().map(|a| a.kind).collect());
        let mut body = None;
        for child in &block.children {
            let value = match child.tokens.get(1) {
                Some(Token::Text(text)) => text.as_str(),
                _ => "",
            };
            if child.starts_with("trigger") && child.tokens.len() == 1 {
                child.need_body()?;
                body = Some(self.body(&child.children)?);
            } else if child.starts_with("usage") {
                usage = value.trim_matches('"').to_owned();
            } else if child.starts_with("aliases") {
                for alias in value.split(',') {
                    names.push(command_name(alias).map_err(|e| child.error(e))?);
                }
            } else if !child.starts_with("description") {
                return Err(child.error(
                    "a command can have trigger, usage, aliases and description. \
                     What it does goes below trigger:",
                ));
            }
        }
        self.command = None;
        let body = body.ok_or_else(|| block.error("this command needs a trigger: in it"))?;
        let command = Command {
            names,
            pattern,
            usage: usage.trim().to_owned(),
        };
        Ok((command, body))
    }

    /// `name: type = default`, of which only the type is needed.
    fn command_arg(&mut self, source: &str) -> Parsed<Arg> {
        let (source, default) = match source.split_once('=') {
            Some((source, default)) => (source.trim(), Some(default)),
            None => (source, None),
        };
        let (name, kind) = match source.split_once(':') {
            Some((name, kind)) => (Some(name.trim().to_lowercase()), kind.trim()),
            None => (None, source),
        };
        let (kind, _) = args::named(kind).ok_or(format!("there is no type called {kind}"))?;
        let default = default.map(|text| {
            let tokens = tokens(text)?;
            let mut line = Phrase::new(&tokens);
            let value = self.expr(&mut line)?;
            line.end()?;
            Ok::<_, String>(value)
        });
        Ok(Arg {
            name,
            kind,
            default: default.transpose()?,
        })
    }

    pub(super) fn section(&mut self, is_loop: bool, children: &[Block]) -> Parsed<Vec<Line>> {
        self.sections.push(is_loop);
        let body = self.body(children);
        self.sections.pop();
        body
    }

    pub(super) fn in_loop(
        &mut self,
        labels: HashSet<String>,
        children: &[Block],
    ) -> Parsed<Vec<Line>> {
        self.loops.push(labels);
        let body = self.section(true, children);
        self.loops.pop();
        body
    }

    /// What follows an `if`: its condition and the lines for it, which are
    /// missing if a `then:` has to follow.
    fn branch(&mut self, block: &Block, line: &mut Phrase) -> Parsed<(Cond, Vec<Line>)> {
        if let Some(any) = several(block) {
            block.need_body()?;
            let mut conditions = Vec::new();
            for child in &block.children {
                let mut line = Phrase::new(&child.tokens);
                let condition = self.cond(&mut line).map_err(|e| child.error(e))?;
                line.end().map_err(|e| child.error(e))?;
                conditions.push(condition);
            }
            let all = if any {
                DataCond::Any(conditions)
            } else {
                DataCond::All(conditions)
            };
            return Ok((Cond::Data(Box::new(all)), vec![]));
        }
        let condition = self.cond(line).map_err(|e| block.error(e))?;
        Ok((condition, self.inner(block, line)?))
    }

    /// The lines below a condition, or the effect behind it on the same line.
    fn inner(&mut self, block: &Block, line: &mut Phrase) -> Parsed<Vec<Line>> {
        if !block.opens && line.sign(":") && !line.done() {
            self.sections.push(false);
            let kind = self.statement(line);
            self.sections.pop();
            return Ok(vec![Line {
                number: block.number,
                kind: kind.map_err(|e| block.error(e))?,
            }]);
        }
        line.end().map_err(|e| block.error(e))?;
        block.need_body()?;
        self.section(false, &block.children)
    }

    /// `then`, `else` and `else if` belong to the line before them.
    pub(super) fn else_branch(&mut self, block: &Block, lines: &mut [Line]) -> Parsed<()> {
        let last = lines.last_mut().map(|line| &mut line.kind);
        let mut line = Phrase::new(&block.tokens);
        if line.word("then") {
            line.word("run");
            let Some(Statement::If(branches, _)) = last else {
                return Err(block.error("this then doesn't follow an if any or if all"));
            };
            let Some((_, body)) = branches.last_mut().filter(|(_, b)| b.is_empty()) else {
                return Err(block.error("this then doesn't follow an if any or if all"));
            };
            *body = self.inner(block, &mut line)?;
            return Ok(());
        }
        line.word("else");
        let Some(Statement::If(branches, otherwise)) = last else {
            return Err(block.error("this else doesn't follow an if"));
        };
        if !otherwise.is_empty() {
            return Err(block.error("nothing can follow the else of an if"));
        }
        if line.word("if") {
            branches.push(self.branch(block, &mut line)?);
        } else {
            *otherwise = self.inner(block, &mut line)?;
        }
        Ok(())
    }

    /// Sections that need more than their own line.
    pub(super) fn data_block(
        &mut self,
        block: &Block,
        line: &mut Phrase,
    ) -> Parsed<Option<Statement>> {
        let error = |e: String| block.error(e);
        if line.word("if") {
            let branch = self.branch(block, line)?;
            return Ok(Some(Statement::If(vec![branch], vec![])));
        }
        if line.phrase("do while") {
            let condition = self.cond(line).map_err(error)?;
            line.end().map_err(error)?;
            block.need_body()?;
            let body = self.in_loop(HashSet::new(), &block.children)?;
            let statement = DataStatement::DoWhile(condition, body);
            return Ok(Some(Statement::Data(Box::new(statement))));
        }
        let start = line.at;
        let is_for = line.word("for");
        if is_for || line.word("loop") {
            line.word("each");
            let index = line.one_of(&["index", "key"]);
            line.word("value");
            if let Some(Token::Var(_)) = line.peek() {
                let first = self.var(line).map_err(error)?;
                line.sign(",");
                line.word("and");
                line.word("value");
                let second = match line.peek() {
                    Some(Token::Var(_)) => Some(self.var(line).map_err(error)?),
                    _ => None,
                };
                if line.word("in") {
                    let list = self.list(line).map_err(error)?;
                    line.end().map_err(error)?;
                    block.need_body()?;
                    let (index, value) = match second {
                        Some(second) => (Some(first), Some(second)),
                        None if index => (Some(first), None),
                        None => (None, Some(first)),
                    };
                    if [&index, &value]
                        .iter()
                        .any(|v| matches!(v, Some(v) if v.list))
                    {
                        return Err(block.error("a loop can't fill a whole list"));
                    }
                    let body = self.in_loop(labels(&list), &block.children)?;
                    return Ok(Some(Statement::Data(Box::new(DataStatement::For {
                        index,
                        value,
                        list,
                        body,
                    }))));
                }
            }
            if is_for {
                return Err(block.error("write this like for each {_thing} in {list::*}:"));
            }
        }
        line.at = start;
        Ok(None)
    }

    /// A condition with lines below it doesn't need its `if`.
    pub(super) fn implicit_if(
        &mut self,
        block: &Block,
        line: &mut Phrase,
    ) -> Parsed<Option<Statement>> {
        let start = line.at;
        let condition = self.cond(line).ok();
        let condition = condition.filter(|c| line.done() && !matches!(c, Cond::Truthy(_)));
        let Some(condition) = condition else {
            line.at = start;
            return Ok(None);
        };
        let body = self.inner(block, line)?;
        Ok(Some(Statement::If(vec![(condition, body)], vec![])))
    }

    /// An effect may have its condition behind it.
    pub(super) fn only_if(&mut self, effect: Statement, line: &mut Phrase) -> Parsed<Statement> {
        if !line.word("if") {
            return Ok(effect);
        }
        let condition = self.cond(line)?;
        let statement = DataStatement::OnlyIf(condition, Box::new(effect));
        Ok(Statement::Data(Box::new(statement)))
    }

    pub(super) fn data_effect(&mut self, line: &mut Phrase) -> Parsed<Option<Statement>> {
        use DataStatement as D;
        let start = line.at;
        let Some(verb) = line.any_word() else {
            return Ok(None);
        };
        let statement = match verb.to_lowercase().as_str() {
            "remove" | "subtract" if line.one_of(&["all", "every"]) => {
                // `remove all zombies within 5 blocks from` is about a list.
                if let Ok(what) = self.list(line)
                    && line.word("from")
                {
                    D::RemoveAll(what, self.var(line)?)
                } else {
                    line.at = start;
                    return Ok(None);
                }
            }
            "subtract" => {
                let value = self.list(line)?;
                line.expect(&["from"])?;
                return Ok(Some(Statement::Remove(value, self.var(line)?)));
            }
            "increase" => {
                let var = self.var(line)?;
                line.expect(&["by"])?;
                return Ok(Some(Statement::Add(self.list(line)?, var)));
            }
            "decrease" | "reduce" => {
                let var = self.var(line)?;
                line.expect(&["by"])?;
                return Ok(Some(Statement::Remove(self.list(line)?, var)));
            }
            "delete" | "clear" => {
                let mut vars = vec![self.var(line)?];
                while line.sign(",") || line.word("and") {
                    line.word("and");
                    vars.push(self.var(line)?);
                }
                D::Delete(vars)
            }
            "replace" => {
                let first = line.one_of(&["the first", "first"]);
                if !first {
                    line.one_of(&["all", "every"]);
                }
                let what = self.list(line)?;
                let (with, var) = if line.word("in") {
                    let var = self.var(line)?;
                    line.expect(&["with"])?;
                    (self.expr(line)?, var)
                } else {
                    line.expect(&["with"])?;
                    let with = self.expr(line)?;
                    line.expect(&["in"])?;
                    (with, self.var(line)?)
                };
                D::Replace {
                    what,
                    with,
                    var,
                    first,
                    same_case: line.phrase("with case sensitivity"),
                }
            }
            "sort" => {
                let var = self.list_var(line)?;
                let descending = direction(line);
                let by = line.one_of(&["by", "based on"]).then(|| self.mapping(line));
                D::Sort {
                    var,
                    descending: descending.unwrap_or(false),
                    by: by.transpose()?,
                }
            }
            "transform" | "map" => {
                let var = self.list_var(line)?;
                line.expect(&["using", "with"])?;
                D::Map(var, self.mapping(line)?)
            }
            "exit" | "stop" | "continue" => {
                let continues = verb.eq_ignore_ascii_case("continue");
                let Some(sections) = self.leaving(line, continues)? else {
                    line.at = start;
                    return Ok(None);
                };
                return Ok(Some(if continues {
                    Statement::Continue(sections - 1)
                } else {
                    Statement::Leave(sections)
                }));
            }
            _ => {
                line.at = start;
                return Ok(None);
            }
        };
        Ok(Some(Statement::Data(Box::new(statement))))
    }

    /// How many sections `exit 2 loops` and the like end.
    fn leaving(&mut self, line: &mut Phrase, continues: bool) -> Parsed<Option<usize>> {
        let mut count = Some(1);
        if continues {
            line.one_of(&["this", "the", "current", "the current"]);
            let nth = self.nth(line);
            let end = line.word("loop") || line.done() || is_word(line, 0, "if");
            if !end {
                return Ok(None);
            }
            self.need_loop()?;
            let loops = self.sections.iter().filter(|l| **l).count();
            if let Some(n) = nth {
                // Skript counts these from the outside.
                let n = (1..=loops).contains(&n).then(|| loops - n + 1);
                count = Some(n.ok_or("there aren't that many loops here")?);
            }
        } else {
            if let Some(Token::Number(n)) = line.peek() {
                line.at += 1;
                count = Some(*n as usize);
            } else if line.word("all") {
                count = None;
            } else {
                line.one_of(&["the", "this", "a"]);
            }
        }
        let wanted = if continues || line.one_of(&["loop", "loops"]) {
            Some(true)
        } else if line.one_of(&["conditional", "conditionals"]) {
            Some(false)
        } else if line.one_of(&["section", "sections"]) {
            None
        } else {
            return Ok(None);
        };
        if wanted == Some(true) {
            self.need_loop()?;
        }
        let matching = |is_loop: &bool| wanted.is_none_or(|w| w == *is_loop);
        let mut left =
            count.unwrap_or_else(|| self.sections.iter().filter(|l| matching(l)).count());
        let mut sections = 0;
        for is_loop in self.sections.iter().rev() {
            if left == 0 {
                break;
            }
            sections += 1;
            left -= usize::from(matching(is_loop));
        }
        if left > 0 || sections == 0 {
            return Err("there aren't that many sections here to leave".into());
        }
        Ok(Some(sections))
    }

    fn list_var(&mut self, line: &mut Phrase) -> Parsed<VarRef> {
        let var = self.var(line)?;
        if var.list {
            Ok(var)
        } else {
            Err("this needs a list, such as {names::*}".into())
        }
    }

    /// What to do with each `input`. Brackets around it are optional.
    fn mapping(&mut self, line: &mut Phrase) -> Parsed<Expr> {
        let held = std::mem::take(&mut self.held);
        self.inputs += 1;
        let bracket = line.sign("[");
        let value = self.expr(line);
        self.inputs -= 1;
        self.held = held;
        let value = value?;
        if bracket && !line.sign("]") {
            return Err(format!("a [ is missing its ]{}", line.before()));
        }
        Ok(value)
    }

    /// `2nd`, `3rd` and so on.
    fn nth(&mut self, line: &mut Phrase) -> Option<usize> {
        for (word, n) in [("first", 1), ("second", 2), ("third", 3)] {
            if line.word(word) {
                return Some(n);
            }
        }
        let start = line.at;
        if let Some(Token::Number(n)) = line.peek() {
            line.at += 1;
            if line.one_of(&["st", "nd", "rd", "th"]) {
                return Some(*n as usize);
            }
        }
        line.at = start;
        None
    }

    /// One value, or several unless the first is a list already.
    pub(super) fn items(&mut self, line: &mut Phrase) -> Parsed<Expr> {
        self.items_before(line, |_| true)
    }

    /// The same on the right side of a comparison, where in
    /// `is any of 1 and 2 and {x} is 3` the last `and` joins conditions.
    fn choices(&mut self, line: &mut Phrase) -> Parsed<Expr> {
        self.items_before(line, |line| !starts_comparison(line))
    }

    fn items_before(&mut self, line: &mut Phrase, fits: fn(&Phrase) -> bool) -> Parsed<Expr> {
        let first = self.owned(line)?;
        if is_many(&first) {
            return Ok(first);
        }
        let mut items = vec![first];
        loop {
            let start = line.at;
            if !(line.sign(",") || line.word("and")) {
                break;
            }
            line.word("and");
            match self.owned(line) {
                Ok(item) if fits(line) => items.push(item),
                _ => {
                    line.at = start;
                    break;
                }
            }
        }
        Ok(if items.len() == 1 {
            items.remove(0)
        } else {
            Expr::Many(items)
        })
    }

    /// The first of two values with an `and` between them.
    fn low(&mut self, line: &mut Phrase) -> Parsed<Expr> {
        let outer = std::mem::replace(&mut self.in_range, true);
        let value = self.sum(line);
        self.in_range = outer;
        value
    }

    /// A number, a variable or something in brackets.
    fn count(&mut self, line: &mut Phrase) -> Parsed<Option<Expr>> {
        match line.peek() {
            Some(Token::Number(n)) => {
                line.at += 1;
                Ok(Some(number(*n)))
            }
            Some(Token::Var(_)) => self.var(line).map(|v| Some(Expr::Var(v))),
            Some(Token::Sign("(")) => self.primary(line).map(Some),
            _ => Ok(None),
        }
    }

    /// `element of`, `word of`, `character of` or `argument`.
    fn part_of(&mut self, which: Which, line: &mut Phrase) -> Parsed<Option<Expr>> {
        let start = line.at;
        if line.one_of(&["element", "elements"]) {
            line.word("out");
            line.expect(&["of", "in", "from"])?;
            return Ok(Some(data(DataExpr::Elements(which, self.items(line)?))));
        }
        if line.one_of(&["word", "words"]) {
            line.expect(&["of", "in"])?;
            return Ok(Some(part(self.owned(line)?, |text| {
                DataExpr::Elements(which, data(DataExpr::Words(text)))
            })));
        }
        if line.one_of(&["character", "characters"]) {
            line.expect(&["of", "in"])?;
            return Ok(Some(part(self.owned(line)?, |text| {
                DataExpr::Characters(which, text)
            })));
        }
        if line.one_of(&["argument", "arguments", "arg", "args"]) {
            return self.args(Some(which), line).map(Some);
        }
        line.at = start;
        Ok(None)
    }

    /// Of a text if one is given, or else of the command.
    fn args(&mut self, which: Option<Which>, line: &mut Phrase) -> Parsed<Expr> {
        if line.word("of") {
            return Ok(part(self.owned(line)?, |text| {
                let words = DataExpr::Words(text);
                match which {
                    Some(which) => DataExpr::Elements(which, data(words)),
                    None => words,
                }
            }));
        }
        if self.command.is_none() {
            return Err(
                "there are only arguments inside a command. For those of a text, write arguments of {_text}"
                    .into(),
            );
        }
        Ok(data(DataExpr::Args(which)))
    }

    /// Values that start with a number or variable.
    pub(super) fn data_primary(&mut self, line: &mut Phrase) -> Parsed<Option<Expr>> {
        if !matches!(line.peek(), Some(Token::Number(_) | Token::Var(_))) {
            return Ok(None);
        }
        let start = line.at;
        line.at += 1;
        let is_nth = line.one_of(&["st", "nd", "rd", "th"]);
        let random = !is_nth && is_word(line, 0, "random") && {
            line.at += 1;
            let distinct = line.word("distinct");
            line.at -= usize::from(distinct);
            is_word(line, isize::from(distinct), "elements")
        };
        line.at = start;
        if !is_nth && !random {
            return Ok(None);
        }
        let n = self.count(line)?.expect("checked above");
        line.at += 1;
        let which = if random {
            Which::Random(n, line.word("distinct"))
        } else if line.one_of(&["to last", "last"]) {
            Which::AtLast(n)
        } else {
            Which::At(n)
        };
        let found = self.part_of(which, line)?;
        if found.is_none() {
            line.at = start;
        }
        Ok(found)
    }

    pub(super) fn data_phrase(&mut self, line: &mut Phrase) -> Parsed<Option<Expr>> {
        let start = line.at;
        let found = self.deeper(|scope| scope.data_words(line))?;
        if found.is_none() {
            line.at = start;
        }
        Ok(found)
    }

    /// Limits how far values can stand inside each other.
    pub(super) fn deeper<T>(&mut self, read: impl FnOnce(&mut Self) -> Parsed<T>) -> Parsed<T> {
        self.depth += 1;
        self.steps += 1;
        let result = if self.depth > TOO_DEEP || self.steps > TOO_MANY_STEPS {
            Err("this line is too complicated. Split it up using {variables}".into())
        } else {
            read(self)
        };
        self.depth -= 1;
        result
    }

    fn data_words(&mut self, line: &mut Phrase) -> Parsed<Option<Expr>> {
        use DataExpr as D;
        let some = |expr: DataExpr| Ok(Some(data(expr)));
        if let Some(found) = self.time_words(line)? {
            return Ok(Some(found));
        }
        // Only some lists can have an `all` in front.
        let all = line.one_of(&["all of the", "all the", "all"]);
        let from = &["from", "between"];
        let whole = line.word("integers");
        if whole || line.word("numbers") {
            line.expect(from)?;
            let low = self.low(line)?;
            line.expect(&["to", "and"])?;
            return some(D::Numbers(low, self.sum(line)?, whole));
        }
        if line.one_of(&["arguments", "args"]) {
            return self.args(None, line).map(Some);
        }
        if line.word("words") {
            line.expect(&["of", "in"])?;
            return Ok(Some(part(self.owned(line)?, D::Words)));
        }
        if let Some(found) =
            self.position_words(if all { Which::All } else { Which::First }, line)?
        {
            return Ok(Some(found));
        }
        if all {
            return Ok(None);
        }

        if line.one_of(&["any one of", "any of", "one of"]) {
            return some(D::AnyOf(self.items(line)?));
        }
        for (words, order) in [
            ("alphabetically sorted", Order::ByLetter),
            ("reversed", Order::Reversed),
            ("shuffled", Order::Shuffled),
            ("sorted", Order::Sorted),
        ] {
            if line.phrase(words) {
                if order == Order::Sorted && line.one_of(&["indices of", "indexes of"]) {
                    let list = self.items(line)?;
                    let descending = direction(line).unwrap_or(false);
                    return some(D::Indexes(list, Some(descending)));
                }
                return some(D::Order(order, self.items(line)?));
            }
        }
        if line.one_of(&["keyed", "indexed"]) {
            return some(D::Keyed(self.items(line)?));
        }
        if line.one_of(&[
            "recursive size of",
            "recursive amount of",
            "recursive number of",
        ]) {
            line.word("the");
            return some(D::DeepSize(self.list_var(line)?));
        }
        if line.word("whether") {
            return some(D::Whether(self.cond(line)?));
        }
        if line.word("input") {
            if self.inputs == 0 {
                return Err("input only works in where, sort, map and transform".into());
            }
            line.at -= 1;
            return self.near(line);
        }
        for (word, previous) in [("previous", true), ("next", false)] {
            if line.word(word) {
                let Some(what) = loop_word(line) else {
                    return Ok(None);
                };
                let depth = self.which_loop(&what)?;
                return some(if previous {
                    D::LoopPrevious(depth)
                } else {
                    D::LoopNext(depth)
                });
            }
        }

        for word in ["argument", "arg", "word", "character"] {
            if line.word(word) {
                if word == "character" {
                    line.word("at");
                    line.one_of(&["index", "position"]);
                }
                let Some(n) = self.count(line)? else {
                    // `argument` alone is the only one.
                    return if word.starts_with("arg") {
                        self.args(Some(Which::First), line).map(Some)
                    } else {
                        Ok(None)
                    };
                };
                return self.named_part(word, Which::At(n), line).map(Some);
            }
        }
        // arg-1
        if let Some(Token::Word(word)) = line.peek()
            && let Some((name, n)) = word.split_once('-')
            && ["arg", "argument"].contains(&name.to_lowercase().as_str())
            && let Ok(n) = n.parse::<u32>()
        {
            line.at += 1;
            return self.args(Some(Which::At(number(n.into()))), line).map(Some);
        }
        if let Some(found) = self.typed_arg(line)? {
            return Ok(Some(found));
        }
        for (word, last) in [("first", false), ("last", true)] {
            if line.word(word) {
                let which = match (self.count(line)?, last) {
                    (Some(n), false) => Which::FirstOf(n),
                    (Some(n), true) => Which::LastOf(n),
                    (None, false) => Which::First,
                    (None, true) => Which::Last,
                };
                if is_word(line, 0, "index") || is_word(line, 0, "position") {
                    return self.position_words(which, line);
                }
                return self.part_of(which, line);
            }
        }
        if let Some(n) = self.nth(line) {
            return self.part_of(Which::At(number(n as f64)), line);
        }
        if line.word("elements") {
            line.expect(from)?;
            let low = self.low(line)?;
            line.expect(&["to", "and"])?;
            let which = Which::Between(low, self.sum(line)?);
            line.word("out");
            line.expect(&["of", "in", "from"])?;
            return some(D::Elements(which, self.items(line)?));
        }

        if line.word("characters") {
            if line.word("at") {
                line.one_of(&["indexes", "indices", "positions"]);
                let which = Which::At(self.list(line)?);
                line.expect(&["of", "in"])?;
                return some(D::Characters(which, self.owned(line)?));
            }
            line.one_of(from);
            let low = self.low(line)?;
            line.expect(&["to", "and"])?;
            let high = self.sum(line)?;
            line.expect(&["of", "in"])?;
            return some(D::Substring(self.owned(line)?, low, high));
        }
        if line.one_of(&[
            "part of",
            "substring of",
            "subtext of",
            "sub text of",
            "sub string of",
        ]) {
            let text = self.owned(line)?;
            line.expect(from)?;
            line.one_of(&["characters", "character", "indices", "index"]);
            let low = self.low(line)?;
            line.expect(&["to", "and"])?;
            line.one_of(&["character", "index"]);
            return some(D::Substring(text, low, self.sum(line)?));
        }
        if line.one_of(&["join", "concatenate", "concat"]) {
            let list = self.items(line)?;
            let with = line.one_of(&["with", "using", "by"]).then(|| {
                line.word("the");
                line.word("delimiter");
                self.owned(line)
            });
            return some(D::Join(list, with.transpose()?));
        }
        if line.word("split") {
            let text = self.owned(line)?;
            line.expect(&["at", "by", "using"])?;
            return self.split(text, line).map(Some);
        }
        if let Some(case) = case(line) {
            line.word("of");
            return some(D::Case(case, self.owned(line)?));
        }
        if line.one_of(&["capitalised", "capitalized"]) {
            return some(D::Case(Case::Upper, self.owned(line)?));
        }
        if line.word("trimmed") {
            return some(D::Trimmed(self.owned(line)?));
        }
        if line.word("rounded") {
            let how = if line.word("up") {
                f64::ceil
            } else if line.word("down") {
                f64::floor
            } else {
                f64::round
            };
            return some(D::Rounded(self.owned(line)?, how));
        }
        Ok(None)
    }

    /// The rest of `argument 2`, `word 2 of` or `character 2 of`.
    fn named_part(&mut self, word: &str, which: Which, line: &mut Phrase) -> Parsed<Expr> {
        if word.starts_with("arg") {
            return self.args(Some(which), line);
        }
        line.expect(&["of", "in"])?;
        let text = self.owned(line)?;
        Ok(part(text, |text| match word {
            "word" => DataExpr::Elements(which, data(DataExpr::Words(text))),
            _ => DataExpr::Characters(which, text),
        }))
    }

    /// `index of "b" in "abc"` or `indices of {list::*}`.
    fn position_words(&mut self, which: Which, line: &mut Phrase) -> Parsed<Option<Expr>> {
        let place = is_word(line, 0, "position");
        let many = line.one_of(&["indices of", "indexes of", "positions of"]);
        if !many && !line.one_of(&["index of", "position of"]) {
            return Ok(None);
        }
        line.word("the");
        line.phrase("value of");
        line.phrase("value");
        let what = self.owned(line)?;
        if line.word("in") {
            let of = self.items(line)?;
            let which = if many { Which::All } else { which };
            return Ok(Some(data(DataExpr::PositionOf { what, of, which })));
        }
        if many {
            return Ok(Some(data(DataExpr::Indexes(what, direction(line)))));
        }
        if place {
            // The one in the world.
            return Ok(Some(Expr::Prop(Prop::Position, Box::new(what))));
        }
        Err(format!("say in what to look{}", line.before()))
    }

    fn time_words(&mut self, line: &mut Phrase) -> Parsed<Option<Expr>> {
        use DataExpr as D;
        let some = |expr: DataExpr| Ok(Some(data(expr)));
        if line.word("now") {
            return some(D::Now);
        }
        if line.one_of(&["unix timestamp", "unix time"]) {
            let date = line.word("of").then(|| self.owned(line)).transpose()?;
            return some(D::UnixTime(date));
        }
        if line.one_of(&["unix date of", "unix date from"]) {
            return some(D::FromUnix(self.owned(line)?));
        }
        if line.phrase("time since") {
            return some(D::Since(self.owned(line)?));
        }
        if line.one_of(&["time until", "time remaining until", "remaining time until"]) {
            return some(D::Until(self.owned(line)?));
        }
        if line.one_of(&["difference between", "difference of"]) {
            let a = self.low(line)?;
            line.expect(&["and"])?;
            return some(D::Difference(a, self.sum(line)?));
        }
        if line.word("formatted") {
            line.word("human-readable");
            let date = self.owned(line)?;
            let how = line.one_of(&["as", "with"]).then(|| self.owned(line));
            return some(D::Formatted(date, how.transpose()?));
        }
        // hours of {_time}
        if let Some(Token::Word(word)) = line.peek()
            && word.ends_with(['s', 'S'])
            && let Some(unit) = time::unit(word)
            && is_word(line, 1, "of")
        {
            line.at += 2;
            return some(D::In(self.owned(line)?, unit));
        }
        Ok(None)
    }

    /// `text argument` is the argument that is a text.
    fn typed_arg(&mut self, line: &mut Phrase) -> Parsed<Option<Expr>> {
        let Some(kinds) = &self.command else {
            return Ok(None);
        };
        for words in [2, 1] {
            let start = line.at;
            let name: Vec<&str> = (0..words).filter_map(|_| line.any_word()).collect();
            if let Some((kind, false)) = args::named(&name.join(" "))
                && line.one_of(&["argument", "arg"])
            {
                let index = kinds.iter().position(|k| *k == kind);
                let index = index.ok_or(format!(
                    "this command has no argument that is {}",
                    kind.name()
                ))?;
                let which = Which::At(number(index as f64 + 1.0));
                return Ok(Some(data(DataExpr::Args(Some(which)))));
            }
            line.at = start;
        }
        Ok(None)
    }

    fn split(&mut self, text: Expr, line: &mut Phrase) -> Parsed<Expr> {
        line.word("the");
        line.word("delimiter");
        let at = self.owned(line)?;
        let same_case = line.phrase("with case sensitivity");
        let trim = line.word("without");
        if trim {
            line.word("the");
            line.expect(&["trailing"])?;
            line.word("empty");
            line.expect(&["text", "string"])?;
        }
        Ok(data(DataExpr::Split {
            text,
            at,
            same_case,
            trim,
        }))
    }

    /// Words behind a value that make another one of it. Also returns whether
    /// there were any.
    pub(super) fn data_suffix(&mut self, value: Expr, line: &mut Phrase) -> Parsed<(Expr, bool)> {
        self.deeper(|scope| scope.suffix(value, line))
    }

    fn suffix(&mut self, value: Expr, line: &mut Phrase) -> Parsed<(Expr, bool)> {
        use DataExpr as D;
        let start = line.at;
        let done = |expr: DataExpr| Ok((data(expr), true));
        if line.phrase("parsed as") {
            if let Some(Token::Text(pattern)) = line.peek() {
                line.at += 1;
                let pattern = Pattern::new(pattern, '%', '%', |name| {
                    let (kind, _) =
                        args::named(name).ok_or(format!("there is no type called {name}"))?;
                    Ok(Arg {
                        name: None,
                        kind,
                        default: None,
                    })
                })?;
                return done(D::ParsedWith(value, pattern));
            }
            line.one_of(&["a", "an"]);
            let start = line.at;
            for words in [2, 1] {
                let name: Vec<&str> = (0..words).filter_map(|_| line.any_word()).collect();
                if name.len() == words
                    && let Some((kind, _)) = args::named(&name.join(" "))
                {
                    return done(D::ParsedAs(value, kind));
                }
                line.at = start;
            }
            return Err(format!(
                "there is no type called {}. Try integer, number, boolean, time span, date, \
                 player, item, block, mob, location or text",
                line.rest()
            ));
        }
        if line.one_of(&["split at", "split by", "split using"]) {
            return Ok((self.split(value, line)?, true));
        }
        if line.word("repeated") {
            let times = self.owned(line)?;
            line.expect(&["times", "time"])?;
            return done(D::Repeated(value, times));
        }
        if line.word("in") {
            if let Some(case) = case(line) {
                return done(D::Case(case, value));
            }
            line.at = start;
        }
        if line.word("formatted") {
            line.word("human-readable");
            let how = line.one_of(&["as", "with"]).then(|| self.owned(line));
            return done(D::Formatted(value, how.transpose()?));
        }
        if line.one_of(&["ago", "in the past"]) {
            return done(D::Moved(None, value, -1.0));
        }
        if line.one_of(&["later", "from now", "in the future"]) {
            return done(D::Moved(None, value, 1.0));
        }
        if matches!(value, Expr::Span(..)) {
            for (word, sign) in [("before", -1.0), ("after", 1.0)] {
                if line.word(word) {
                    return done(D::Moved(Some(self.owned(line)?), value, sign));
                }
            }
        }
        if line.one_of(&["mapped", "transformed"]) {
            line.expect(&["using", "with"])?;
            return done(D::Mapped(value, self.mapping(line)?));
        }
        Ok((value, false))
    }

    /// The rest of `1 minute and 30 seconds`.
    pub(super) fn more_time(&self, value: Expr, mut unit: f64, line: &mut Phrase) -> Expr {
        let Expr::Const(Value::Number(n)) = value else {
            return Expr::Span(Box::new(value), unit);
        };
        let first = unit;
        let mut count = n;
        loop {
            let start = line.at;
            line.sign(",");
            if !self.in_range {
                line.word("and");
            }
            if let Some(Token::Number(n)) = line.peek() {
                line.at += 1;
                // 90 seconds aren't a part of 1 minute.
                if let Some(smaller) = line.unit().filter(|u| *u < unit && n * u < unit) {
                    count += n * smaller / first;
                    unit = smaller;
                    continue;
                }
            }
            line.at = start;
            return Expr::Span(Box::new(number(count)), first);
        }
    }

    /// `otherwise` and `if ... else` reach over everything before them.
    pub(super) fn data_tail(&mut self, mut value: Expr, line: &mut Phrase) -> Parsed<Expr> {
        loop {
            if line.sign("?") || (!self.in_choice && line.word("otherwise")) {
                let other = self.sum(line)?;
                value = data(DataExpr::Otherwise(value, other));
                continue;
            }
            let start = line.at;
            if line.word("if") {
                let outer = std::mem::replace(&mut self.in_choice, true);
                let condition = self.cond(line);
                self.in_choice = outer;
                if let Ok(condition) = condition {
                    line.sign(",");
                    if line.one_of(&["else", "otherwise"]) {
                        let other = self.sum(line)?;
                        value = data(DataExpr::Choice(condition, value, other));
                        continue;
                    }
                }
                // Then it belongs to the whole line.
                line.at = start;
            }
            return Ok(value);
        }
    }

    /// Gives the left side back if this isn't one of these conditions.
    pub(super) fn data_comparison(
        &mut self,
        left: Expr,
        line: &mut Phrase,
    ) -> Parsed<Result<Cond, Expr>> {
        let start = line.at;
        let done = |negate: bool, condition: Cond| {
            Ok(Ok(if negate {
                Cond::Not(Box::new(condition))
            } else {
                condition
            }))
        };
        let new = |condition: DataCond| Cond::Data(Box::new(condition));
        let negate = line.one_of(&["doesn't", "does not", "don't", "do not"]);
        let ends = line.one_of(&["ends with", "end with"]);
        if ends || line.one_of(&["starts with", "start with"]) {
            let with = self.expr(line)?;
            return done(negate, new(DataCond::Starts(left, with, ends)));
        }
        line.at = start;

        let mut negate = line.one_of(&["wasn't", "weren't"]);
        if negate || line.one_of(&["was", "were"]) {
            negate |= line.word("not");
            let more = line.one_of(&["more than", "greater than"]);
            if !more && !line.one_of(&["less than", "smaller than"]) {
                return Err("write this like {_date} was more than 5 minutes ago".into());
            }
            let when = match self.expr(line)? {
                Expr::Data(when) if matches!(*when, DataExpr::Moved(..)) => Expr::Data(when),
                time => data(DataExpr::Moved(None, time, -1.0)),
            };
            // Longer ago is an earlier date.
            let compare = if more {
                Compare::Less
            } else {
                Compare::Greater
            };
            return done(negate, Cond::Compare(left, compare, vec![when]));
        }

        let mut negate = line.one_of(&["isn't", "aren't"]);
        if negate || line.one_of(&["is", "are"]) {
            negate |= line.word("not");
            for (word, compare) in [("after", Compare::Greater), ("before", Compare::Less)] {
                if line.word(word) {
                    let date = self.expr(line)?;
                    return done(negate, Cond::Compare(left, compare, vec![date]));
                }
            }
            if line.word("between") {
                let low = self.low(line)?;
                line.expect(&["and"])?;
                let high = self.sum(line)?;
                return done(negate, new(DataCond::Between(left, low, high)));
            }
            if line.one_of(&["any of", "any one of", "one of"]) {
                let mut choices = vec![data(DataExpr::AnyOf(self.choices(line)?))];
                while line.word("or") {
                    let start = line.at - 1;
                    match self.expr(line) {
                        Ok(choice) if !starts_comparison(line) => choices.push(choice),
                        _ => {
                            line.at = start;
                            break;
                        }
                    }
                }
                return done(negate, Cond::Compare(left, Compare::Is, choices));
            }
            // Leaves `is in water` and the like alone.
            if line.word("in")
                && matches!(
                    line.peek(),
                    Some(Token::Var(_) | Token::Text(_) | Token::Sign("("))
                )
            {
                return done(negate, new(DataCond::In(left, self.choices(line)?)));
            }
        }
        line.at = start;
        Ok(Err(left))
    }

    /// The loop that `loop-value`, `loop-block` or `loop-value-2` is about.
    pub(super) fn which_loop(&self, what: &str) -> Parsed<usize> {
        if self.loops.is_empty() {
            return Err(format!("loop-{what} only works inside a loop"));
        }
        let (name, nth) = match what.rsplit_once('-') {
            Some((name, n)) if n.parse::<usize>().is_ok() => (name, n.parse::<usize>().ok()),
            _ => (what, None),
        };
        let counts = ["counter", "iteration"].contains(&name);
        // A while has no values of its own.
        let fits = |labels: &HashSet<String>| {
            counts
                || (!labels.is_empty()
                    && (["value", "index"].contains(&name)
                        || labels.contains(name)
                        || labels.contains("anything")))
        };
        let mut fitting = (0..self.loops.len()).filter(|i| fits(&self.loops[*i]));
        if let Some(nth) = nth {
            let found = nth.checked_sub(1).and_then(|n| fitting.nth(n));
            return found.ok_or(format!("there is no loop here for loop-{what}"));
        }
        let exact = self.loops.iter().rposition(|l| l.contains(name));
        let last = fitting.next_back();
        // `loop-block` is the innermost loop that goes over blocks.
        exact
            .or(last)
            .or_else(|| {
                let plain = ["value", "index", "number"].contains(&name);
                plain.then_some(self.loops.len() - 1)
            })
            .ok_or_else(|| format!("no loop here goes over a {name}. loop-value always works"))
    }

    pub(super) fn loop_value(&self, what: &str) -> Parsed<Expr> {
        let depth = self.which_loop(what)?;
        let name = what.trim_end_matches(|c: char| c == '-' || c.is_ascii_digit());
        Ok(match name {
            "index" => Expr::LoopIndex(depth),
            "counter" | "iteration" => data(DataExpr::LoopCount(depth)),
            _ => Expr::LoopValue(depth),
        })
    }

    pub(super) fn is_function(&self, name: &str) -> bool {
        self.functions.contains_key(name)
            || ["location", "place", "vector", "player"].contains(&name)
            || built_in(name).is_some()
    }

    pub(super) fn call(&mut self, name: &str, line: &mut Phrase) -> Parsed<Expr> {
        let mut args = Vec::new();
        while !line.sign(")") {
            args.push(self.expr(line)?);
            let and = line.sign(",") | line.word("and");
            if !and && line.peek() != Some(&Token::Sign(")")) {
                return Err(format!("a ( is missing its ){}", line.before()));
            }
        }
        let own = self.functions.get(name).cloned();
        if let Some(takes) = &own
            && takes.one_list
            && args.len() > 1
        {
            args = vec![Expr::Many(args)];
        }
        let (least, most) = match &own {
            Some(takes) => (takes.least, takes.most),
            None => match name {
                "location" | "place" | "vector" => (3, 3),
                "player" => (1, 1),
                _ => built_in(name).ok_or(format!("there is no function called {name}"))?,
            },
        };
        if !(least..=most).contains(&args.len()) {
            let wanted = match (least, most) {
                (least, usize::MAX) => format!("at least {least}"),
                (least, most) if least == most => most.to_string(),
                (least, most) => format!("{least} to {most}"),
            };
            return Err(format!(
                "{name} takes {wanted} value{}, not {}",
                if wanted.ends_with('1') { "" } else { "s" },
                args.len()
            ));
        }
        if let Some(takes) = own {
            if takes.scripts.len() > 1 {
                let name_of = |script: &String| match script.as_str() {
                    THIS_SCRIPT => "this script".to_owned(),
                    script => format!("\"{script}\""),
                };
                let scripts: Vec<_> = takes.scripts.iter().map(name_of).collect();
                return Err(format!(
                    "{name} is a function in {}. Give one another name, or write local before it",
                    scripts.join(" and ")
                ));
            }
            let script = match takes.scripts.into_iter().next() {
                Some(script) => Some(script).filter(|s| s != THIS_SCRIPT),
                None => self.script.clone(),
            };
            let key = (script, name.to_owned());
            self.called.push(key.clone());
            return Ok(Expr::Call(key, args));
        }
        Ok(match name {
            "location" | "place" | "vector" => {
                let axes = <[Expr; 3]>::try_from(args).expect("counted above");
                Expr::Place(Box::new(axes))
            }
            "player" => Expr::Player(Box::new(args.remove(0))),
            _ => data(DataExpr::BuiltIn(name.to_owned(), args)),
        })
    }
}

/// Whether this is `if any:` (true) or `if all:`, whose conditions stand below.
pub(super) fn several(block: &Block) -> Option<bool> {
    let mut line = Phrase::new(&block.tokens);
    line.word("else");
    if !block.opens || !line.word("if") {
        return None;
    }
    let any = line.one_of(&["any of", "any", "at least one of", "at least one"]);
    if !any {
        line.word("all");
    }
    line.done().then_some(any)
}

fn direction(line: &mut Phrase) -> Option<bool> {
    if line.phrase("in descending order") {
        Some(true)
    } else if line.phrase("in ascending order") {
        Some(false)
    } else {
        None
    }
}

/// The `value` of a `loop-value` that comes next.
fn loop_word(line: &mut Phrase) -> Option<String> {
    let Some(Token::Word(word)) = line.peek() else {
        return None;
    };
    let what = word.to_lowercase().strip_prefix("loop-")?.to_owned();
    line.at += 1;
    Some(what)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(source: &str) -> Result<Program, String> {
        super::parse(source, &[])
    }

    #[test]
    fn mistakes_are_explained() {
        for (source, expected) in [
            ("exit 2 loops", "Line 1: this only works inside a loop"),
            (
                "loop 2 times:\n\texit 2 loops",
                "Line 2: there aren't that many sections",
            ),
            ("if any:\n\t1 is 1", "Line 1: this needs a then:"),
            ("then:\n\tjump", "Line 1: this then doesn't follow"),
            (
                "print \"5\" parsed as foo",
                "Line 1: there is no type called \"foo\"",
            ),
            ("print arg-1", "Line 1: there are only arguments inside"),
            ("print input", "Line 1: input only works in"),
            ("sort {x}", "Line 1: this needs a list"),
            ("command /x:\n\tjump", "Line 2: a command can have"),
            (
                "command /x <foo>:\n\ttrigger:\n\t\tjump",
                "Line 1: there is no type called foo",
            ),
            ("command /x:\n\tusage: hi", "Line 1: this command needs"),
            (
                "command /x <text>:\n\ttrigger:\n\t\tprint number argument",
                "Line 3: this command has no argument that is a number",
            ),
            (
                "function f(a, b = 5):\n\tjump\nf()",
                "Line 3: f takes 1 to 2 values, not 0",
            ),
            ("print sin()", "Line 1: sin takes 1 value, not 0"),
            ("variables:\n\t{_x} = 5", "Line 2: only a single variable"),
            ("set {a::*::b} to 1", "Line 1: a * only works at the end"),
            (
                "loop {a::*}:\n\tprint loop-value-2",
                "Line 2: there is no loop here for loop-value-2",
            ),
            ("for each 5:\n\tjump", "Line 1: write this like for each"),
        ] {
            let got = parse(source).expect_err(source);
            assert!(got.starts_with(expected), "{source:?} gave {got:?}");
        }
    }

    #[test]
    fn long_lines_are_refused_not_a_crash() {
        for source in [
            format!("print 1{}", " + 1".repeat(100_000)),
            format!("print 1{}", " otherwise 1".repeat(100_000)),
            format!("print {}1", "sorted ".repeat(1900)),
            format!("print {}1", "1 if 1 is ".repeat(600)),
            format!("print {}1", "index of ".repeat(900)),
            format!("{}jump", "make all bots ".repeat(20_000)),
            format!("print {}\"a\"", "bot named ".repeat(20_000)),
            format!("print {}1", "whether (".repeat(30)),
            format!("if {}1{} + 1", "(whether ".repeat(35), ")".repeat(35)),
        ] {
            assert!(parse(&source).is_err());
        }
    }
}
