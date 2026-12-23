//! Turns a script into a syntax tree. Every mistake that can be found before
//! running is found here, so a bot doesn't stop halfway through its work.

use std::{
    collections::{HashMap, HashSet},
    thread,
};

use super::{
    args,
    ast::*,
    lexer::{Token, split_percent, tokens},
    names, time,
    value::Value,
};

#[path = "act_syntax.rs"]
mod act_syntax;
#[path = "data_parse.rs"]
mod data_parse;
#[path = "move_syntax.rs"]
mod move_syntax;
#[path = "near_syntax.rs"]
mod near_syntax;
#[path = "team_syntax.rs"]
mod team_syntax;

type Parsed<T> = Result<T, String>;

const TOO_DEEP: usize = 40;
/// Attempts to make sense of the parts of one line. Without a limit, some lines
/// would take forever.
const TOO_MANY_STEPS: usize = 20_000;
/// Words and signs in one line.
const TOO_LONG: usize = 2000;

/// Reads a script. It can use the functions of others, which are given by name.
///
/// Values inside each other go deep into the stack, and the window's thread has
/// only a small one on Windows.
pub fn parse(source: &str, others: &[(String, String)]) -> Result<Program, String> {
    thread::scope(|scope| {
        let work = thread::Builder::new()
            .stack_size(PARSER_STACK)
            .spawn_scoped(scope, || parse_here(source, others));
        let result = work.expect("threads can always be created").join();
        result.unwrap_or_else(|_| Err("this script can't be read".into()))
    })
}

fn parse_here(source: &str, others: &[(String, String)]) -> Result<Program, String> {
    let mut others: Vec<(&str, Vec<Block>)> = others
        .iter()
        .filter(|(_, source)| source.to_lowercase().contains("function"))
        .filter_map(|(name, source)| {
            // One with a mistake shouldn't stop the rest from working.
            let lines = read_lines(source).ok()?;
            let (blocks, _) = nest(&lines, 0, 0).ok()?;
            let functions = blocks.into_iter().filter(data_parse::is_function);
            Some((name.as_str(), functions.collect()))
        })
        .collect();
    let lines = read_lines(source)?;
    let (blocks, _) = nest(&lines, 0, 0)?;
    // The other scripts can use the functions of this one.
    let (own, blocks): (Vec<_>, Vec<_>) = blocks.into_iter().partition(data_parse::is_function);
    let mut parser = Scope::default();
    let mut program = Program::default();
    // Functions can be used above where they are written.
    for block in &own {
        parser.announce(block)?;
    }
    parser.announce_others(&others, None);
    for block in &own {
        program.functions.push(parser.function(block)?);
    }
    let mut start = Vec::new();
    for block in &blocks {
        if block.starts_with("variables") && block.opens && block.tokens.len() == 1 {
            program.defaults.extend(parser.defaults(block)?);
        } else if block.starts_with("command") {
            let (command, body) = parser.command(block)?;
            let event = Event::Command(program.commands.len());
            program.commands.push(command);
            program.triggers.push(Trigger {
                event,
                about: vec![],
                body,
            });
        } else if let Some((event, about)) = event(block).map_err(|e| block.error(e))? {
            block.need_body()?;
            parser.event = Some(event);
            let body = parser.body(&block.children)?;
            program.triggers.push(Trigger { event, about, body });
        } else {
            start.push(block);
        }
    }
    if !start.is_empty() {
        // Lines outside any event run at the start.
        parser.event = Some(Event::Start);
        let body = parser.body(start)?;
        program.triggers.insert(
            0,
            Trigger {
                event: Event::Start,
                about: vec![],
                body,
            },
        );
    }
    others.push((THIS_SCRIPT, own));
    add_called(&mut program, parser.called, &others)?;
    Ok(program)
}

const PARSER_STACK: usize = 32 * 1024 * 1024;

/// How the script itself is called where its name is needed. No script can have
/// this name.
const THIS_SCRIPT: &str = "";

/// Adds the functions of other scripts that are used, and those they use.
fn add_called(
    program: &mut Program,
    mut called: Vec<FunctionKey>,
    others: &[(&str, Vec<Block>)],
) -> Parsed<()> {
    let mut added = HashSet::new();
    while let Some(key) = called.pop() {
        let (Some(script), name) = &key else {
            continue;
        };
        if !added.insert(key.clone()) {
            continue;
        }
        let (_, blocks) = others
            .iter()
            .find(|(other, _)| other == script)
            .expect("it was announced");
        let mut scope = Scope {
            script: Some(script.clone()),
            ..Default::default()
        };
        let mistake = |e| format!("{name} has a mistake in \"{script}\". {e}");
        for block in blocks {
            scope.announce(block).map_err(mistake)?;
        }
        scope.announce_others(others, Some(script));
        for block in blocks {
            if data_parse::function_name(block).as_ref() != Some(name) {
                continue;
            }
            let mut function = scope.function(block).map_err(mistake)?;
            function.script = Some(script.clone());
            program.functions.push(function);
        }
        called.append(&mut scope.called);
    }
    Ok(())
}

struct RawLine {
    number: usize,
    indent: usize,
    text: String,
}

struct Block {
    number: usize,
    tokens: Vec<Token>,
    opens: bool,
    children: Vec<Block>,
}

impl Block {
    fn error(&self, message: impl std::fmt::Display) -> String {
        format!("Line {}: {message}", self.number)
    }

    fn starts_with(&self, word: &str) -> bool {
        matches!(self.tokens.first(), Some(Token::Word(w)) if w.eq_ignore_ascii_case(word))
    }

    fn need_body(&self) -> Parsed<()> {
        if !self.opens {
            Err(self.error("this line needs a : at the end"))
        } else if self.children.is_empty() {
            Err(self.error("the lines that belong to this one need to be indented below it"))
        } else {
            Ok(())
        }
    }
}

/// Drops blank lines and comments, and fills in `{@options}`.
fn read_lines(source: &str) -> Parsed<Vec<RawLine>> {
    let mut options: HashMap<String, String> = HashMap::new();
    let mut in_options = false;
    let mut out = Vec::new();
    for (i, line) in source.lines().enumerate() {
        let number = i + 1;
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let indent = line
            .chars()
            .take_while(|c| c.is_whitespace())
            .map(|c| if c == '\t' { 4 } else { 1 })
            .sum();
        if indent == 0 {
            in_options = trimmed
                .to_lowercase()
                .replace(' ', "")
                .starts_with("options:");
            if in_options {
                continue;
            }
        }
        if in_options {
            let (name, value) = trimmed
                .split_once(':')
                .ok_or(format!("Line {number}: write options like name: value"))?;
            let value = value.split(" #").next().unwrap_or_default().trim();
            options.insert(name.trim().to_lowercase(), value.to_owned());
            continue;
        }
        let mut text = String::new();
        let mut rest = trimmed;
        while let Some(at) = rest.find("{@") {
            let end = rest[at..]
                .find('}')
                .ok_or(format!("Line {number}: a {{ is missing its }}"))?;
            let name = rest[at + 2..at + end].trim().to_lowercase();
            let value = options
                .get(&name)
                .ok_or(format!("Line {number}: there is no option called {name}"))?;
            text.push_str(&rest[..at]);
            text.push_str(value);
            rest = &rest[at + end + 1..];
        }
        text.push_str(rest);
        out.push(RawLine {
            number,
            indent,
            text,
        });
    }
    Ok(out)
}

/// Groups lines under the ones they are indented below.
fn nest(lines: &[RawLine], mut at: usize, depth: usize) -> Parsed<(Vec<Block>, usize)> {
    let mut blocks: Vec<Block> = Vec::new();
    let Some(first) = lines.get(at) else {
        return Ok((blocks, at));
    };
    let indent = first.indent;
    if depth == 0 && indent > 0 {
        return Err(format!(
            "Line {}: this line shouldn't be indented",
            first.number
        ));
    }
    if depth > TOO_DEEP {
        return Err(format!(
            "Line {}: this is indented too deeply",
            first.number
        ));
    }
    while let Some(line) = lines.get(at) {
        if line.indent < indent {
            break;
        }
        if line.indent > indent {
            let parent = blocks.last_mut().filter(|b| b.opens).ok_or(format!(
                "Line {}: this line is indented more than the one above, which doesn't end in :",
                line.number
            ))?;
            let (children, next) = nest(lines, at, depth + 1)?;
            parent.children = children;
            at = next;
            if let Some(line) = lines.get(at)
                && line.indent > indent
            {
                return Err(format!(
                    "Line {}: this indentation doesn't line up with any line above",
                    line.number
                ));
            }
            continue;
        }
        let mut tokens = match data_parse::raw_tokens(&line.text, depth) {
            Some(tokens) => tokens,
            None => tokens(&line.text).map_err(|e| format!("Line {}: {e}", line.number))?,
        };
        if tokens.len() > TOO_LONG {
            return Err(format!("Line {}: this line is too long", line.number));
        }
        let opens = tokens.last() == Some(&Token::Sign(":"));
        if opens {
            tokens.pop();
        }
        blocks.push(Block {
            number: line.number,
            tokens,
            opens,
            children: Vec::new(),
        });
        at += 1;
    }
    Ok((blocks, at))
}

fn event(block: &Block) -> Parsed<Option<(Event, Vec<String>)>> {
    if block.opens
        && let Some(found) = act_syntax::event(&block.tokens)?
    {
        return Ok(Some(found));
    }
    Ok(basic_event(&block.tokens)?.map(|event| (event, vec![])))
}

fn basic_event(tokens: &[Token]) -> Parsed<Option<Event>> {
    let mut line = Phrase::new(tokens);
    if line.word("every") {
        let span = line.fixed_span()?;
        line.end()?;
        if span < 0.05 {
            return Err("this has to be at least 1 tick".into());
        }
        return Ok(Some(Event::Every(span)));
    }
    if !line.word("on") {
        return Ok(None);
    }
    const EVENTS: &[(&[&str], Event)] = &[
        (&["start", "script start", "run", "load"], Event::Start),
        (&["chat", "chat message", "message"], Event::Chat),
        (
            &[
                "console message",
                "console input",
                "console command",
                "console",
            ],
            Event::Console,
        ),
        (
            &["bot join", "bot connect", "bot connected"],
            Event::BotJoined,
        ),
        (
            &[
                "bot leave",
                "bot quit",
                "bot disconnect",
                "bot disconnected",
            ],
            Event::BotLeft,
        ),
        (&["death", "bot death"], Event::Death),
        (&["damage", "bot damage"], Event::Damage),
        (&["join", "player join"], Event::PlayerJoin),
        (
            &["quit", "player quit", "leave", "player leave"],
            Event::PlayerQuit,
        ),
    ];
    for (phrases, event) in EVENTS {
        for phrase in *phrases {
            let start = line.at;
            if line.phrase(phrase) && line.done() {
                return Ok(Some(*event));
            }
            line.at = start;
        }
    }
    Err("there is no such event. Try start, chat, death, damage, join or quit".into())
}

/// A line being read from left to right.
struct Phrase<'a> {
    tokens: &'a [Token],
    at: usize,
}

impl<'a> Phrase<'a> {
    fn new(tokens: &'a [Token]) -> Self {
        Self { tokens, at: 0 }
    }

    fn peek(&self) -> Option<&'a Token> {
        self.tokens.get(self.at)
    }

    fn done(&self) -> bool {
        self.at >= self.tokens.len()
    }

    fn any_word(&mut self) -> Option<&'a str> {
        let Some(Token::Word(word)) = self.peek() else {
            return None;
        };
        self.at += 1;
        Some(word)
    }

    fn word(&mut self, wanted: &str) -> bool {
        let found = matches!(self.peek(), Some(Token::Word(w)) if w.eq_ignore_ascii_case(wanted));
        self.at += usize::from(found);
        found
    }

    /// Several words, or nothing.
    fn phrase(&mut self, wanted: &str) -> bool {
        let start = self.at;
        let found = wanted.split(' ').all(|w| self.word(w));
        if !found {
            self.at = start;
        }
        found
    }

    fn one_of(&mut self, phrases: &[&str]) -> bool {
        phrases.iter().any(|p| self.phrase(p))
    }

    fn sign(&mut self, wanted: &str) -> bool {
        let found = matches!(self.peek(), Some(Token::Sign(s)) if *s == wanted);
        self.at += usize::from(found);
        found
    }

    fn expect(&mut self, phrases: &[&str]) -> Parsed<()> {
        if self.one_of(phrases) {
            Ok(())
        } else {
            Err(format!("expected \"{}\"{}", phrases[0], self.before()))
        }
    }

    fn before(&self) -> String {
        match self.peek() {
            None => " at the end of the line".into(),
            Some(_) => format!(" before {}", self.rest()),
        }
    }

    /// What is left, for error messages.
    fn rest(&self) -> String {
        let mut out = String::from("\"");
        for (i, token) in self.tokens[self.at..].iter().take(6).enumerate() {
            if i > 0 && *token != Token::Sign("'s") {
                out.push(' ');
            }
            match token {
                Token::Word(w) => out.push_str(w),
                Token::Number(n) => out.push_str(&n.to_string()),
                Token::Text(t) => out.push_str(&format!("'{t}'")),
                Token::Var(v) => out.push_str(&format!("{{{v}}}")),
                Token::Sign(s) => out.push_str(s),
            }
        }
        out.push('"');
        out
    }

    fn end(&self) -> Parsed<()> {
        if self.done() {
            Ok(())
        } else {
            Err(format!("didn't understand {}", self.rest()))
        }
    }

    fn unit(&mut self) -> Option<f64> {
        let Some(Token::Word(word)) = self.peek() else {
            return None;
        };
        let seconds = time::unit(word)?;
        self.at += 1;
        Some(seconds)
    }

    fn fixed_span(&mut self) -> Parsed<f64> {
        let number = match self.peek() {
            Some(Token::Number(n)) => {
                self.at += 1;
                *n
            }
            // "every second"
            _ => 1.0,
        };
        let unit = self
            .unit()
            .ok_or("expected a time, such as 5 seconds".to_owned())?;
        Ok(number * unit)
    }

    fn name(&mut self, known: impl Fn(&str) -> bool) -> Option<String> {
        let words = self.tokens[self.at..].iter().map_while(|t| match t {
            Token::Word(w) => Some(w.as_str()),
            _ => None,
        });
        let (name, used) = names::longest(words, known)?;
        self.at += used;
        Some(name)
    }
}

fn any_name(name: &str) -> bool {
    names::is_item(name) || names::is_block(name) || names::is_entity(name)
}

/// What can be used at this point in the script.
#[derive(Default)]
struct Scope {
    functions: HashMap<String, data_parse::Takes>,
    /// The functions that were used so far.
    called: Vec<FunctionKey>,
    /// The script this is in, if it is another one.
    script: Option<String>,
    event: Option<Event>,
    in_function: bool,
    /// What each loop we are inside goes over, such as "block".
    loops: Vec<HashSet<String>>,
    /// How many brackets and the like we are inside.
    depth: usize,
    /// The sections we are inside; true for loops.
    sections: Vec<bool>,
    /// The types of the arguments, inside a command.
    command: Option<Vec<args::Type>>,
    /// How many brackets with an `input` we are inside.
    inputs: usize,
    /// Whether a `where` here belongs to the search around this value.
    held: bool,
    /// Between the `if` and `else` of a value.
    in_choice: bool,
    /// Before an `and` that isn't part of a length of time.
    in_range: bool,
    /// Attempts for this line so far.
    steps: usize,
}

impl Scope {
    fn announce_others(&mut self, others: &[(&str, Vec<Block>)], except: Option<&str>) {
        for (script, blocks) in others {
            if Some(*script) != except {
                let shared = blocks.iter().filter(|b| !data_parse::is_local(b));
                shared.for_each(|b| self.announce_other(b, script));
            }
        }
    }

    fn body<'b>(&mut self, blocks: impl IntoIterator<Item = &'b Block>) -> Parsed<Vec<Line>> {
        let mut lines = Vec::new();
        let mut needs_then: Option<&Block> = None;
        let then = |block: &Block| Err(block.error("this needs a then: below it"));
        for block in blocks {
            let is_then = block.starts_with("then");
            if let Some(before) = needs_then.take()
                && !is_then
            {
                return then(before);
            }
            if data_parse::several(block).is_some() {
                needs_then = Some(block);
            }
            // An `else` was already used up by its `if`, or has none.
            if is_then || block.starts_with("else") {
                self.else_branch(block, &mut lines)?;
                continue;
            }
            let kind = self.block(block)?;
            lines.push(Line {
                number: block.number,
                kind,
            });
        }
        match needs_then {
            Some(block) => then(block),
            None => Ok(lines),
        }
    }

    fn block(&mut self, block: &Block) -> Parsed<Statement> {
        self.steps = 0;
        let mut line = Phrase::new(&block.tokens);
        let line = &mut line;
        let error = |e: String| block.error(e);
        if let Some(statement) = self.data_block(block, line)? {
            return Ok(statement);
        }
        if let Some(statement) = self.as_bots(block, line)? {
            return Ok(statement);
        }
        if line.word("while") {
            let condition = self.cond(line).map_err(error)?;
            line.end().map_err(error)?;
            block.need_body()?;
            let body = self.in_loop(HashSet::new(), &block.children)?;
            return Ok(Statement::While(condition, body));
        }
        if line.word("loop") {
            let list = self.list(line).map_err(error)?;
            if line.word("times") {
                line.end().map_err(error)?;
                block.need_body()?;
                let labels = HashSet::from(["number".to_owned()]);
                let body = self.in_loop(labels, &block.children)?;
                return Ok(Statement::LoopTimes(list, body));
            }
            line.end().map_err(error)?;
            block.need_body()?;
            let body = self.in_loop(labels(&list), &block.children)?;
            return Ok(Statement::LoopList(list, body));
        }
        if block.opens {
            if let Some(statement) = self.implicit_if(block, line)? {
                return Ok(statement);
            }
            return Err(
                block.error("only events, functions, if, else, loop and while can end in :")
            );
        }
        self.statement(line).map_err(error)
    }

    fn statement(&mut self, line: &mut Phrase) -> Parsed<Statement> {
        let start = line.at;
        match self.effect(line) {
            Ok(Some(statement)) => {
                let statement = self.only_if(statement, line)?;
                line.end()?;
                return Ok(statement);
            }
            Ok(None) => {}
            Err(e) => return Err(e),
        }
        // A condition on its own line stops the trigger unless it holds.
        line.at = start;
        let condition = self
            .cond(line)
            .ok()
            .filter(|c| line.done() && !matches!(c, Cond::Truthy(_)));
        if let Some(condition) = condition {
            return Ok(Statement::Require(condition));
        }
        line.at = start;
        Err(format!("didn't understand {}", line.rest()))
    }

    fn effect(&mut self, line: &mut Phrase) -> Parsed<Option<Statement>> {
        use Statement as S;
        if let Some(ours) = self.act_effect(line)? {
            return Ok(Some(ours));
        }
        if let Some(Token::Word(word)) = line.peek()
            && line.tokens.get(line.at + 1) == Some(&Token::Sign("("))
            && self.functions.contains_key(&word.to_lowercase())
        {
            return Ok(Some(S::Call(self.expr(line)?)));
        }
        if let Some(statement) = self.make(line)? {
            return Ok(Some(statement));
        }
        if let Some(statement) = self.data_effect(line)? {
            return Ok(Some(statement));
        }
        if let Some(statement) = self.move_effect(line)? {
            return Ok(Some(statement));
        }
        let Some(verb) = line.any_word() else {
            return Ok(None);
        };
        let statement = match verb.to_lowercase().as_str() {
            "set" => {
                let var = self.var(line)?;
                line.expect(&["to"])?;
                let value = self.list(line)?;
                S::Set(var, value)
            }
            "add" => {
                let value = self.list(line)?;
                line.expect(&["to"])?;
                S::Add(value, self.var(line)?)
            }
            "remove" => {
                let value = self.list(line)?;
                line.expect(&["from"])?;
                S::Remove(value, self.var(line)?)
            }
            "say" | "chat" | "send" | "message" | "whisper" | "tell" | "broadcast" => {
                let text = self.expr(line)?;
                if line.word("to") {
                    S::Whisper(text, self.expr(line)?)
                } else {
                    S::Say(text)
                }
            }
            "run" | "execute" | "make" => {
                line.one_of(&["bot execute command", "bot execute"]);
                line.one_of(&["the command", "command"]);
                match self.expr(line)? {
                    Expr::Text(mut parts) => {
                        // The / is easy to forget.
                        if !matches!(parts.first(), Some(Part::Fixed(t)) if t.starts_with('/')) {
                            parts.insert(0, Part::Fixed("/".into()));
                        }
                        S::Say(Expr::Text(parts))
                    }
                    _ => return Err("write the command between quotes".into()),
                }
            }
            "print" | "log" => S::Print(self.list(line)?),
            "wait" => {
                if line.one_of(&["until", "for"]) && is_word(line, -1, "until") {
                    let condition = self.cond(line)?;
                    let limit = line
                        .one_of(&["for up to", "for at most"])
                        .then(|| self.expr(line))
                        .transpose()?;
                    S::WaitUntil(condition, limit)
                } else {
                    let time = self.expr(line)?;
                    if matches!(time, Expr::Const(Value::Number(_))) {
                        return Err("say how long, such as wait 5 seconds".into());
                    }
                    S::Wait(time)
                }
            }
            "stop" => {
                if line.one_of(&["moving", "walking", "following", "digging", "mining"]) {
                    S::StopMoving
                } else if line.one_of(&["script", "the script", "this script"]) {
                    S::StopScript
                } else {
                    line.one_of(&["trigger", "the trigger"]);
                    S::Stop
                }
            }
            "exit" => {
                line.one_of(&["trigger", "the trigger"]);
                S::Stop
            }
            "return" => {
                if !self.in_function {
                    return Err("return only works inside a function".into());
                }
                S::Return((!line.done()).then(|| self.list(line)).transpose()?)
            }
            "go" | "walk" | "move" | "run-to" => {
                line.expect(&["to", "towards"])?;
                let target = self.place(line)?;
                let (mut range, mut dig, mut limit) = (None, false, None);
                loop {
                    if line.one_of(&["stopping", "and stop"]) {
                        range = Some(self.expr(line)?);
                        line.one_of(&["blocks", "block"]);
                        line.expect(&["away", "from it"])?;
                    } else if line.one_of(&["digging through blocks", "and dig", "digging"]) {
                        dig = true;
                    } else if line.one_of(&["for up to", "for at most"]) {
                        limit = Some(self.expr(line)?);
                    } else {
                        break;
                    }
                }
                S::GoTo {
                    target,
                    range,
                    dig,
                    limit,
                }
            }
            "follow" => {
                let target = self.expr(line)?;
                let (mut distance, mut time) = (None, None);
                loop {
                    if line.one_of(&["staying", "from"]) {
                        distance = Some(self.expr(line)?);
                        line.one_of(&["blocks", "block"]);
                        line.expect(&["away"])?;
                    } else if line.word("for") {
                        time = Some(self.expr(line)?);
                    } else {
                        break;
                    }
                }
                S::Follow {
                    target,
                    distance,
                    time,
                }
            }
            "jump" => S::Jump,
            "look" | "face" => {
                line.one_of(&["at", "towards"]);
                S::LookAt(self.place(line)?)
            }
            "mine" | "break" | "dig" => S::Mine(self.place(line)?),
            "use" | "click" | "right-click" | "interact" => {
                line.one_of(&["on", "with"]);
                if line.one_of(&["held item", "the held item", "item in hand"]) {
                    S::UseHeld
                } else {
                    S::Use(self.place(line)?)
                }
            }
            "right" => {
                line.expect(&["click on", "click"])?;
                S::Use(self.place(line)?)
            }
            "attack" | "hit" => S::Attack(self.expr(line)?),
            "pick" | "collect" => {
                line.word("up");
                line.expect(&[
                    "items",
                    "all dropped items",
                    "dropped items",
                    "all items",
                    "nearby items",
                ])?;
                let range = line.word("within").then(|| self.blocks(line)).transpose()?;
                S::Collect(range)
            }
            "hold" | "equip" => S::Hold(self.expr(line)?),
            "eat" | "drink" => S::Eat(self.expr(line)?),
            "drop" | "throw" => S::Drop(self.amount(line)?),
            "open" => S::Open(self.place(line)?),
            "close" => {
                line.one_of(&["the", "chest"]);
                line.word("chest");
                S::CloseChest
            }
            "take" => {
                let what = self.amount(line)?;
                line.expect(&[
                    "from chest",
                    "from the chest",
                    "from it",
                    "out of the chest",
                ])?;
                S::Take(what)
            }
            "put" | "store" => {
                let what = self.amount(line)?;
                line.expect(&[
                    "in chest",
                    "in the chest",
                    "into the chest",
                    "in it",
                    "into it",
                ])?;
                S::Put(what)
            }
            "buy" => {
                let what = self.amount(line)?;
                if matches!(what, Amount::Everything) {
                    return Err("say what to buy".into());
                }
                line.expect(&["from"])?;
                let from = self.expr(line)?;
                let max_price = line
                    .one_of(&["for at most", "for up to"])
                    .then(|| self.expr(line))
                    .transpose()?;
                line.one_of(&["each", "per trade"]);
                S::Buy {
                    what,
                    from,
                    max_price,
                }
            }
            "sell" => {
                let what = self.amount(line)?;
                if matches!(what, Amount::Everything) {
                    return Err("say what to sell".into());
                }
                line.expect(&["to"])?;
                S::Sell {
                    what,
                    to: self.expr(line)?,
                }
            }
            _ => return Ok(None),
        };
        Ok(Some(statement))
    }

    fn need_loop(&self) -> Parsed<()> {
        if self.loops.is_empty() {
            Err("this only works inside a loop".into())
        } else {
            Ok(())
        }
    }

    fn amount(&mut self, line: &mut Phrase) -> Parsed<Amount> {
        if line.word("everything") {
            return Ok(Amount::Everything);
        }
        if line.one_of(&["all of the", "all the", "all"]) {
            return Ok(Amount::AllOf(self.expr(line)?));
        }
        line.word("up");
        line.word("to");
        let what = self.expr(line)?;
        // 5 of {_item}
        if line.word("of") {
            return Ok(Amount::Some(data_parse::items_of(what, self.expr(line)?)));
        }
        Ok(Amount::Some(what))
    }

    fn blocks(&mut self, line: &mut Phrase) -> Parsed<Expr> {
        let number = self.sum(line)?;
        line.one_of(&["blocks", "block", "meters"]);
        Ok(number)
    }

    fn var(&mut self, line: &mut Phrase) -> Parsed<VarRef> {
        let Some(Token::Var(name)) = line.peek() else {
            return Err(format!("expected a {{variable}}{}", line.before()));
        };
        line.at += 1;
        self.var_ref(name)
    }

    fn var_ref(&mut self, name: &str) -> Parsed<VarRef> {
        let name = name.trim();
        let (local, name) = match name.strip_prefix('_') {
            Some(rest) => (true, rest),
            None => (false, name),
        };
        let (name, list) = match name.strip_suffix("::*") {
            Some(name) => (name.trim(), true),
            None => (name.trim(), false),
        };
        // Only what is outside of percent signs.
        let fixed = split_percent(name);
        let fixed: Vec<&str> = fixed.into_iter().step_by(2).collect();
        if name.is_empty()
            || name.starts_with("::")
            || name.ends_with("::")
            || fixed.iter().any(|p| p.contains("::::"))
        {
            return Err(format!("{{{name}}} is missing part of its name"));
        }
        if fixed.iter().any(|p| p.contains('*')) {
            return Err("a * only works at the end of a name, as in {names::*}".into());
        }
        let name = self.text(name)?;
        Ok(VarRef { local, name, list })
    }

    /// Splits a text at its `%...%`.
    fn text(&mut self, text: &str) -> Parsed<Vec<Part>> {
        let mut parts = Vec::new();
        let pieces = split_percent(text);
        if pieces.len().is_multiple_of(2) {
            return Err("there is a single %. Write %% for a percent sign".into());
        }
        for (i, piece) in pieces.into_iter().enumerate() {
            if i % 2 == 0 {
                if !piece.is_empty() {
                    parts.push(Part::Fixed(piece.to_owned()));
                }
            } else if piece.is_empty() {
                parts.push(Part::Fixed("%".into()));
            } else {
                let tokens = tokens(piece)?;
                let mut line = Phrase::new(&tokens);
                let value = self.list(&mut line)?;
                line.end()?;
                parts.push(Part::Expr(value));
            }
        }
        Ok(parts)
    }

    /// Somewhere: `10, 64, -5` or anything that has a place.
    fn place(&mut self, line: &mut Phrase) -> Parsed<Expr> {
        if let Some(place) = self.relative_place(line) {
            return Ok(place);
        }
        let start = line.at;
        let mut axes = Vec::new();
        for i in 0..3 {
            if i > 0 {
                line.sign(",");
            }
            let minus = line.sign("-");
            match line.peek() {
                Some(Token::Number(n)) => {
                    line.at += 1;
                    axes.push(Expr::Const(Value::Number(if minus { -n } else { *n })));
                }
                _ => break,
            }
        }
        if let Ok(axes) = <[Expr; 3]>::try_from(axes) {
            return Ok(Expr::Place(Box::new(axes)));
        }
        line.at = start;
        self.expr(line)
    }

    /// One value, or several like `1, 2 and 3`.
    fn list(&mut self, line: &mut Phrase) -> Parsed<Expr> {
        let first = self.expr(line)?;
        let mut items = vec![first];
        while line.sign(",") || line.word("and") {
            line.word("and");
            items.push(self.expr(line)?);
        }
        Ok(if items.len() == 1 {
            items.remove(0)
        } else {
            Expr::Many(items)
        })
    }

    fn expr(&mut self, line: &mut Phrase) -> Parsed<Expr> {
        let value = self.sum(line)?;
        self.data_tail(value, line)
    }

    fn sum(&mut self, line: &mut Phrase) -> Parsed<Expr> {
        let mut left = self.product(line)?;
        loop {
            let op = if line.sign("+") {
                '+'
            } else if line.sign("-") {
                '-'
            } else {
                return Ok(left);
            };
            left = Expr::Math(Box::new(left), op, Box::new(self.product(line)?));
        }
    }

    fn product(&mut self, line: &mut Phrase) -> Parsed<Expr> {
        let mut left = self.power(line)?;
        loop {
            let op = if line.sign("*") {
                '*'
            } else if line.sign("/") {
                '/'
            } else {
                return Ok(left);
            };
            left = Expr::Math(Box::new(left), op, Box::new(self.power(line)?));
        }
    }

    fn power(&mut self, line: &mut Phrase) -> Parsed<Expr> {
        // Everything that nests comes through here.
        self.depth += 1;
        let result = if self.depth > TOO_DEEP {
            Err("this line is too complicated. Split it up using {variables}".into())
        } else {
            self.power_inner(line)
        };
        self.depth -= 1;
        result
    }

    fn power_inner(&mut self, line: &mut Phrase) -> Parsed<Expr> {
        if line.sign("-") {
            let value = self.power(line)?;
            return Ok(match value {
                Expr::Const(Value::Number(n)) => Expr::Const(Value::Number(-n)),
                other => Expr::Math(
                    Box::new(Expr::Const(Value::Number(0.0))),
                    '-',
                    Box::new(other),
                ),
            });
        }
        let base = self.owned(line)?;
        if line.sign("^") {
            return Ok(Expr::Math(Box::new(base), '^', Box::new(self.power(line)?)));
        }
        Ok(base)
    }

    /// A value with any `'s health` and units after it.
    fn owned(&mut self, line: &mut Phrase) -> Parsed<Expr> {
        let mut value = self.primary(line)?;
        loop {
            value = self.offset_after(value, line)?;
            let (next, more) = self.data_suffix(value, line)?;
            value = next;
            if more {
                continue;
            }
            if !self.held && near_syntax::ending_follows(line, 0) && near_syntax::can_filter(&value)
            {
                value = self.ending(value, line)?;
            } else if line.sign("'s") {
                value = match self.world_owned(value, line) {
                    Ok(found) => {
                        value = found;
                        continue;
                    }
                    Err(value) => value,
                };
                let prop =
                    prop(line).ok_or_else(|| format!("didn't understand {}", line.rest()))?;
                value = Expr::Prop(prop, Box::new(value));
            } else if data_parse::is_count(&value) {
                if let Some(unit) = line.unit() {
                    value = self.more_time(value, unit, line);
                } else if let Some(name) = line.name(names::is_item) {
                    value = Expr::Items(Box::new(value), name);
                } else {
                    return Ok(value);
                }
            } else {
                return Ok(value);
            }
        }
    }

    fn primary(&mut self, line: &mut Phrase) -> Parsed<Expr> {
        let Some(token) = line.peek() else {
            return Err("this line ends too soon".into());
        };
        if let Some(value) = self.data_primary(line)? {
            return Ok(value);
        }
        match token {
            Token::Number(n) => {
                if let Some(found) = self.near(line)? {
                    return Ok(found);
                }
                line.at += 1;
                return Ok(Expr::Const(Value::Number(*n)));
            }
            Token::Text(text) => {
                line.at += 1;
                return Ok(Expr::Text(self.text(text)?));
            }
            Token::Var(name) => {
                line.at += 1;
                return Ok(Expr::Var(self.var_ref(name)?));
            }
            Token::Sign("(") => {
                line.at += 1;
                let held = std::mem::take(&mut self.held);
                let value = self.list(line);
                self.held = held;
                let value = value?;
                if !line.sign(")") {
                    return Err(format!("a ( is missing its ){}", line.before()));
                }
                return Ok(value);
            }
            Token::Sign("~") => {
                return self
                    .relative_place(line)
                    .ok_or("write relative places like ~ ~1 ~".into());
            }
            Token::Sign(_) => return Err(format!("didn't expect {}", line.rest())),
            Token::Word(word) => {
                let slot = word.eq_ignore_ascii_case("slot") && !self.is_function("slot");
                if line.tokens.get(line.at + 1) == Some(&Token::Sign("(")) && !slot {
                    let name = word.to_lowercase();
                    if !self.is_function(&name) {
                        // As in `sorted (3, 1 and 2)`.
                        let value = self.phrase(line);
                        return value.map_err(|_| format!("there is no function called {name}"));
                    }
                    line.at += 2;
                    return self.call(&name, line);
                }
                if let Some(rest) = word.to_lowercase().strip_prefix("loop-") {
                    line.at += 1;
                    return self.loop_value(rest);
                }
            }
        }
        line.one_of(&["the", "a", "an"]);
        self.phrase(line)
    }

    fn phrase(&mut self, line: &mut Phrase) -> Parsed<Expr> {
        let boxed = Box::new;
        if let Some(bots) = self.team_expr(line)? {
            return Ok(bots);
        }
        if let Some(ours) = self.act_expr(line)? {
            return Ok(ours);
        }
        if let Some(value) = self.data_phrase(line)? {
            return Ok(value);
        }
        if let Some(found) = self.world_phrase(line)? {
            return Ok(found);
        }
        for (word, value) in [("true", true), ("false", false)] {
            if line.word(word) {
                return Ok(Expr::Const(Value::Bool(value)));
            }
        }
        if line.word("bot") {
            return Ok(Expr::Bot);
        }
        if let Some(found) = self.near(line)? {
            return Ok(found);
        }
        if line.one_of(&["nearest", "closest"]) {
            let what = self.find(line)?;
            let range = self.within(line)?;
            return Ok(Expr::Nearest(what, range));
        }
        if line.word("all") {
            line.word("the");
            if line.one_of(&["items in chest", "items in the chest"]) {
                return Ok(Expr::ChestItems);
            }
            let what = self.find(line)?;
            let range = self.within(line)?;
            return Ok(Expr::All(what, range));
        }
        if line.one_of(&["items in chest", "items in the chest"]) {
            return Ok(Expr::ChestItems);
        }
        if line.one_of(&["failure reason", "reason"]) {
            return Ok(Expr::FailureReason);
        }
        if line.one_of(&["block at", "block"]) {
            for (words, height) in [(["above", "over"], 1.0), (["below", "under"], -1.0)] {
                if line.one_of(&words) {
                    let place = self.place(line)?;
                    return Ok(Expr::BlockAt(boxed(Expr::Above(boxed(place), height))));
                }
            }
            if !is_word(line, -1, "at") {
                return Err("write block at, block above or block below".into());
            }
            return Ok(Expr::BlockAt(boxed(self.place(line)?)));
        }
        if line.one_of(&["distance between", "distance from", "distance to"]) {
            if is_word(line, -1, "to") {
                return Ok(Expr::Distance(boxed(Expr::Bot), boxed(self.expr(line)?)));
            }
            let a = self.expr(line)?;
            line.expect(&["and", "to"])?;
            return Ok(Expr::Distance(boxed(a), boxed(self.expr(line)?)));
        }
        if line.word("random") {
            if line.one_of(&["element of", "element from", "element out of"]) {
                return Ok(Expr::RandomOf(boxed(self.list(line)?)));
            }
            let whole = line.one_of(&["integer", "whole number"]);
            if !whole {
                line.expect(&["number"])?;
            }
            line.expect(&["between", "from"])?;
            let low = self.expr(line)?;
            line.expect(&["and", "to"])?;
            return Ok(Expr::Random(boxed(low), boxed(self.expr(line)?), whole));
        }
        if line.one_of(&["size of", "amount of", "number of"]) {
            line.word("the");
            if let Some(Token::Var(name)) = line.peek()
                && name.trim_end().ends_with("::*")
                && !near_syntax::ending_follows(line, 1)
            {
                return Ok(Expr::Size(boxed(Expr::Var(self.var(line)?))));
            }
            if matches!(line.peek(), Some(Token::Word(w)) if w.eq_ignore_ascii_case("all")) {
                return Ok(Expr::Size(boxed(self.expr(line)?)));
            }
            let item = self.owned(line)?;
            if data_parse::is_many(&item) {
                return Ok(Expr::Size(boxed(item)));
            }
            if line.one_of(&["in chest", "in the chest"]) {
                return Ok(Expr::CountInChest(boxed(item)));
            }
            if line.word("in") {
                line.one_of(&["the", "bot"]);
                line.word("bot");
                line.sign("'s");
                line.expect(&["inventory"])?;
                return Ok(Expr::CountCarried(boxed(item)));
            }
            if matches!(item, Expr::Const(Value::Kind(_))) {
                return Ok(Expr::CountCarried(boxed(item)));
            }
            return Ok(Expr::Prop(Prop::Amount, boxed(item)));
        }
        if line.word("trades") {
            line.expect(&["of", "from"])?;
            return Ok(Expr::Trades(boxed(self.owned(line)?)));
        }
        if line.one_of(&["player named", "player called"]) {
            return Ok(Expr::Player(boxed(self.owned(line)?)));
        }
        if let Some(value) = self.event_value(line)? {
            return Ok(value);
        }
        // `health of bot`, as well as `bot's health`.
        let start = line.at;
        if let Some(prop) = prop(line) {
            if line.word("of") {
                return Ok(Expr::Prop(prop, boxed(self.owned(line)?)));
            }
            line.at = start;
        }
        if let Some(name) = line.name(any_name) {
            return Ok(Expr::Const(Value::Kind(name)));
        }
        Err(format!("didn't understand {}", line.rest()))
    }

    fn event_value(&mut self, line: &mut Phrase) -> Parsed<Option<Expr>> {
        if is_word(line, 0, "damage") && is_word(line, 1, "value") {
            return Ok(None); // Of an item.
        }
        if let Some(ours) = self.act_event_value(line)? {
            return Ok(Some(ours));
        }
        let start = line.at;
        let (value, events, name): (_, &[Event], _) = if line.one_of(&["message", "event-message"])
        {
            (
                EventValue::Message,
                &[Event::Chat, Event::Console],
                "message",
            )
        } else if line.one_of(&["player", "event-player", "sender"]) {
            (
                EventValue::Player,
                &[Event::Chat, Event::PlayerJoin, Event::PlayerQuit],
                "player",
            )
        } else if line.one_of(&["damage", "event-damage"]) {
            (EventValue::Damage, &[Event::Damage], "damage")
        } else if line.word("event-world") {
            // Every event has this one, but a function isn't an event.
            if self.event.is_some() {
                return Ok(Some(Expr::EventValue(EventValue::World)));
            }
            return Err("event-world only works inside an event. Use bot's world".into());
        } else {
            return Ok(None);
        };
        if self.event.is_some_and(|e| events.contains(&e)) {
            return Ok(Some(Expr::EventValue(value)));
        }
        line.at = start;
        Err(match value {
            EventValue::Message => {
                "there is only a message inside on chat and on console message".into()
            }
            EventValue::Damage => "there is only damage inside on damage".into(),
            EventValue::World => unreachable!("handled above"),
            EventValue::Player => format!(
                "there is only a {name} inside on chat, on join and on quit. \
                 Elsewhere, write nearest player or player named \"Steve\""
            ),
        })
    }

    fn within(&mut self, line: &mut Phrase) -> Parsed<Option<Box<Expr>>> {
        if !line.one_of(&["within", "in radius"]) {
            return Ok(None);
        }
        line.one_of(&["a radius of", "radius"]);
        Ok(Some(Box::new(self.blocks(line)?)))
    }

    /// What `nearest` and `all` look for.
    fn find(&mut self, line: &mut Phrase) -> Parsed<Find> {
        if line.word("dropped") {
            if line.one_of(&["items", "item"]) {
                return Ok(Find::Dropped(None));
            }
            let name = line
                .name(names::is_item)
                .ok_or_else(|| format!("there is no item called {}", line.rest()))?;
            return Ok(Find::Dropped(Some(name)));
        }
        if line.one_of(&["monsters", "monster", "hostile mobs", "hostile mob"]) {
            return Ok(Find::Monster);
        }
        if line.one_of(&["entities", "entity", "mobs", "mob"]) {
            return Ok(Find::Entity(None));
        }
        if line.one_of(&["players", "player"]) {
            return Ok(Find::Entity(Some("player".into())));
        }
        if line.one_of(&["villagers", "villager"]) {
            return Ok(Find::Villager(None));
        }
        let start = line.at;
        if let Some(job) = line.name(names::is_profession) {
            if job != "none" {
                line.one_of(&["villagers", "villager"]);
                return Ok(Find::Villager(Some(job)));
            }
            line.at = start;
        }
        if matches!(line.peek(), Some(Token::Text(_) | Token::Var(_))) {
            return Ok(Find::Named(Box::new(self.primary(line)?)));
        }
        if let Some(name) = line.name(|n| names::is_block(n) || names::is_entity(n)) {
            return Ok(if names::is_block(&name) {
                Find::Block(name)
            } else {
                Find::Entity(Some(name))
            });
        }
        Err(format!("there is no block or mob called {}", line.rest()))
    }

    fn cond(&mut self, line: &mut Phrase) -> Parsed<Cond> {
        let mut left = self.cond_and(line)?;
        while line.word("or") {
            left = Cond::Or(Box::new(left), Box::new(self.cond_and(line)?));
        }
        Ok(left)
    }

    fn cond_and(&mut self, line: &mut Phrase) -> Parsed<Cond> {
        let mut left = self.cond_one(line)?;
        while line.word("and") {
            left = Cond::And(Box::new(left), Box::new(self.cond_one(line)?));
        }
        Ok(left)
    }

    fn cond_one(&mut self, line: &mut Phrase) -> Parsed<Cond> {
        self.depth += 1;
        self.steps += 1;
        let result = if self.depth > TOO_DEEP || self.steps > TOO_MANY_STEPS {
            Err("this condition is too complicated".into())
        } else {
            self.cond_one_inner(line)
        };
        self.depth -= 1;
        result
    }

    fn cond_one_inner(&mut self, line: &mut Phrase) -> Parsed<Cond> {
        if line.word("not") {
            return Ok(Cond::Not(Box::new(self.cond_one(line)?)));
        }
        if let Some(cond) = self.sky_cond(line) {
            return Ok(cond);
        }
        if line.one_of(&["it worked", "that worked"]) {
            return Ok(Cond::Worked);
        }
        if line.one_of(&[
            "it failed",
            "that failed",
            "it didn't work",
            "that didn't work",
        ]) {
            return Ok(Cond::Not(Box::new(Cond::Worked)));
        }
        if line.word("chance") {
            line.expect(&["of"])?;
            let chance = self.expr(line)?;
            if !line.sign("%") {
                return Err("write the chance like 50%".into());
            }
            return Ok(Cond::Chance(chance));
        }
        if let Some(found) = self.near_cond(line)? {
            return Ok(found);
        }
        // A bracket may hold a condition or a value; only trying tells.
        let start = line.at;
        if line.sign("(") {
            // After `(1 and 2)` a comparison shows that it was a list.
            if let Ok(inside) = self.cond(line)
                && line.sign(")")
                && !matches!(inside, Cond::Truthy(_))
                && !starts_comparison(line)
            {
                return Ok(inside);
            }
            line.at = start;
        }
        let left = self.expr(line)?;
        self.comparison(left, line)
    }

    fn comparison(&mut self, left: Expr, line: &mut Phrase) -> Parsed<Cond> {
        let left = match self.data_comparison(left, line)? {
            Ok(condition) => return Ok(condition),
            Err(left) => left,
        };
        let left = match self.world_comparison(left, line)? {
            Ok(cond) => return Ok(cond),
            Err(left) => left,
        };
        let not = |negate: bool, c: Cond| if negate { Cond::Not(Box::new(c)) } else { c };
        for (phrases, negate) in [
            (
                ["doesn't contain", "does not contain", "don't contain"],
                true,
            ),
            (["contains", "contain", "does contain"], false),
        ] {
            if line.one_of(&phrases) {
                let right = self.expr(line)?;
                return Ok(not(negate, Cond::Contains(left, right)));
            }
        }
        for (phrases, negate) in [
            (["doesn't exist", "does not exist"], true),
            (["exists", "exist"], false),
        ] {
            if line.one_of(&phrases) {
                return Ok(not(negate, Cond::IsSet(left)));
            }
        }
        for (phrases, negate) in [
            (["doesn't have", "does not have", "has no"], true),
            (["has", "have", "does have"], false),
        ] {
            if line.one_of(&phrases) {
                if !matches!(left, Expr::Bot) {
                    return Err("only bot can have things here".into());
                }
                if let Some(ours) = self.act_has(line)? {
                    return Ok(not(negate, ours));
                }
                if line.one_of(&["room", "space", "any room", "any space"]) {
                    return Ok(not(negate, Cond::HasRoom));
                }
                line.one_of(&["at least", "any"]);
                return Ok(not(negate, Cond::Has(self.expr(line)?)));
            }
        }
        for (sign, compare, negate) in [
            ("!=", Compare::Is, true),
            ("<=", Compare::AtMost, false),
            (">=", Compare::AtLeast, false),
            ("=", Compare::Is, false),
            ("<", Compare::Less, false),
            (">", Compare::Greater, false),
        ] {
            if line.sign(sign) {
                return Ok(not(negate, self.compared(left, compare, line)?));
            }
        }
        let negate = if line.one_of(&["is not", "are not", "isn't", "aren't"]) {
            true
        } else if line.one_of(&["is", "are"]) {
            false
        } else {
            return Ok(Cond::Truthy(left));
        };
        let left = match self.near_comparison(left, line)? {
            Ok(found) => return Ok(not(negate, found)),
            Err(left) => left,
        };
        let left = match self.act_is(left, line)? {
            Ok(ours) => return Ok(not(negate, ours)),
            Err(left) => left,
        };
        if line.word("set") {
            return Ok(not(negate, Cond::IsSet(left)));
        }
        if line.word("alive") {
            return Ok(not(negate, Cond::Alive(left)));
        }
        if line.word("dead") {
            return Ok(not(!negate, Cond::Alive(left)));
        }
        if line.word("empty") {
            return Ok(not(!negate, Cond::IsSet(left)));
        }
        if line.word("within") {
            let range = self.blocks(line)?;
            let of = if line.one_of(&["of", "from", "around"]) {
                self.place(line)?
            } else {
                Expr::Bot
            };
            return Ok(not(negate, Cond::Within(left, range, of)));
        }
        let mut compare = Compare::Is;
        for (phrases, kind) in [
            (
                &[
                    "greater than or equal to",
                    "more than or equal to",
                    "at least",
                ],
                Compare::AtLeast,
            ),
            (
                &[
                    "less than or equal to",
                    "smaller than or equal to",
                    "at most",
                ],
                Compare::AtMost,
            ),
            (&["greater than", "more than", "above"], Compare::Greater),
            (&["less than", "smaller than", "below"], Compare::Less),
        ] {
            if line.one_of(phrases) {
                compare = kind;
                break;
            }
        }
        line.one_of(&["equal to", "one of"]);
        Ok(not(negate, self.compared(left, compare, line)?))
    }

    /// The right side, which may offer choices: `is "yes" or "ok"`.
    fn compared(&mut self, left: Expr, compare: Compare, line: &mut Phrase) -> Parsed<Cond> {
        let mut choices = vec![self.right_side(&left, line)?];
        loop {
            let start = line.at;
            if !(line.word("or") || line.sign(",")) {
                break;
            }
            line.word("or");
            // In `x is 1 or y is 2` the `or` starts a new condition instead.
            match self.right_side(&left, line) {
                Ok(choice) if !starts_comparison(line) => choices.push(choice),
                _ => {
                    line.at = start;
                    break;
                }
            }
        }
        Ok(Cond::Compare(left, compare, choices))
    }
}

fn starts_comparison(line: &Phrase) -> bool {
    match line.peek() {
        Some(Token::Word(w)) => [
            "is", "are", "isn't", "aren't", "has", "have", "contains", "contain", "does",
            "doesn't", "don't", "exists", "exist", "start", "starts", "end", "ends", "was", "were",
        ]
        .contains(&w.to_lowercase().as_str()),
        Some(Token::Sign(s)) => ["=", "!=", "<", ">", "<=", ">="].contains(s),
        _ => false,
    }
}

/// Whether the word at an offset from here is this one.
fn is_word(line: &Phrase, offset: isize, wanted: &str) -> bool {
    line.at
        .checked_add_signed(offset)
        .and_then(|i| line.tokens.get(i))
        .is_some_and(|t| matches!(t, Token::Word(w) if w.eq_ignore_ascii_case(wanted)))
}

fn prop(line: &mut Phrase) -> Option<Prop> {
    if let Some(ours) = act_syntax::prop(line) {
        return Some(ours);
    }
    const PROPS: &[(&[&str], Prop)] = &[
        (&["health"], Prop::Health),
        (&["food level", "food", "hunger"], Prop::Food),
        (&["level"], Prop::Level),
        (&["position", "location"], Prop::Position),
        (&["x-coordinate", "x"], Prop::X),
        (&["y-coordinate", "y"], Prop::Y),
        (&["z-coordinate", "z"], Prop::Z),
        (&["name"], Prop::Name),
        (&["world"], Prop::World),
        (&["type", "kind"], Prop::Type),
        (&["amount", "count"], Prop::Amount),
        (&["profession", "job"], Prop::Profession),
        (&["inventory"], Prop::Inventory),
        (&["held item", "tool"], Prop::HeldItem),
        (&["result"], Prop::Result),
        (&["price", "cost"], Prop::Price),
        (&["trades left", "stock"], Prop::Left),
        (
            &[
                "length",
                "character count",
                "amount of characters",
                "number of characters",
            ],
            Prop::Length,
        ),
        (&["lowercase"], Prop::Lowercase),
        (&["uppercase"], Prop::Uppercase),
    ];
    PROPS
        .iter()
        .find(|(words, _)| line.one_of(words))
        .map(|(_, prop)| *prop)
}

/// The names a loop's value goes by, so `loop-block` works.
fn labels(list: &Expr) -> HashSet<String> {
    let words: Vec<&str> = match list {
        Expr::All(find, _) => match find {
            Find::Block(name) => vec!["block", name],
            Find::Entity(Some(name)) => vec!["entity", name],
            Find::Entity(None) => vec!["entity", "mob"],
            Find::Monster => vec!["entity", "mob", "monster"],
            Find::Villager(_) => vec!["entity", "villager"],
            Find::Dropped(_) => vec!["entity", "item"],
            Find::Named(_) => vec!["anything"],
        },
        Expr::ChestItems | Expr::Prop(Prop::Inventory, _) => vec!["item"],
        Expr::Trades(_) => vec!["trade"],
        Expr::Near(near) => return near_syntax::labels(near),
        Expr::Team(_) => vec!["bot"],
        // Could hold anything, so any name will do.
        _ => vec!["anything"],
    };
    words
        .into_iter()
        .map(|w| w.trim_start_matches('#').replace('_', "-"))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(source: &str) -> Result<Program, String> {
        super::parse(source, &[])
    }

    fn error(source: &str) -> String {
        parse(source).expect_err(source)
    }

    #[test]
    fn everyday_lines_are_understood() {
        for line in [
            "go to 10, 64, -5",
            "go to 10 64 -5",
            "go to nearest oak log within 30 blocks",
            "go to {home} stopping 2 blocks away for up to 30 seconds",
            "walk to nearest player and dig",
            "follow \"Steve\" for 5 minutes",
            "follow nearest player staying 4 blocks away",
            "mine the nearest diamond ore",
            "break block below bot",
            "break the block at 1, 2, 3",
            "right click nearest lever",
            "attack the nearest zombie within 4 blocks",
            "collect items within 16 blocks",
            "pick up all dropped items",
            "drop 5 cobblestone",
            "drop all dirt",
            "drop everything",
            "eat cooked beef",
            "open nearest chest",
            "take 10 iron ingots from chest",
            "put all cobblestone in the chest",
            "close chest",
            "buy 5 bookshelves from nearest librarian for at most 10 emeralds each",
            "sell all wheat to nearest farmer",
            "say \"I have %amount of diamonds% diamonds, 100%% sure\"",
            "send \"hello\" to \"Steve\"",
            "run command \"/home\"",
            "wait 5 ticks",
            "wait {_n} seconds",
            "wait until bot's health is 20 for up to 1 minute",
            "set {homes::%bot's name%} to bot's position",
            "add 1 to {count}",
            "add \"a\", \"b\" and \"c\" to {list::*}",
            "remove 2 from {count}",
            "delete {list::*}",
            "set {_x} to a random integer between 1 and 10",
            "set {_x} to (1 + 2) * 3 - -4",
            "set {_x} to round(distance to nearest cow)",
            "bot has 5 diamonds",
            "stop script",
            "jump",
        ] {
            parse(line).unwrap_or_else(|e| panic!("{line}: {e}"));
        }
    }

    #[test]
    fn everyday_conditions_are_understood() {
        for cond in [
            "bot has at least 5 diamonds",
            "bot doesn't have bread",
            "bot has room",
            "bot is holding a diamond pickaxe",
            "{x} is set",
            "{x} is not set and {y} is 3",
            "{x} is 1 or 2 or {y} is 4",
            "{list::*} contains \"a\"",
            "bot's health is less than 10",
            "health of bot >= 10",
            "nearest zombie is within 5 blocks",
            "block at 1, 2, 3 is stone or dirt",
            "nearest player is alive",
            "nearest creeper within 5 exists",
            "chance of 50%",
            "it failed",
            "not (1 is 2 or 2 is 3)",
            "(1 + 2) is 3",
        ] {
            let source = format!("if {cond}:\n\tjump");
            parse(&source).unwrap_or_else(|e| panic!("{cond}: {e}"));
        }
    }

    #[test]
    fn mistakes_say_what_and_where() {
        for (source, expected) in [
            (
                "jump\nfly to moon",
                "Line 2: didn't understand \"fly to moon\"",
            ),
            (
                "mine nearest dimond ore",
                "Line 1: there is no block or mob called \"dimond ore\"",
            ),
            ("if 1 is 1:\njump", "Line 1: the lines that belong"),
            ("if 1 is 1\n\tjump", "Line 2: this line is indented more"),
            ("else:\n\tjump", "Line 1: this else doesn't follow an if"),
            ("on lunch:\n\tjump", "Line 1: there is no such event"),
            ("on chat:\n\tsay message\n   jump", "Line 3: this"),
            (
                "say message",
                "Line 1: there is only a message inside on chat",
            ),
            (
                "say loop-value",
                "Line 1: loop-value only works inside a loop",
            ),
            ("exit loop", "Line 1: this only works inside a loop"),
            ("wait 5", "Line 1: say how long"),
            ("say \"hi", "Line 1: a text is missing its closing"),
            ("nope(1)", "Line 1: "),
            (
                "set {x} to nope(1)",
                "Line 1: there is no function called nope",
            ),
            (
                "function f(a):\n\tjump\nf()",
                "Line 3: f takes 1 value, not 0",
            ),
            (
                "go to 1, 2, 3 quickly",
                "Line 1: didn't understand \"quickly\"",
            ),
            (
                "loop all chests:\n\tsay loop-zombie",
                "Line 2: no loop here goes over a zombie",
            ),
            ("say \"{@name}\"", "Line 1: there is no option called name"),
        ] {
            let got = error(source);
            assert!(got.starts_with(expected), "{source:?} gave {got:?}");
        }
    }

    #[test]
    fn deep_nesting_is_refused_not_a_crash() {
        let mut source = String::new();
        for i in 0..200 {
            source += &format!("{}if 1 is 1:\n", " ".repeat(i));
        }
        source += &format!("{}jump", " ".repeat(200));
        assert!(error(&source).contains("too deeply"));
        assert!(
            parse(&format!(
                "set {{x}} to {}1{}",
                "(".repeat(5000),
                ")".repeat(5000)
            ))
            .is_err()
        );
    }

    #[test]
    fn the_syntax_pages_only_show_scripts_that_work() {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../docs/syntax");
        let mut count = 0;
        for file in std::fs::read_dir(dir).unwrap() {
            let path = file.unwrap().path();
            let page = std::fs::read_to_string(&path)
                .unwrap()
                .replace("\r\n", "\n");
            for rest in page.split("```sk\n").skip(1) {
                let example = rest.split("```").next().unwrap();
                parse(example).unwrap_or_else(|e| panic!("{}: {e} in\n{example}", path.display()));
                count += 1;
            }
        }
        assert!(count > 100);
    }

    #[test]
    fn the_guide_only_shows_scripts_that_work() {
        let guide = include_str!("../../../docs/scripting.md");
        let blocks: Vec<&str> = guide
            .split("```sk\n")
            .skip(1)
            .map(|rest| rest.split("```").next().unwrap())
            .collect();
        assert!(blocks.len() > 5);
        for block in blocks {
            parse(block).unwrap_or_else(|e| panic!("{e} in\n{block}"));
        }
        let actions = guide.split("## Actions").nth(1).unwrap();
        let actions = actions.split("## Values").next().unwrap();
        let mut count = 0;
        for row in actions.lines().filter(|l| l.starts_with("| `")) {
            let column = row.split(" | ").next().unwrap();
            for line in column.split('`').skip(1).step_by(2) {
                parse(line).unwrap_or_else(|e| panic!("{line}: {e}"));
                count += 1;
            }
        }
        assert!(count > 30);
    }
}
