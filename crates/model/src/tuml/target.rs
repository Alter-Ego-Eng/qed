//! Target models: the conventions of a target language, in controlled
//! natural language (`model/targets/*.tuml`).
//!
//! ```text
//! Target C, version 1.
//! > C11 for microcontrollers.
//!
//! Integers are stored in the first type that holds their range:
//!   - "uint8_t": unsigned 8 bits, from 0 to 255
//!   - "int8_t": signed 8 bits, from negative 128 to 127
//!
//! Reserved words, written with the suffix "_":
//!   "auto", "break", "case".
//!
//! Statuses:
//!   - ok: "OK"
//!     > The operation happened.
//!
//! Refused:
//!   - an integer without a range
//!     > needs a range (`integer from ... to ...`): C types have a fixed width
//!
//! Emulated:
//!   - lists unrolled
//!     > a list of at most N is N registers and a count
//! ```
//!
//! Hardware stores each integer in a register of its own width instead:
//! `Integers are stored in registers exactly as wide as their range.`
//!
//! Code names are quoted: they are taken literally. Like `.tuml`, the parser
//! is hand-written, deterministic and never backtracks, and `print` gives the
//! one canonical form.

use super::Error;
use super::lexer::{Pos, Tok, Token, tokenize};
use crate::target::{
    Construct, Emulation, Outcome, Refusal, Rewrite, Status, Storage, StorageType, Target,
};

/// Parse a target model.
pub fn parse(text: &str) -> Result<Target, Error> {
    let mut p = Parser {
        toks: tokenize(text)?,
        i: 0,
    };
    p.target()
}

/// Whether a text is a target model (it starts with `Target`), rather than a
/// domain model.
pub fn is_target(text: &str) -> bool {
    text.trim_start().starts_with("Target ")
}

struct Parser {
    toks: Vec<Token>,
    i: usize,
}

impl Parser {
    fn peek(&self) -> &Tok {
        &self.toks[self.i].tok
    }

    fn pos(&self) -> Pos {
        self.toks[self.i].pos
    }

    fn next(&mut self) -> Tok {
        let t = self.toks[self.i].tok.clone();
        if self.i + 1 < self.toks.len() {
            self.i += 1;
        }
        t
    }

    fn found(&self) -> String {
        match self.peek() {
            Tok::Word(w) => format!("\"{w}\""),
            Tok::Number(n) => n.clone(),
            Tok::Str(s) => format!("\"{s}\" (quoted)"),
            Tok::Colon => "\":\"".into(),
            Tok::Comma => "\",\"".into(),
            Tok::Period => "\".\"".into(),
            Tok::LParen => "\"(\"".into(),
            Tok::RParen => "\")\"".into(),
            Tok::Dash => "\"-\"".into(),
            Tok::Description(_) => "a description".into(),
            Tok::Eof => "the end of the text".into(),
        }
    }

    fn fail<T>(&self, expected: &str) -> Result<T, Error> {
        Err(Error::at(
            self.pos(),
            format!("expected {expected}, found {}", self.found()),
        ))
    }

    fn is_word(&self, w: &str) -> bool {
        matches!(self.peek(), Tok::Word(x) if x == w)
    }

    fn word(&mut self, w: &str) -> Result<(), Error> {
        if self.is_word(w) {
            self.next();
            Ok(())
        } else {
            self.fail(&format!("\"{w}\""))
        }
    }

    fn words(&mut self, ws: &str) -> Result<(), Error> {
        for w in ws.split(' ') {
            self.word(w)?;
        }
        Ok(())
    }

    fn tok(&mut self, t: Tok, what: &str) -> Result<(), Error> {
        if *self.peek() == t {
            self.next();
            Ok(())
        } else {
            self.fail(what)
        }
    }

    fn name(&mut self) -> Result<String, Error> {
        match self.peek().clone() {
            Tok::Word(w) => {
                self.next();
                Ok(w)
            }
            _ => self.fail("a name"),
        }
    }

    fn quoted(&mut self) -> Result<String, Error> {
        match self.peek().clone() {
            Tok::Str(s) => {
                self.next();
                Ok(s)
            }
            _ => self.fail("a quoted code name"),
        }
    }

    fn number(&mut self) -> Result<i64, Error> {
        let pos = self.pos();
        match self.peek().clone() {
            Tok::Number(n) => {
                self.next();
                n.parse()
                    .map_err(|_| Error::at(pos, format!("{n} is not a whole number")))
            }
            _ => self.fail("a number"),
        }
    }

    /// `N` or `negative N`.
    fn int(&mut self) -> Result<i64, Error> {
        if self.is_word("negative") {
            self.next();
            Ok(-self.number()?)
        } else {
            self.number()
        }
    }

    fn description(&mut self) -> Option<String> {
        match self.peek().clone() {
            Tok::Description(d) => {
                self.next();
                Some(d)
            }
            _ => None,
        }
    }

    fn target(&mut self) -> Result<Target, Error> {
        self.word("Target")?;
        let name = self.name()?;
        self.tok(Tok::Comma, "\",\"")?;
        self.word("version")?;
        let version = self.number()?;
        self.tok(Tok::Period, "\".\"")?;
        let description = self.description();

        self.words("Integers are stored")?;
        let (storage, types) = if self.is_word("as") {
            self.words("as unbounded integers")?;
            self.tok(Tok::Period, "\".\"")?;
            (Storage::Unbounded, Vec::new())
        } else if self.in_registers()? {
            self.words("registers exactly as wide as their range")?;
            self.tok(Tok::Period, "\".\"")?;
            (Storage::ExactWidth, Vec::new())
        } else {
            self.words("the first type that holds their range")?;
            self.tok(Tok::Colon, "\":\"")?;
            let mut types = Vec::new();
            while *self.peek() == Tok::Dash {
                self.next();
                types.push(self.storage_type()?);
            }
            if types.is_empty() {
                return self.fail("a type (\"- \\\"name\\\": ...\")");
            }
            (Storage::FirstType, types)
        };

        let mut reserved = Vec::new();
        let (mut escape_prefix, mut escape_suffix) = (None, None);
        if self.is_word("Reserved") {
            self.words("Reserved words")?;
            self.tok(Tok::Comma, "\",\"")?;
            self.words("written with the")?;
            if self.is_word("prefix") {
                self.next();
                escape_prefix = Some(self.quoted()?);
                if self.is_word("and") {
                    self.words("and the suffix")?;
                    escape_suffix = Some(self.quoted()?);
                }
            } else if self.is_word("suffix") {
                self.next();
                escape_suffix = Some(self.quoted()?);
            } else {
                return self.fail("\"prefix\" or \"suffix\"");
            }
            self.tok(Tok::Colon, "\":\"")?;
            reserved.push(self.quoted()?);
            while *self.peek() == Tok::Comma {
                self.next();
                reserved.push(self.quoted()?);
            }
            self.tok(Tok::Period, "\".\" after the last reserved word")?;
        }

        let mut statuses = Vec::new();
        if self.is_word("Statuses") {
            self.next();
            self.tok(Tok::Colon, "\":\"")?;
            while *self.peek() == Tok::Dash {
                self.next();
                let meaning = self.outcome()?;
                self.tok(Tok::Colon, "\":\"")?;
                let name = self.quoted()?;
                let pos = self.pos();
                let description = self
                    .description()
                    .ok_or_else(|| Error::at(pos, "a status needs a description (\"> ...\")"))?;
                statuses.push(Status {
                    meaning,
                    name,
                    description,
                });
            }
            if statuses.is_empty() {
                return self.fail("a status (\"- \\\"NAME\\\"\")");
            }
        }
        let mut refuses = Vec::new();
        if self.is_word("Refused") {
            self.next();
            self.tok(Tok::Colon, "\":\"")?;
            while *self.peek() == Tok::Dash {
                self.next();
                let construct = self.construct()?;
                let pos = self.pos();
                let reason = self
                    .description()
                    .ok_or_else(|| Error::at(pos, "a refusal needs a reason (\"> ...\")"))?;
                refuses.push(Refusal { construct, reason });
            }
            if refuses.is_empty() {
                return self.fail("a refused construct (\"- an integer without a range\")");
            }
        }
        let mut emulations = Vec::new();
        if self.is_word("Emulated") {
            self.next();
            self.tok(Tok::Colon, "\":\"")?;
            while *self.peek() == Tok::Dash {
                self.next();
                let rewrite = self.rewrite()?;
                let pos = self.pos();
                let reason = self
                    .description()
                    .ok_or_else(|| Error::at(pos, "an emulation needs a reason (\"> ...\")"))?;
                emulations.push(Emulation { rewrite, reason });
            }
            if emulations.is_empty() {
                return self.fail("an emulation (\"- lists unrolled\")");
            }
        }
        if *self.peek() != Tok::Eof {
            return self.fail(
                "\"Reserved words\", \"Statuses:\", \"Refused:\", \"Emulated:\" or the end of the text",
            );
        }
        Ok(Target {
            name,
            version,
            storage,
            types,
            reserved,
            escape_prefix,
            escape_suffix,
            statuses,
            refuses,
            description,
            emulations,
        })
    }

    /// The meaning of a status, in words: `out of range`.
    fn outcome(&mut self) -> Result<Outcome, Error> {
        let pos = self.pos();
        let mut words = Vec::new();
        while let Tok::Word(w) = self.peek().clone() {
            self.next();
            words.push(w);
        }
        let text = words.join(" ");
        OUTCOMES
            .iter()
            .find(|(_, w)| *w == text)
            .map(|(o, _)| o.clone())
            .ok_or_else(|| {
                let all: Vec<&str> = OUTCOMES.iter().map(|(_, w)| *w).collect();
                Error::at(
                    pos,
                    format!("expected a meaning ({}), found \"{text}\"", all.join(", ")),
                )
            })
    }

    /// `in`, then whether the storage is `registers ...` (else `the first type ...`).
    fn in_registers(&mut self) -> Result<bool, Error> {
        self.word("in")?;
        Ok(self.is_word("registers"))
    }

    /// A refused construct, in words: `an integer without a range`.
    fn construct(&mut self) -> Result<Construct, Error> {
        let pos = self.pos();
        let mut words = Vec::new();
        while let Tok::Word(w) | Tok::Number(w) = self.peek().clone() {
            self.next();
            words.push(w);
        }
        let text = words.join(" ");
        CONSTRUCTS
            .iter()
            .find(|(_, w)| *w == text)
            .map(|(c, _)| c.clone())
            .ok_or_else(|| {
                Error::at(
                    pos,
                    format!(
                        "expected a construct ({}), found \"{text}\"",
                        CONSTRUCTS.map(|(_, w)| w).join("; ")
                    ),
                )
            })
    }

    /// A rewrite, in words: `lists unrolled`.
    fn rewrite(&mut self) -> Result<Rewrite, Error> {
        let pos = self.pos();
        let mut words = Vec::new();
        while let Tok::Word(w) = self.peek().clone() {
            self.next();
            words.push(w);
        }
        let text = words.join(" ");
        REWRITES
            .iter()
            .find(|(_, w)| *w == text)
            .map(|(r, _)| r.clone())
            .ok_or_else(|| {
                Error::at(
                    pos,
                    format!(
                        "expected a rewrite ({}), found \"{text}\"",
                        REWRITES.map(|(_, w)| w).join("; ")
                    ),
                )
            })
    }

    /// `"uint8_t": unsigned 8 bits, from 0 to 255`
    fn storage_type(&mut self) -> Result<StorageType, Error> {
        let name = self.quoted()?;
        self.tok(Tok::Colon, "\":\"")?;
        let signed = if self.is_word("signed") {
            true
        } else if self.is_word("unsigned") {
            false
        } else {
            return self.fail("\"signed\" or \"unsigned\"");
        };
        self.next();
        let bits = self.number()?;
        self.word("bits")?;
        self.tok(Tok::Comma, "\",\"")?;
        self.word("from")?;
        let min = self.int()?;
        self.word("to")?;
        let max = self.int()?;
        Ok(StorageType {
            name,
            signed,
            bits,
            min,
            max,
        })
    }
}

/// The meanings of statuses, in words.
const OUTCOMES: [(Outcome, &str); 6] = [
    (Outcome::Ok, "ok"),
    (Outcome::InvalidArgument, "invalid argument"),
    (Outcome::OutOfRange, "out of range"),
    (Outcome::NotAllowed, "not allowed"),
    (Outcome::Refused, "refused"),
    (Outcome::RuleBroken, "rule broken"),
];

/// The constructs a target may refuse, in words.
const CONSTRUCTS: [(Construct, &str); 13] = [
    (Construct::UnrangedInteger, "an integer without a range"),
    (Construct::WideRange, "a range wider than 32 bits"),
    (
        Construct::MissingInitialValue,
        "a value without an initial value",
    ),
    (Construct::Decimal, "a decimal"),
    (Construct::Text, "text"),
    (Construct::Identifier, "an identifier"),
    (Construct::Reference, "a reference to an object"),
    (Construct::OptionalValue, "an optional value"),
    (Construct::SeveralValues, "several values"),
    (Construct::UnboundedList, "a list without a maximum"),
    (Construct::Bridge, "a call to an operation"),
    (Construct::Association, "an association"),
    (Construct::Hierarchy, "a class hierarchy"),
];

/// The rewrites a target may need, in words.
const REWRITES: [(Rewrite, &str); 2] = [
    (Rewrite::UnrolledLists, "lists unrolled"),
    (Rewrite::QuantifiersAsLoops, "quantifiers as loops"),
];

/// A rewrite in words, as target models write it.
pub fn rewrite_words(r: &Rewrite) -> &'static str {
    REWRITES.iter().find(|(x, _)| x == r).map_or("", |(_, w)| w)
}

/// A construct in words, as target models write it.
pub fn construct_words(c: &Construct) -> &'static str {
    CONSTRUCTS
        .iter()
        .find(|(x, _)| x == c)
        .map_or("", |(_, w)| w)
}

fn outcome_words(o: &Outcome) -> &'static str {
    OUTCOMES.iter().find(|(x, _)| x == o).map_or("", |(_, w)| w)
}

/// Longest line of the reserved words.
const WIDTH: usize = 80;

fn int(v: i64) -> String {
    if v < 0 {
        format!("negative {}", v.unsigned_abs())
    } else {
        v.to_string()
    }
}

fn quote(s: &str) -> String {
    format!("\"{s}\"")
}

fn description(text: &str, indent: &str) -> String {
    text.lines()
        .map(|l| {
            if l.is_empty() {
                format!("{indent}>\n")
            } else {
                format!("{indent}> {l}\n")
            }
        })
        .collect()
}

/// The canonical text of a target model.
pub fn print(t: &Target) -> String {
    let mut s = format!("Target {}, version {}.\n", t.name, t.version);
    if let Some(d) = &t.description {
        s.push_str(&description(d, ""));
    }
    s.push('\n');
    match t.storage {
        Storage::Unbounded => {
            s.push_str("Integers are stored as unbounded integers.\n");
        }
        Storage::ExactWidth => {
            s.push_str("Integers are stored in registers exactly as wide as their range.\n");
        }
        Storage::FirstType => {
            s.push_str("Integers are stored in the first type that holds their range:\n");
            for ty in &t.types {
                s.push_str(&format!(
                    "  - {}: {} {} bits, from {} to {}\n",
                    quote(&ty.name),
                    if ty.signed { "signed" } else { "unsigned" },
                    ty.bits,
                    int(ty.min),
                    int(ty.max)
                ));
            }
        }
    }
    if !t.reserved.is_empty() {
        let escape = match (&t.escape_prefix, &t.escape_suffix) {
            (Some(p), Some(x)) => format!("prefix {} and the suffix {}", quote(p), quote(x)),
            (Some(p), None) => format!("prefix {}", quote(p)),
            (None, Some(x)) => format!("suffix {}", quote(x)),
            (None, None) => "suffix \"\"".to_string(),
        };
        s.push_str(&format!("\nReserved words, written with the {escape}:\n"));
        let mut line = String::from(" ");
        for (i, w) in t.reserved.iter().enumerate() {
            let item = format!(
                " {}{}",
                quote(w),
                if i + 1 == t.reserved.len() { "." } else { "," }
            );
            if line.len() + item.len() > WIDTH && line.len() > 1 {
                s.push_str(&line);
                s.push('\n');
                line = String::from(" ");
            }
            line.push_str(&item);
        }
        s.push_str(&line);
        s.push('\n');
    }
    if !t.statuses.is_empty() {
        s.push_str("\nStatuses:\n");
        for st in &t.statuses {
            s.push_str(&format!(
                "  - {}: {}\n",
                outcome_words(&st.meaning),
                quote(&st.name)
            ));
            s.push_str(&description(&st.description, "    "));
        }
    }
    if !t.refuses.is_empty() {
        s.push_str("\nRefused:\n");
        for r in &t.refuses {
            s.push_str(&format!("  - {}\n", construct_words(&r.construct)));
            s.push_str(&description(&r.reason, "    "));
        }
    }
    if !t.emulations.is_empty() {
        s.push_str("\nEmulated:\n");
        for e in &t.emulations {
            s.push_str(&format!("  - {}\n", rewrite_words(&e.rewrite)));
            s.push_str(&description(&e.reason, "    "));
        }
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    const C: &str = "Target C, version 1.\n> C11.\n\nIntegers are stored in the first type that holds their range:\n  - \"uint8_t\": unsigned 8 bits, from 0 to 255\n  - \"int8_t\": signed 8 bits, from negative 128 to 127\n\nReserved words, written with the suffix \"_\":\n  \"auto\", \"break\".\n\nStatuses:\n  - ok: \"OK\"\n    > It happened.\n";

    #[test]
    fn parses_and_prints_canonically() {
        let t = parse(C).unwrap();
        assert_eq!(t.types[1].min, -128);
        assert_eq!(t.reserved, ["auto", "break"]);
        assert_eq!(print(&t), C);
        assert!(is_target(C));
    }

    #[test]
    fn hardware_storage() {
        let text = "Target SystemVerilog, version 1.\n\nIntegers are stored in registers exactly as wide as their range.\n";
        let t = parse(text).unwrap();
        assert_eq!(t.storage, Storage::ExactWidth);
        assert_eq!(print(&t), text);
    }

    #[test]
    fn errors_name_what_was_expected() {
        let e = parse("Target C, version 1.\n\nIntegers are stored in the first type that holds their range:\n  - \"x\": wide 8 bits, from 0 to 1\n").unwrap_err();
        assert_eq!((e.pos.line, e.pos.column), (4, 10));
        assert!(e.message.contains("\"signed\" or \"unsigned\""), "{e}");
    }
}
