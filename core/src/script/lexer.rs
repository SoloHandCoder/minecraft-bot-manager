//! Splits lines into words, numbers, texts and variables.

#[derive(Clone, Debug, PartialEq)]
pub enum Token {
    Word(String),
    Number(f64),
    /// What is between the quotes, still containing any `%...%`.
    Text(String),
    /// What is between the curly brackets.
    Var(String),
    /// Signs, and the `'s` in "bot's".
    Sign(&'static str),
}

const SIGNS: &[&str] = &[
    "!=", "<=", ">=", "'s", "=", "<", ">", "+", "-", "*", "/", "^", "(", ")", ",", ":", "%", "[",
    "]", "~", "?",
];

pub fn tokens(line: &str) -> Result<Vec<Token>, String> {
    let mut out = Vec::new();
    let mut rest = line.trim_start();
    while let Some(c) = rest.chars().next() {
        if c == '#' {
            break;
        }
        let used = if c == '"' {
            let (text, used) = quoted(rest)?;
            out.push(Token::Text(text));
            used
        } else if c == '{' {
            let end = closing_bracket(rest).ok_or("a { is missing its }")?;
            out.push(Token::Var(rest[1..end].to_owned()));
            end + 1
        } else if c.is_ascii_digit() {
            let mut end = rest
                .find(|c: char| !c.is_ascii_digit())
                .unwrap_or(rest.len());
            let after = &rest[end..];
            if after.starts_with('.') && after[1..].starts_with(|c: char| c.is_ascii_digit()) {
                end += 1 + after[1..]
                    .find(|c: char| !c.is_ascii_digit())
                    .unwrap_or(after.len() - 1);
            }
            out.push(Token::Number(
                rest[..end].parse().map_err(|_| "that number is too long")?,
            ));
            end
        } else if c.is_alphabetic() || c == '_' {
            let mut end = 0;
            let mut chars = rest.char_indices().peekable();
            while let Some((i, c)) = chars.next() {
                let next = chars.peek().map(|(_, c)| *c);
                let part = c.is_alphanumeric()
                    || c == '_'
                    // loop-block, and isn't
                    || (c == '-' && next.is_some_and(char::is_alphanumeric))
                    || (c == '\'' && next == Some('t'));
                if !part {
                    break;
                }
                end = i + c.len_utf8();
            }
            out.push(Token::Word(rest[..end].to_owned()));
            end
        } else if let Some(sign) = SIGNS.iter().find(|s| rest.starts_with(**s)) {
            out.push(Token::Sign(sign));
            sign.len()
        } else {
            return Err(format!("didn't expect {c} here"));
        };
        rest = rest[used..].trim_start();
    }
    Ok(out)
}

/// Reads a text and how long it was. `""` inside it stands for one quote, and
/// quotes inside `%...%` belong to the expression there. So does the `%` of a
/// variable in it, as in `%{list::%player%}%`.
fn quoted(input: &str) -> Result<(String, usize), String> {
    let mut text = String::new();
    let mut percent = false;
    let mut depth = 0;
    let mut chars = input.char_indices().skip(1).peekable();
    while let Some((i, c)) = chars.next() {
        match c {
            '%' => {
                if depth == 0 {
                    percent = !percent;
                }
                text.push(c);
            }
            '{' | '}' if percent => {
                depth = nested(depth, c);
                text.push(c);
            }
            '"' if percent => text.push(c),
            '"' if chars.peek().is_some_and(|(_, c)| *c == '"') => {
                chars.next();
                text.push('"');
            }
            '"' => return Ok((text, i + 1)),
            _ => text.push(c),
        }
    }
    Err(if percent {
        "a text has a single %. Write %% for a percent sign".into()
    } else {
        "a text is missing its closing \"".into()
    })
}

/// How many brackets deep it is after `c`.
fn nested(depth: usize, c: char) -> usize {
    match c {
        '{' => depth + 1,
        '}' => depth.saturating_sub(1),
        _ => depth,
    }
}

/// Splits at each `%`, so that every second piece is an expression.
pub fn split_percent(text: &str) -> Vec<&str> {
    let mut pieces = Vec::new();
    let (mut start, mut depth) = (0, 0);
    for (i, c) in text.char_indices() {
        if c == '%' && depth == 0 {
            pieces.push(&text[start..i]);
            start = i + 1;
        } else if pieces.len() % 2 == 1 {
            depth = nested(depth, c);
        }
    }
    pieces.push(&text[start..]);
    pieces
}

fn closing_bracket(input: &str) -> Option<usize> {
    let mut depth = 0;
    for (i, c) in input.char_indices() {
        match c {
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    return Some(i);
                }
            }
            _ => {}
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_are_split() {
        use Token::*;
        assert_eq!(
            tokens(r#"if bot's x isn't -1.5: # note "x""#).unwrap(),
            [
                Word("if".into()),
                Word("bot".into()),
                Sign("'s"),
                Word("x".into()),
                Word("isn't".into()),
                Sign("-"),
                Number(1.5),
                Sign(":")
            ]
        );
        assert_eq!(
            tokens(r##"say "a ""b"" #1 %"in" + {x::%{y}%}%" loop-block"##).unwrap(),
            [
                Word("say".into()),
                Text(r##"a "b" #1 %"in" + {x::%{y}%}%"##.into()),
                Word("loop-block".into())
            ]
        );
        assert!(tokens(r#"say "oops"#).is_err());
        assert!(tokens("set {x to 1").is_err());
    }
}
