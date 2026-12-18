//! Instances (step 38a): objects written in a model, `The House Home has:`.

use super::*;

impl Parser<'_> {
    /// `The CLASS NAME has:` then `- NAME: VALUE` per line, several values
    /// separated by commas and `and`; or `The CLASS NAME.` with none.
    pub(super) fn instance(&mut self) -> Result<Decl, Error> {
        self.word("The")?;
        let class = self.upper("a class name")?;
        let name = self.upper("the name of the instance")?;
        if self.at(&Tok::Period) {
            self.bump();
            let description = self.description();
            return Ok(Decl::Instance(Box::new(InstanceDecl {
                name,
                class,
                slots: Vec::new(),
                description,
            })));
        }
        self.word("has")?;
        self.punct(Tok::Colon)?;
        let description = self.description();
        let mut slots = Vec::new();
        loop {
            self.punct(Tok::Dash)?;
            let name = self.name("an attribute or the end of an association")?;
            self.punct(Tok::Colon)?;
            let mut values = vec![self.factor()?];
            while self.at(&Tok::Comma) || self.is_word("and") {
                self.bump();
                values.push(self.factor()?);
            }
            slots.push(SlotDecl { name, values });
            if !self.at(&Tok::Dash) {
                break;
            }
        }
        Ok(Decl::Instance(Box::new(InstanceDecl {
            name,
            class,
            slots,
            description,
        })))
    }
}
