//! Model transformations, in controlled natural language
//! (`model/transformations/*.tuml`, step 21):
//!
//! ```text
//! Transformation Procedures, version 1, from Bounded and Qed to Procedure.
//!
//! The moves of an Event are each Transition identified by the transitions of the event.
//!
//! Make a Branch from a Transition:
//!   - source: the source of the transition
//!   - guarded: whether the transition has a guard
//! ```
//!
//! Like `.tuml`, the parser is hand-written, deterministic and never
//! backtracks (one token of lookahead decides every choice), and `print`
//! gives the one canonical form. Names are lower-case words, ended by the
//! words of the language ([`STOP`]); class names are capitalised.

use super::Error;
use super::lexer::{Pos, Tok, Token, tokenize};
use super::names::{camel, words};
use crate::transformation::{
    Derived, Item, Mapping, Naming, Relation, Source, Term, Transformation,
};

/// The words that end a name.
pub const STOP: &[&str] = &[
    "a",
    "an",
    "and",
    "are",
    "at",
    "by",
    "distinct",
    "each",
    "equal",
    "false",
    "first",
    "followed",
    "from",
    "greater",
    "has",
    "identified",
    "if",
    "is",
    "least",
    "less",
    "most",
    "no",
    "not",
    "nothing",
    "of",
    "or",
    "otherwise",
    "negative",
    "sorted",
    "such",
    "than",
    "that",
    "the",
    "there",
    "to",
    "true",
    "whether",
    "within",
];

/// The variable an object of a class is named by: `BoundedClass` is
/// `the bounded class` (`boundedClass`).
pub fn variable(class: &str) -> String {
    let w: Vec<String> = words(class)
        .split_whitespace()
        .map(str::to_string)
        .collect();
    camel(&w)
}

/// Whether a text is a transformation (it starts with `Transformation`).
pub fn is_transformation(text: &str) -> bool {
    text.trim_start().starts_with("Transformation ")
}

/// Parse a transformation.
pub fn parse(text: &str) -> Result<Transformation, Error> {
    let mut p = Parser {
        toks: tokenize(text)?,
        i: 0,
    };
    p.transformation()
}

struct Parser {
    toks: Vec<Token>,
    i: usize,
}

impl Parser {
    fn peek(&self) -> &Tok {
        &self.toks[self.i].tok
    }

    fn peek_at(&self, k: usize) -> &Tok {
        &self.toks[(self.i + k).min(self.toks.len() - 1)].tok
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

    fn is_word_at(&self, k: usize, w: &str) -> bool {
        matches!(self.peek_at(k), Tok::Word(x) if x == w)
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

    fn is_upper(&self) -> bool {
        matches!(self.peek(), Tok::Word(w) if w.starts_with(|c: char| c.is_ascii_uppercase()))
    }

    /// A capitalised name: a class or a model.
    fn upper(&mut self) -> Result<String, Error> {
        if self.is_upper() {
            let Tok::Word(w) = self.next() else {
                unreachable!()
            };
            Ok(w)
        } else {
            self.fail("a capitalised name")
        }
    }

    fn is_name_word(&self) -> bool {
        matches!(self.peek(), Tok::Word(w)
            if w.starts_with(|c: char| c.is_ascii_lowercase()) && !STOP.contains(&w.as_str()))
    }

    /// A name: lower-case words up to a word of the language, as camelCase.
    fn name(&mut self) -> Result<String, Error> {
        let mut ws = Vec::new();
        while self.is_name_word() {
            let Tok::Word(w) = self.next() else {
                unreachable!()
            };
            ws.push(w);
        }
        if ws.is_empty() {
            return self.fail("a name (lower-case words)");
        }
        Ok(camel(&ws))
    }

    fn article(&mut self) -> Result<(), Error> {
        if self.is_word("a") || self.is_word("an") {
            self.next();
            Ok(())
        } else {
            self.fail("\"a\" or \"an\"")
        }
    }

    fn description(&mut self) -> Option<String> {
        if let Tok::Description(d) = self.peek().clone() {
            self.next();
            Some(d)
        } else {
            None
        }
    }

    fn number(&mut self) -> Result<i64, Error> {
        match self.peek().clone() {
            Tok::Number(n) => {
                let pos = self.pos();
                self.next();
                n.parse()
                    .map_err(|_| Error::at(pos, format!("{n} is not a whole number")))
            }
            _ => self.fail("a number"),
        }
    }

    fn transformation(&mut self) -> Result<Transformation, Error> {
        self.word("Transformation")?;
        let name = self.upper()?;
        self.tok(Tok::Comma, "\",\"")?;
        self.word("version")?;
        let version = self.number()?;
        self.tok(Tok::Comma, "\",\"")?;
        self.word("from")?;
        let mut sources = vec![self.upper()?];
        while self.is_word("and") {
            self.next();
            sources.push(self.upper()?);
        }
        self.word("to")?;
        let target = self.upper()?;
        self.tok(Tok::Period, "\".\"")?;
        let description = self.description();
        let mut t = Transformation {
            name,
            version,
            sources,
            target,
            description,
            derived: Vec::new(),
            mappings: Vec::new(),
        };
        loop {
            if self.is_word("The") {
                t.derived.push(self.derived()?);
            } else if self.is_word("Make") {
                t.mappings.push(self.mapping()?);
            } else if *self.peek() == Tok::Eof {
                return Ok(t);
            } else {
                return self.fail("\"The\", \"Make\" or the end of the text");
            }
        }
    }

    /// `The moves of an Event are TERM.`
    fn derived(&mut self) -> Result<Derived, Error> {
        self.word("The")?;
        let name = self.name()?;
        self.word("of")?;
        self.article()?;
        let class = self.upper()?;
        let many = if self.is_word("are") {
            self.next();
            true
        } else {
            self.word("is")?;
            false
        };
        let value = self.term()?;
        self.tok(Tok::Period, "\".\"")?;
        let description = self.description();
        Ok(Derived {
            name,
            class,
            many,
            value,
            description,
        })
    }

    /// `Make a Branch from a Transition [and a ...]:` then items.
    fn mapping(&mut self) -> Result<Mapping, Error> {
        self.word("Make")?;
        self.article()?;
        let made = self.upper()?;
        let label = self.label()?;
        self.word("from")?;
        let mut sources = Vec::new();
        loop {
            self.article()?;
            let class = self.upper()?;
            let model = if self.is_word("of") {
                self.next();
                Some(self.upper()?)
            } else {
                None
            };
            // `a Class (the owner)`: a name for the source.
            let variable = if *self.peek() == Tok::LParen {
                self.next();
                self.word("the")?;
                let name = self.name()?;
                self.tok(Tok::RParen, "\")\"")?;
                name
            } else {
                variable(&class)
            };
            sources.push(Source {
                variable,
                class,
                model,
            });
            if self.is_word("and") {
                self.next();
            } else {
                break;
            }
        }
        self.tok(Tok::Colon, "\":\"")?;
        let description = self.description();
        let mut items = Vec::new();
        while *self.peek() == Tok::Dash {
            self.next();
            let field = self.name()?;
            self.tok(Tok::Colon, "\":\"")?;
            let value = self.term()?;
            let description = self.description();
            items.push(Item {
                field,
                value,
                description,
            });
        }
        if items.is_empty() {
            return self.fail("\"-\" and an attribute of the made class");
        }
        Ok(Mapping {
            made,
            label,
            sources,
            items,
            description,
        })
    }

    /// `, the key,` after a made class: the label of a mapping.
    fn label(&mut self) -> Result<Option<String>, Error> {
        if *self.peek() == Tok::Comma && self.is_word_at(1, "the") {
            self.next();
            self.next();
            let label = self.name()?;
            self.tok(Tok::Comma, "\",\" after the label")?;
            Ok(Some(label))
        } else {
            Ok(None)
        }
    }

    /// A value: primaries joined by `followed by` (step 34b).
    fn term(&mut self) -> Result<Term, Error> {
        let first = self.primary()?;
        if !self.is_word("followed") {
            return Ok(first);
        }
        let mut parts = vec![first];
        while self.is_word("followed") {
            self.words("followed by")?;
            parts.push(self.primary()?);
        }
        Ok(Term::Join { parts })
    }

    /// `(A if C, B if D, otherwise E)`, after its `(`.
    fn cases(&mut self, first: Term) -> Result<Term, Error> {
        let (mut values, mut conditions) = (Vec::new(), Vec::new());
        let mut value = Some(first);
        loop {
            values.push(match value.take() {
                Some(v) => v,
                None => self.term()?,
            });
            self.word("if")?;
            conditions.push(self.condition()?);
            self.tok(Tok::Comma, "\",\" and another case, or \"otherwise\"")?;
            if self.is_word("otherwise") {
                self.next();
                let other = self.term()?;
                self.tok(Tok::RParen, "\")\"")?;
                return Ok(Term::Cases {
                    values,
                    conditions,
                    other: Box::new(other),
                });
            }
        }
    }

    /// Whether the `(` at the current token opens a conditional value
    /// rather than a group of conditions: a bounded scan to its `)` for
    /// `otherwise`, which only a conditional value has at its own depth.
    fn paren_is_value(&self) -> bool {
        let mut depth = 0usize;
        for k in 0.. {
            match self.peek_at(k) {
                Tok::LParen => depth += 1,
                Tok::RParen if depth <= 1 => return false,
                Tok::RParen => depth -= 1,
                Tok::Eof => return false,
                Tok::Word(w) if depth == 1 && w == "otherwise" => return true,
                _ => {}
            }
        }
        false
    }

    fn primary(&mut self) -> Result<Term, Error> {
        match self.peek().clone() {
            Tok::LParen => {
                self.next();
                let first = self.term()?;
                if self.is_word("if") {
                    return self.cases(first);
                }
                self.tok(Tok::RParen, "\"if\" or \")\"")?;
                Ok(first)
            }
            Tok::Number(_) => Ok(Term::IntTerm {
                value: self.number()?,
            }),
            Tok::Str(s) => {
                self.next();
                Ok(Term::TextTerm { value: s })
            }
            Tok::Word(w) => match w.as_str() {
                "nothing" => {
                    self.next();
                    Ok(Term::Nothing)
                }
                "true" | "false" => {
                    self.next();
                    Ok(Term::TruthTerm { value: w == "true" })
                }
                "negative" => {
                    self.next();
                    Ok(Term::IntTerm {
                        value: -self.number()?,
                    })
                }
                "whether" => {
                    self.next();
                    self.condition()
                }
                "a" | "an" => {
                    self.next();
                    let made = self.upper()?;
                    let label = self.label()?;
                    self.word("from")?;
                    let mut sources = vec![self.primary()?];
                    while *self.peek() == Tok::Comma && self.is_word_at(1, "and") {
                        self.next();
                        self.next();
                        sources.push(self.primary()?);
                    }
                    Ok(Term::Make {
                        made,
                        label,
                        sources,
                    })
                }
                "each" => {
                    self.next();
                    if self.is_upper() {
                        let class = self.upper()?;
                        self.words("identified by")?;
                        let ids = self.primary()?;
                        return Ok(Term::Lookup {
                            class,
                            ids: Box::new(ids),
                            each: true,
                        });
                    }
                    let variable = self.name()?;
                    self.word("of")?;
                    let list = self.primary()?;
                    let condition = if self.is_word("such") {
                        self.words("such that")?;
                        Some(Box::new(self.condition()?))
                    } else {
                        None
                    };
                    let key = if self.is_word("sorted") {
                        self.words("sorted by")?;
                        Some(Box::new(self.primary()?))
                    } else {
                        None
                    };
                    Ok(Term::Each {
                        variable,
                        list: Box::new(list),
                        condition,
                        key,
                    })
                }
                "the" => {
                    self.next();
                    if self.is_word("first") {
                        self.next();
                        self.word("of")?;
                        return Ok(Term::First {
                            list: Box::new(self.primary()?),
                        });
                    }
                    for (phrase, naming) in [
                        ("snake case of", Naming::SnakeCase),
                        ("kebab case of", Naming::KebabCase),
                        ("plural of", Naming::Plural),
                    ] {
                        let ws: Vec<&str> = phrase.split(' ').collect();
                        if ws.iter().enumerate().all(|(k, w)| self.is_word_at(k, w)) {
                            self.words(phrase)?;
                            return Ok(Term::Named {
                                naming,
                                text: Box::new(self.primary()?),
                            });
                        }
                    }
                    if self.is_upper() {
                        let class = self.upper()?;
                        self.words("identified by")?;
                        let ids = self.primary()?;
                        return Ok(Term::Lookup {
                            class,
                            ids: Box::new(ids),
                            each: false,
                        });
                    }
                    let distinct = self.is_word("distinct");
                    if distinct {
                        self.next();
                    }
                    let name = self.name()?;
                    if self.is_word("of") {
                        self.next();
                        let object = self.primary()?;
                        Ok(Term::Nav {
                            name,
                            object: Box::new(object),
                            distinct,
                        })
                    } else if distinct {
                        self.fail("\"of\"")
                    } else {
                        Ok(Term::Var { name })
                    }
                }
                _ => self.fail("a value"),
            },
            _ => self.fail("a value"),
        }
    }

    /// Conditions: `and` and `or` are never mixed without parentheses.
    fn condition(&mut self) -> Result<Term, Error> {
        let first = self.clause()?;
        let (word, mut parts) = if self.is_word("and") {
            ("and", vec![first])
        } else if self.is_word("or") {
            ("or", vec![first])
        } else {
            return Ok(first);
        };
        while self.is_word(word) {
            self.next();
            parts.push(self.clause()?);
        }
        if self.is_word(if word == "and" { "or" } else { "and" }) {
            return Err(Error::at(
                self.pos(),
                "\"and\" and \"or\" are never mixed: group with parentheses",
            ));
        }
        Ok(if word == "and" {
            Term::All { parts }
        } else {
            Term::Any { parts }
        })
    }

    fn clause(&mut self) -> Result<Term, Error> {
        if self.is_word("not") {
            self.next();
            self.tok(Tok::LParen, "\"(\"")?;
            let part = self.condition()?;
            self.tok(Tok::RParen, "\")\"")?;
            return Ok(Term::Negation {
                part: Box::new(part),
            });
        }
        if *self.peek() == Tok::LParen && !self.paren_is_value() {
            self.next();
            let c = self.condition()?;
            self.tok(Tok::RParen, "\")\"")?;
            return Ok(c);
        }
        if self.is_word("there") {
            self.next();
            self.word("is")?;
            self.article()?;
            let (variable, class, list) = if self.is_upper() {
                let class = self.upper()?;
                self.word("within")?;
                let variable = variable(&class);
                (variable, Some(class), self.term()?)
            } else {
                let variable = self.name()?;
                self.word("of")?;
                (variable, None, self.term()?)
            };
            self.words("such that")?;
            let condition = self.condition()?;
            return Ok(Term::Exists {
                variable,
                class,
                list: Box::new(list),
                condition: Box::new(condition),
            });
        }
        let lhs = self.term()?;
        if self.is_word("has") {
            self.next();
            let present = if self.is_word("no") {
                self.next();
                false
            } else {
                self.article()?;
                true
            };
            let name = self.name()?;
            return Ok(Term::Has {
                object: Box::new(lhs),
                name,
                present,
            });
        }
        self.word("is")?;
        let relation = if self.is_word("equal") {
            self.words("equal to")?;
            Relation::Equal
        } else if self.is_word("not") {
            self.words("not equal to")?;
            Relation::NotEqual
        } else if self.is_word("less") {
            self.words("less than")?;
            Relation::Less
        } else if self.is_word("greater") {
            self.words("greater than")?;
            Relation::Greater
        } else if self.is_word("at") {
            self.next();
            if self.is_word("least") {
                self.next();
                Relation::AtLeast
            } else {
                self.word("most")?;
                Relation::AtMost
            }
        } else {
            return self.fail("a comparison (\"equal to\", \"less than\", \"at least\", ...)");
        };
        let rhs = self.term()?;
        Ok(Term::Compare {
            lhs: Box::new(lhs),
            relation,
            rhs: Box::new(rhs),
        })
    }
}

/// The canonical text of a transformation.
pub fn print(t: &Transformation) -> String {
    let mut s = format!(
        "Transformation {}, version {}, from {} to {}.\n",
        t.name,
        t.version,
        t.sources.join(" and "),
        t.target
    );
    desc(&mut s, &t.description, "");
    for d in &t.derived {
        s.push_str(&format!(
            "\nThe {} of {} {} {} {}.\n",
            words(&d.name),
            article(&d.class),
            d.class,
            if d.many { "are" } else { "is" },
            term(&d.value)
        ));
        desc(&mut s, &d.description, "");
    }
    for m in &t.mappings {
        let sources: Vec<String> = m
            .sources
            .iter()
            .map(|src| {
                let mut x = match &src.model {
                    Some(m) => format!("{} {} of {m}", article(&src.class), src.class),
                    None => format!("{} {}", article(&src.class), src.class),
                };
                if src.variable != variable(&src.class) {
                    x.push_str(&format!(" (the {})", words(&src.variable)));
                }
                x
            })
            .collect();
        s.push_str(&format!(
            "\nMake {} {}{} from {}:\n",
            article(&m.made),
            m.made,
            label_text(&m.label),
            sources.join(" and ")
        ));
        desc(&mut s, &m.description, "");
        for i in &m.items {
            s.push_str(&format!("  - {}: {}\n", words(&i.field), term(&i.value)));
            desc(&mut s, &i.description, "    ");
        }
    }
    s
}

fn article(class: &str) -> &'static str {
    if class.starts_with(['A', 'E', 'I', 'O', 'U']) {
        "an"
    } else {
        "a"
    }
}

fn desc(s: &mut String, d: &Option<String>, indent: &str) {
    if let Some(d) = d {
        for line in d.lines() {
            if line.is_empty() {
                s.push_str(&format!("{indent}>\n"));
            } else {
                s.push_str(&format!("{indent}> {line}\n"));
            }
        }
    }
}

fn term(t: &Term) -> String {
    match t {
        Term::Var { name } => format!("the {}", words(name)),
        Term::Nav {
            name,
            object,
            distinct,
        } => format!(
            "the {}{} of {}",
            if *distinct { "distinct " } else { "" },
            words(name),
            primary(object)
        ),
        Term::First { list } => format!("the first of {}", primary(list)),
        Term::Lookup { class, ids, each } => format!(
            "{} {class} identified by {}",
            if *each { "each" } else { "the" },
            primary(ids)
        ),
        Term::Each {
            variable,
            list,
            condition,
            key,
        } => {
            let mut s = format!("each {} of {}", words(variable), primary(list));
            if let Some(c) = condition {
                s.push_str(&format!(" such that {}", condition_text(c)));
            }
            if let Some(k) = key {
                s.push_str(&format!(" sorted by {}", primary(k)));
            }
            s
        }
        Term::Make {
            made,
            label,
            sources,
        } => {
            let s: Vec<String> = sources.iter().map(primary).collect();
            format!(
                "{} {made}{} from {}",
                article(made),
                label_text(label),
                s.join(", and ")
            )
        }
        Term::IntTerm { value } if *value < 0 => format!("negative {}", -value),
        Term::IntTerm { value } => value.to_string(),
        Term::TextTerm { value } => format!("\"{value}\""),
        Term::TruthTerm { value } => value.to_string(),
        Term::Nothing => "nothing".to_string(),
        Term::Join { parts } => parts
            .iter()
            .map(term)
            .collect::<Vec<_>>()
            .join(" followed by "),
        Term::Named { naming, text } => format!(
            "the {} of {}",
            match naming {
                Naming::SnakeCase => "snake case",
                Naming::KebabCase => "kebab case",
                Naming::Plural => "plural",
            },
            primary(text)
        ),
        Term::Cases {
            values,
            conditions,
            other,
        } => {
            let cases: Vec<String> = values
                .iter()
                .zip(conditions)
                .map(|(v, c)| format!("{} if {}", term(v), condition_text(c)))
                .collect();
            format!("({}, otherwise {})", cases.join(", "), term(other))
        }
        other => format!("whether {}", condition_text(other)),
    }
}

/// A value where a single value is read: a join in parentheses.
fn primary(t: &Term) -> String {
    match t {
        Term::Join { .. } => format!("({})", term(t)),
        _ => term(t),
    }
}

/// `, the key,` of a labelled mapping or make.
fn label_text(label: &Option<String>) -> String {
    label
        .as_ref()
        .map_or(String::new(), |l| format!(", the {},", words(l)))
}

fn condition_text(t: &Term) -> String {
    let clause = |c: &Term| match c {
        Term::All { .. } | Term::Any { .. } => format!("({})", condition_text(c)),
        _ => condition_text(c),
    };
    match t {
        Term::All { parts } => parts.iter().map(clause).collect::<Vec<_>>().join(" and "),
        Term::Any { parts } => parts.iter().map(clause).collect::<Vec<_>>().join(" or "),
        Term::Negation { part } => format!("not ({})", condition_text(part)),
        Term::Has {
            object,
            name,
            present,
        } => format!(
            "{} has {} {}",
            term(object),
            if *present {
                article_lower(&words(name))
            } else {
                "no"
            },
            words(name)
        ),
        Term::Compare { lhs, relation, rhs } => format!(
            "{} is {} {}",
            term(lhs),
            match relation {
                Relation::Equal => "equal to",
                Relation::NotEqual => "not equal to",
                Relation::Less => "less than",
                Relation::Greater => "greater than",
                Relation::AtLeast => "at least",
                Relation::AtMost => "at most",
            },
            term(rhs)
        ),
        Term::Exists {
            variable,
            class,
            list,
            condition,
        } => match class {
            Some(c) => format!(
                "there is {} {c} within {} such that {}",
                article(c),
                term(list),
                condition_text(condition)
            ),
            None => format!(
                "there is {} {} of {} such that {}",
                article_lower(&words(variable)),
                words(variable),
                term(list),
                condition_text(condition)
            ),
        },
        other => term(other),
    }
}

fn article_lower(w: &str) -> &'static str {
    if w.starts_with(['a', 'e', 'i', 'o', 'u']) {
        "an"
    } else {
        "a"
    }
}
