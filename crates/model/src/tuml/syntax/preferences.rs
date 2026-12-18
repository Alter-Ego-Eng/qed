//! Preferences (step 49): weighted, sourced conditions, evaluated on
//! instances, never enforced.

use super::classes::lowercase_words;
use super::*;

impl Parser<'_> {
    /// `Preference "NAME" for a CLASS:` CONDITION`.` then its items, in this
    /// order, each on its own line: `- weight N`, `- applies if CONDITION`,
    /// `- conflicts with "A", "B" and "C"`, `- source "TEXT"`, `- fix: set
    /// the X to V and set …`; then its description.
    pub(super) fn preference(&mut self) -> Result<Decl, Error> {
        self.word("Preference")?;
        let name_pos = self.pos();
        let name = match self.peek().clone() {
            Tok::Str(s) => {
                self.bump();
                s
            }
            _ => return self.error("the preference name in quotes"),
        };
        if !lowercase_words(&name) {
            return Err(Error::at(
                name_pos,
                "a preference name is lowercase words separated by single spaces",
            ));
        }
        self.word("for")?;
        self.lower_article()?;
        let context = self.upper("a class name")?;
        self.punct(Tok::Colon)?;
        let condition = self.condition()?;
        self.punct(Tok::Period)?;
        let mut weight = None;
        let mut applies = None;
        let mut conflicts = Vec::new();
        let mut source = None;
        let mut fix = Vec::new();
        let item = |p: &Self, w: &str| p.at(&Tok::Dash) && p.is_word_at(1, w);
        if item(self, "weight") {
            self.bump();
            self.bump();
            let pos = self.pos();
            weight = Some((self.bound(0)?, pos));
        }
        if item(self, "applies") {
            self.bump();
            self.bump();
            self.word("if")?;
            applies = Some(self.condition()?);
        }
        if item(self, "conflicts") {
            self.bump();
            self.bump();
            self.word("with")?;
            loop {
                let pos = self.pos();
                match self.peek().clone() {
                    Tok::Str(s) => {
                        self.bump();
                        conflicts.push((s, pos));
                    }
                    _ => return self.error("the name of a preference in quotes"),
                }
                if !(self.at(&Tok::Comma) || self.is_word("and")) {
                    break;
                }
                self.bump();
            }
        }
        if item(self, "source") {
            self.bump();
            self.bump();
            match self.peek().clone() {
                Tok::Str(s) => {
                    self.bump();
                    source = Some(s);
                }
                _ => return self.error("the source in quotes"),
            }
        }
        if item(self, "fix") {
            self.bump();
            self.bump();
            self.punct(Tok::Colon)?;
            loop {
                self.word("set")?;
                self.word("the")?;
                let target = self.name("an attribute name")?;
                self.word("to")?;
                fix.push((target, self.value()?));
                if !self.eat_word("and") {
                    break;
                }
            }
        }
        let description = self.description();
        Ok(Decl::Preference(Box::new(PreferenceDecl {
            name,
            name_pos,
            context,
            condition,
            weight,
            applies,
            conflicts,
            source,
            fix,
            description,
        })))
    }
}
