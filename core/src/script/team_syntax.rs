//! Reads `bot named "Miner"`, `as all bots:` and `make {bot} jump`.

use super::*;

impl Scope {
    pub(super) fn team_expr(&mut self, line: &mut Phrase) -> Parsed<Option<Expr>> {
        if line.word("event-bot") {
            if self.event.is_none() {
                return Err("event-bot only works inside an event. Use this bot".into());
            }
            return Ok(Some(Expr::Team(TeamExpr::Event)));
        }
        if line.one_of(&["this bot", "current bot"]) {
            return Ok(Some(Expr::Team(TeamExpr::Current)));
        }
        let all = [
            "all of the bots",
            "all the bots",
            "all bots",
            "every bot",
            "online bots",
        ];
        if line.one_of(&all) {
            return Ok(Some(Expr::Team(TeamExpr::All)));
        }
        if line.one_of(&[
            "bot named",
            "bot called",
            "bot with the name",
            "bot with name",
        ]) {
            let name = self.deeper(|s| s.primary(line))?;
            return Ok(Some(Expr::Team(TeamExpr::Named(Box::new(name)))));
        }
        Ok(None)
    }

    /// `make <bots> <effect>`. Other things start with `make` too.
    pub(super) fn make(&mut self, line: &mut Phrase) -> Parsed<Option<Statement>> {
        let start = line.at;
        if !line.word("make") {
            return Ok(None);
        }
        line.word("the");
        let bots = match line.peek() {
            Some(Token::Var(_)) => Some(self.primary(line)?),
            Some(Token::Word(w)) if w.to_lowercase().starts_with("loop-") => {
                Some(self.primary(line)?)
            }
            _ => self.team_expr(line)?,
        };
        let Some(bots) = bots else {
            line.at = start;
            return Ok(None);
        };
        let Some(effect) = self.deeper(|s| s.effect(line))? else {
            return Err(format!("didn't understand what to do in {}", line.rest()));
        };
        let effect = Box::new(effect);
        Ok(Some(Statement::Team(TeamStatement::Make(bots, effect))))
    }

    /// `as <bots>:` with lines below it.
    pub(super) fn as_bots(
        &mut self,
        block: &Block,
        line: &mut Phrase,
    ) -> Parsed<Option<Statement>> {
        if !line.word("as") {
            return Ok(None);
        }
        let error = |e: String| block.error(e);
        let bots = self.list(line).map_err(error)?;
        line.end().map_err(error)?;
        block.need_body()?;
        let body = self.section(false, &block.children)?;
        Ok(Some(Statement::Team(TeamStatement::As(bots, body))))
    }
}
