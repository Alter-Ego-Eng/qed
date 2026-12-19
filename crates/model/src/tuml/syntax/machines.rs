//! State machines (states, triggers, transitions, calls) and associations.

use super::*;

impl<'t> Parser<'t> {
    pub(super) fn statemachine(&mut self, full: bool) -> Result<Decl, Error> {
        self.word("State")?;
        self.word("machine")?;
        let name = self.upper("a state machine name")?;
        self.word("for")?;
        self.lower_article()?;
        let context = self.upper("a type name")?;
        self.punct(Tok::Colon)?;
        let description = self.description();
        let mut states = Vec::new();
        if full || (self.at(&Tok::Dash) && self.is_word_at(1, "states")) {
            self.punct(Tok::Dash)?;
            self.word("states")?;
            self.punct(Tok::Colon)?;
            if self.at(&Tok::Dash) {
                // Long form: one state per line, each with an optional description.
                while self.at(&Tok::Dash) && matches!(self.peek_at(1), Tok::Word(w) if is_upper(w))
                {
                    self.bump();
                    let mut s = self.state()?;
                    s.description = self.description();
                    states.push(s);
                }
            } else {
                states.push(self.state()?);
                while self.at(&Tok::Comma) {
                    self.bump();
                    states.push(self.state()?);
                }
            }
        }
        let mut transitions = Vec::new();
        while self.at(&Tok::Dash) {
            let start = self.i;
            match self.transition() {
                Ok(t) => transitions.push(t),
                // At the end there is nothing to resume at (and what the end
                // allows stays as the error found it, for completion).
                Err(e) if self.recover && *self.peek() != Tok::Eof => {
                    self.errors.push(e);
                    self.skip_item(start);
                    self.mark_skipped(start);
                }
                Err(e) => return Err(e),
            }
        }
        Ok(Decl::StateMachine {
            name,
            context,
            states,
            transitions,
            description,
        })
    }

    pub(super) fn state(&mut self) -> Result<StateDecl, Error> {
        let name = self.upper("a state name")?;
        let (mut initial, mut is_final) = (false, false);
        let mut synonyms = Vec::new();
        // `(initial)`, `(final)`, `(also called Active)`, `(initial, also
        // called Waiting)` (step 37a).
        if self.at(&Tok::LParen) {
            self.bump();
            if !self.is_word("also") {
                if self.eat_word("initial") {
                    initial = true;
                    if self.eat_word("and") {
                        self.word("final")?;
                        is_final = true;
                    }
                } else if self.eat_word("final") {
                    is_final = true;
                } else {
                    return self.error("\"initial\", \"final\" or \"also called\"");
                }
                if self.at(&Tok::Comma) {
                    self.bump();
                    self.also_called_upper("another name of the state", &mut synonyms)?;
                }
            } else {
                self.also_called_upper("another name of the state", &mut synonyms)?;
            }
            self.punct(Tok::RParen)?;
        }
        Ok(StateDecl {
            name,
            initial,
            is_final,
            description: None,
            synonyms,
        })
    }

    /// `on EVENT` or `after N UNIT` (a timed transition, whose event is
    /// `time passes`): the event and, for a timed transition, its milliseconds.
    pub(super) fn trigger(&mut self) -> Result<(Name, Option<i64>), Error> {
        if self.is_word("after") {
            let pos = self.pos();
            self.bump();
            let n: i64 = match self.peek().clone() {
                Tok::Number(n) if !n.contains('.') => {
                    self.bump();
                    n.parse()
                        .map_err(|_| Error::at(pos, "this duration is too long"))?
                }
                _ => {
                    return self.error("a whole number of milliseconds, seconds, minutes or hours");
                }
            };
            let unit_pos = self.pos();
            let unit = match self.peek().clone() {
                Tok::Word(w) => w,
                _ => return self.error("a unit: milliseconds, seconds, minutes or hours"),
            };
            let Some(ms) = super::super::names::unit_ms(&unit, n) else {
                return Err(Error::at(
                    unit_pos,
                    format!(
                        "expected a unit (\"{}\"), found \"{unit}\"",
                        if n == 1 {
                            "millisecond\", \"second\", \"minute\" or \"hour"
                        } else {
                            "milliseconds\", \"seconds\", \"minutes\" or \"hours"
                        }
                    ),
                ));
            };
            self.bump();
            if n < 1 {
                return Err(Error::at(
                    pos,
                    "a timed transition waits at least 1 millisecond",
                ));
            }
            let ms =
                ms.ok_or_else(|| Error::at(pos, "a timed transition waits at most 100 hours"))?;
            return Ok((
                Name {
                    words: vec!["time".to_string(), "passes".to_string()],
                    pos,
                },
                Some(ms),
            ));
        }
        self.word("on")?;
        Ok((self.name("an event name")?, None))
    }

    pub(super) fn transition(&mut self) -> Result<TransitionDecl, Error> {
        let pos = self.pos();
        self.punct(Tok::Dash)?;
        let (event, after) = self.trigger()?;
        let mut params = Vec::new();
        if after.is_none() && self.eat_word("with") {
            loop {
                let p = self.name("a parameter name")?;
                self.punct(Tok::LParen)?;
                params.push(self.param_type(p, false)?);
                self.punct(Tok::RParen)?;
                if !self.eat_word("and") {
                    break;
                }
            }
        }
        self.punct(Tok::Comma)?;
        let source = self.upper("a state name")?;
        self.word("becomes")?;
        let target = self.upper("a state name")?;
        let guard = if self.eat_word("if") {
            Some(self.condition()?)
        } else {
            None
        };
        let mut effects = Vec::new();
        let mut updates = Vec::new();
        let mut calls = Vec::new();
        let mut afterwards = None;
        // After the target and the condition, a comma is `, then` (the
        // effects) or `, afterwards` (the postcondition).
        if self.at(&Tok::Comma) && !self.is_word_at(1, "afterwards") {
            self.bump();
            self.word("then")?;
            loop {
                if self.eat_word("add") {
                    let value = self.value()?;
                    self.word("to")?;
                    self.word("the")?;
                    updates.push((self.name("a list attribute name")?, Some(value)));
                } else if self.eat_word("clear") {
                    self.word("the")?;
                    updates.push((self.name("a list attribute name")?, None));
                } else {
                    self.word("set")?;
                    self.word("the")?;
                    let target = self.name("an attribute name")?;
                    self.word("to")?;
                    if self.is_word("the")
                        && self.is_word_at(1, "result")
                        && self.is_word_at(2, "of")
                    {
                        calls.push(self.call(target)?);
                    } else {
                        effects.push((target, self.value()?));
                    }
                }
                if !self.eat_word("and") {
                    break;
                }
            }
        }
        if self.at(&Tok::Comma) {
            self.bump();
            self.word("afterwards")?;
            afterwards = Some(self.condition()?);
        }
        Ok(TransitionDecl {
            event,
            after,
            params,
            source,
            target,
            guard,
            effects,
            updates,
            calls,
            afterwards,
            pos,
            description: self.description(),
        })
    }

    /// `the result of OPERATION [with (ARG, …)] [or refuse]`, after `set the X to`.
    pub(super) fn call(&mut self, target: Name) -> Result<CallDecl, Error> {
        self.word("the")?;
        self.word("result")?;
        self.word("of")?;
        let operation = self.name("an operation name")?;
        let mut args = Vec::new();
        if self.eat_word("with") {
            self.punct(Tok::LParen)?;
            loop {
                args.push(self.value()?);
                if self.at(&Tok::Comma) {
                    self.bump();
                } else {
                    break;
                }
            }
            self.punct(Tok::RParen)?;
        }
        let refuse = if self.eat_word("or") {
            self.word("refuse")?;
            true
        } else {
            false
        };
        Ok(CallDecl {
            target,
            operation,
            args,
            refuse,
        })
    }

    pub(super) fn association(&mut self) -> Result<Decl, Error> {
        self.word("Association")?;
        let name = self.upper("an association name")?;
        self.punct(Tok::Colon)?;
        let description = self.description();
        let mut ends = Vec::new();
        let mut readings = Vec::new();
        while self.at(&Tok::Dash) {
            self.bump();
            // `- the house contains the spaces`: a reading, after the ends.
            if self.is_word("the") {
                let pos = self.pos();
                self.bump();
                let mut words = Vec::new();
                while let Tok::Word(w) = self.peek().clone() {
                    if self.tokens[self.i].pos.line != pos.line {
                        break;
                    }
                    self.bump();
                    words.push(w);
                }
                readings.push(ReadingDecl { words, pos });
                continue;
            }
            if !readings.is_empty() {
                return self
                    .error("\"- the …\": the readings of an association come after its ends");
            }
            let end_name = self.name("an association end name")?;
            // `- spaces, also called rooms: list of Space` (step 37a).
            let synonyms = self.other_lower_names("another name of the end")?;
            self.punct(Tok::Colon)?;
            let mult = self.multiplicity()?;
            let participant = self.upper("a type name")?;
            ends.push(EndDecl {
                name: end_name,
                synonyms,
                mult,
                participant,
                description: self.description(),
            });
        }
        if ends.len() < 2 {
            return self.error("\"-\" (an association has at least two ends)");
        }
        Ok(Decl::Association {
            name,
            ends,
            readings,
            description,
        })
    }
}
