//! Recursive-descent parser for `.tuml`, one function per production of
//! `model/grammar/tuml.ebnf`. Produces an unresolved syntax tree; names are
//! resolved to IR ids afterwards (`resolve.rs`). No backtracking: every
//! decision is made from the next token(s), with one bounded scan to tell a
//! parenthesized condition from a parenthesized value.

use super::Error;
use super::lexer::{Pos, Tok, Token};

/// Words that end a name, so they cannot appear inside one.
pub const RESERVED: &[&str] = &[
    "a",
    "an",
    "the",
    "is",
    "not",
    "and",
    "or",
    "plus",
    "minus",
    "times",
    "negative",
    "to",
    "if",
    "then",
    "with",
    "set",
    "on",
    "true",
    "false",
    "such",
    "contains",
    "gives",
    "otherwise",
    "before",
    "through",
    "starts",
    "has",
    "have",
    // Accepted phrases of one word, read as `is equal to` and `is greater
    // than` wherever they stand (step 29c).
    "equals",
    "exceeds",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ident {
    pub text: String,
    pub pos: Pos,
}

/// A multi-word lowercase name, e.g. `item count`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Name {
    pub words: Vec<String>,
    pub pos: Pos,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Document {
    pub name: Ident,
    pub version: i64,
    /// `uses Catalog and Payments`: the models this one depends on.
    pub uses: Vec<Ident>,
    /// `and the library Stripe`: the libraries it uses.
    pub libraries: Vec<Ident>,
    pub description: Option<String>,
    pub decls: Vec<Decl>,
    /// The line each declaration starts on, as parsed (patches that change
    /// `decls` leave it behind): tools that edit a text cut it here, never
    /// where a canonical print would put a declaration.
    pub lines: Vec<u32>,
}

/// What an element defined in code is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CodeDeclKind {
    Type,
    Operation,
}

/// An enumeration value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LiteralDecl {
    pub name: Ident,
    pub description: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Decl {
    Enum {
        name: Ident,
        literals: Vec<LiteralDecl>,
        description: Option<String>,
    },
    Class {
        name: Ident,
        is_abstract: bool,
        superclass: Option<Ident>,
        attrs: Vec<AttrDecl>,
        description: Option<String>,
    },
    Rule {
        name: String,
        name_pos: Pos,
        context: Ident,
        condition: Expr,
        description: Option<String>,
    },
    StateMachine {
        name: Ident,
        context: Ident,
        states: Vec<StateDecl>,
        transitions: Vec<TransitionDecl>,
        description: Option<String>,
    },
    Association {
        name: Ident,
        ends: Vec<EndDecl>,
        description: Option<String>,
    },
    /// `A Basket is defined in code.`, `Operation place order is defined in
    /// code.`: an element known only at the structure level. A symbol that is
    /// not a valid name is written in quotes (`Operation "get_or_create" …`).
    Code {
        kind: CodeDeclKind,
        /// The name as written: a type name, the words of an operation name
        /// joined by spaces, or the quoted symbol.
        name: String,
        quoted: bool,
        pos: Pos,
        description: Option<String>,
        /// `An Attribute is defined in Qed.`: declared by another model,
        /// named here before it is known (step 32a); `None`: in code.
        model: Option<Ident>,
    },
    /// `Operation NAME with P (T) and … gives T [or refuses].`: a bridge,
    /// known only by its contract; with `:` and cases, a library operation.
    Operation {
        name: Name,
        params: Vec<ParamDecl>,
        /// What it gives; named `result`.
        result: ParamDecl,
        refuses: bool,
        description: Option<String>,
        cases: Vec<CaseDecl>,
    },
    Query(Box<QueryDecl>),
    Requirement(Box<RequirementDecl>),
    /// `The NAME of a CLASS is VALUE.`: a derived value.
    Derived {
        name: Name,
        context: Ident,
        value: Expr,
        description: Option<String>,
    },
}

/// `Requirement "NAME" [for a CLASS][, refining "P" and …]:` then the model
/// elements that meet it, one per line; `.` when nothing meets it yet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RequirementDecl {
    pub name: String,
    pub name_pos: Pos,
    /// `for a Pump`: the class whose rules, attributes, states and
    /// transitions the items name.
    pub context: Option<Ident>,
    /// `refining "safe infusion"`: the requirements this one details.
    pub refines: Vec<(String, Pos)>,
    pub items: Vec<TraceItem>,
    pub description: Option<String>,
}

/// A model element that meets a requirement, as a requirement names it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TraceItem {
    /// `Pump`: a class, an enumeration or an association.
    Element(Ident),
    /// `the delivered`: an attribute of the requirement's class.
    Attribute(Name),
    /// `Rule "within limit"`.
    Rule(String, Pos),
    /// `State machine Infusion`.
    StateMachine(Ident),
    /// `state Alarm`.
    State(Ident),
    /// `on dose, Running becomes Running`.
    Transition {
        event: Name,
        /// `after 30 seconds, …`: the milliseconds of a timed transition.
        after: Option<i64>,
        source: Ident,
        target: Ident,
        pos: Pos,
    },
    /// `operation median`.
    Operation(Name),
    /// `query high readings`.
    Query(Name),
}

/// `Query NAME [for a CLASS] [with P (T) and …]: RESULT.`: a question about
/// the objects of the model.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QueryDecl {
    pub name: Name,
    /// `for a Sampler`: the class whose list is read.
    pub context: Option<Ident>,
    pub params: Vec<ParamDecl>,
    /// `the [distinct] NAME of each …`.
    pub projection: Option<Name>,
    pub distinct: bool,
    /// `each Order`: a finder's class.
    pub selects: Option<Ident>,
    /// `each reading of the readings`: the element, then the list.
    pub element: Option<Name>,
    pub list: Option<Name>,
    pub condition: Option<Expr>,
    pub description: Option<String>,
}

/// `- VALUE if CONDITION`, `- refuses otherwise`: a case of a library
/// operation's body.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CaseDecl {
    /// None: `otherwise`.
    pub condition: Option<Expr>,
    /// None: `refuses`.
    pub result: Option<Expr>,
    pub pos: Pos,
}

/// A patch: changes to one model, written in the same language.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Patch {
    pub model: Ident,
    pub version: i64,
    pub ops: Vec<Op>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Op {
    /// `Add:` declarations; merged into existing elements of the same name.
    Add(Vec<Decl>),
    /// `Replace:` declarations; each replaces the existing element of the same name.
    Replace(Vec<Decl>),
    /// `Remove Customer.`: a class (with its rules and state machine), an
    /// enumeration or an association.
    RemoveElement(Ident),
    /// `Remove operation parse level.`
    RemoveOperation(Name),
    /// `Remove query large orders.`
    RemoveQuery(Name),
    /// `Remove requirement "never overdose".`
    RemoveRequirement(String, Pos),
    /// `Remove from an Order:` / `Remove from a Currency:` followed by items.
    RemoveFromType { ty: Ident, items: Vec<TypeItem> },
    /// `Remove from state machine Lifecycle for an Order:` followed by items.
    RemoveFromMachine {
        machine: Ident,
        context: Ident,
        items: Vec<MachineItem>,
    },
    /// `Move State, Transition and StateMachine to Machines.` and, for a
    /// new model, its description (step 32b): classes, enumerations and
    /// associations go to another model of the directory, which this one
    /// then uses. It changes two models, so it is a patch of its own.
    Move {
        names: Vec<Ident>,
        to: Ident,
        description: Option<String>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TypeItem {
    Attribute(Name),
    Rule(String, Pos),
    Literal(Ident),
    StateMachine(Ident),
    /// `- the room`: a derived value of the class.
    Derived(Name),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MachineItem {
    /// A state, together with every transition into or out of it.
    State(Ident),
    /// A transition, written as in the model without condition and effects.
    Transition {
        event: Name,
        /// `after 30 seconds, …`: the milliseconds of a timed transition.
        after: Option<i64>,
        source: Ident,
        target: Ident,
        pos: Pos,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mult {
    One,
    Optional,
    List,
    OneOrMore,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TypeSpec {
    pub mult: Mult,
    /// `list of at most N`: the most elements a list holds.
    pub max: Option<i64>,
    pub reference: bool,
    pub ty: Ident,
    /// `text of at most N characters`.
    pub length: Option<i64>,
}

/// `from MIN to MAX`: inclusive integer bounds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RangeDecl {
    pub min: i64,
    pub max: i64,
    pub pos: Pos,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AttrDecl {
    pub name: Name,
    pub spec: TypeSpec,
    pub range: Option<RangeDecl>,
    /// `initially VALUE`.
    pub initial: Option<Expr>,
    pub description: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParamDecl {
    pub name: Name,
    pub ty: Ident,
    pub range: Option<RangeDecl>,
    /// `text of at most N characters`.
    pub length: Option<i64>,
    /// `list of at most N ...`: operations only.
    pub capacity: Option<i64>,
}

/// `set the TARGET to the result of OPERATION with (ARG, …) [or refuse]`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CallDecl {
    pub target: Name,
    pub operation: Name,
    pub args: Vec<Expr>,
    pub refuse: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StateDecl {
    pub name: Ident,
    pub initial: bool,
    pub is_final: bool,
    pub description: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransitionDecl {
    pub event: Name,
    /// `after 30 seconds, …`: a timed transition, its milliseconds; its
    /// event is `time passes`.
    pub after: Option<i64>,
    pub params: Vec<ParamDecl>,
    pub source: Ident,
    pub target: Ident,
    pub guard: Option<Expr>,
    pub effects: Vec<(Name, Expr)>,
    /// `add VALUE to the LIST` (a value) and `clear the LIST` (none).
    pub updates: Vec<(Name, Option<Expr>)>,
    /// `set the X to the result of …`.
    pub calls: Vec<CallDecl>,
    /// `, afterwards CONDITION`: the postcondition.
    pub afterwards: Option<Expr>,
    pub pos: Pos,
    pub description: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EndDecl {
    pub name: Name,
    pub mult: Mult,
    pub participant: Ident,
    pub description: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinOp {
    Plus,
    Minus,
    Times,
    Eq,
    Ne,
    Gt,
    Lt,
    Ge,
    Le,
    And,
    Or,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Expr {
    Number(String, Pos),
    Text(String),
    Bool(bool),
    /// An enumeration value such as `EUR`.
    Upper(Ident),
    /// `the <name>`: an attribute or an event parameter.
    The(Name),
    /// `the <name> before the event`: an attribute's value before the event,
    /// in a postcondition.
    Before(Name),
    Negative(Box<Expr>),
    Not(Box<Expr>),
    Binary(BinOp, Box<Expr>, Box<Expr>),
    /// `the number of the LIST`.
    Count(Name),
    /// `the sum of the LIST`.
    Sum(Name),
    /// `the largest of the readings` (true) or `the smallest of …` (false).
    Extreme(bool, Name),
    /// `the source of the transition`: an attribute of an object reached
    /// from this one.
    Member(Name, Box<Expr>),
    /// `the length of VALUE`.
    Length(Box<Expr>),
    /// `TEXT contains PART`.
    Contains(Box<Expr>, Box<Expr>),
    /// `the upper of the multiplicity is absent` (false) or `… is present`.
    Presence(Box<Expr>, bool),
    /// `the name starts with a capital letter`, `… has only letters and digits`.
    TextTest(Box<Expr>, crate::ir::TextShape),
    /// `VALUE is reachable from ORIGIN through the EDGES from the SOURCE to
    /// the TARGET`.
    Reachable(Box<Expr>, Box<Expr>, Name, Name, Name),
    /// `no two LIST [such that FILTER] have the same KEY [and the same …]`;
    /// each key is a path of names, the attribute first (31a).
    Distinct(Name, Option<Box<Expr>>, Vec<Vec<Name>>),
    /// `the doses is empty` (true) or `… is not empty` (false): a list
    /// without elements or a text without characters (step 29e).
    Empty(Box<Expr>, bool),
    /// `its NAME`: the NAME of the element of the innermost quantifier, or
    /// the object's own NAME when there is none (step 29e).
    Its(Name),
    /// `there is a VAR of the LIST such that CONDITION`. An empty LIST is
    /// the list whose elements are VARs (`some state is final`, step 29e).
    Exists(Name, Name, Box<Expr>),
    /// `for each VAR of the LIST, CONDITION`.
    ForAll(Name, Name, Box<Expr>),
    /// `for each end of the ends of the association, …` (true) or `there is
    /// an end of the ends of the association such that …` (false).
    ElementsOf(bool, Name, Name, Box<Expr>, Box<Expr>),
    /// `(VALUE if CONDITION, otherwise VALUE)`: the condition, the chosen
    /// value, the other.
    Choice(Box<Expr>, Box<Expr>, Box<Expr>),
}

pub fn parse(tokens: &[Token]) -> Result<Document, Error> {
    Parser::new(tokens, false).document()
}

pub fn parse_patch(tokens: &[Token]) -> Result<Patch, Error> {
    Parser::new(tokens, false).patch()
}

/// Parse a patch, recovering after an error in an operation: every error, in
/// order, and the patch of the operations that parse (`None` when the header
/// itself is wrong).
pub fn parse_patch_recovering(tokens: &[Token]) -> (Option<Patch>, Vec<Error>) {
    let mut p = Parser::new(tokens, true);
    match p.patch() {
        Ok(patch) => (Some(patch), p.errors),
        Err(e) => {
            p.errors.push(e);
            (None, p.errors)
        }
    }
}

/// Parse a model, recovering after an error in a declaration: every error,
/// in order, and the document of the declarations that parse (`None` when
/// the header itself is wrong).
pub fn parse_recovering(tokens: &[Token]) -> (Option<Document>, Vec<Error>) {
    let mut p = Parser::new(tokens, true);
    match p.document() {
        Ok(doc) => (Some(doc), p.errors),
        Err(e) => {
            p.errors.push(e);
            (None, p.errors)
        }
    }
}

/// What may come at the end of `tokens` (the text up to a cursor): the words,
/// symbols and kinds of names the grammar allows there, in the order the
/// parser tries them. Empty if the parser stops before the end.
pub fn expected_at_end(tokens: &[Token], patch: bool) -> Vec<Expected> {
    let mut p = Parser::new(tokens, !patch);
    let _ = if patch {
        p.patch().map(|_| ())
    } else {
        p.document().map(|_| ())
    };
    let probes = p.probes.into_inner();
    if probes.0 == tokens.len() - 1 {
        probes.1
    } else {
        Vec::new()
    }
}

/// Something the grammar allows at a position.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Expected {
    /// A fixed word: `becomes`, `Rule`, `initially`.
    Word(String),
    /// A symbol: `:`, `,`, `.`, `(`, `)`, `-`.
    Symbol(&'static str),
    /// A name starting with a capital letter (`what`: "a class name", ...).
    Upper(String),
    /// A name of lowercase words (`what`: "an attribute name", ...).
    Name(String),
    /// The end of the text.
    End,
}

struct Parser<'t> {
    tokens: &'t [Token],
    i: usize,
    /// The furthest token index probed, and what was tried there.
    probes: std::cell::RefCell<(usize, Vec<Expected>)>,
    /// Recover after an error in a declaration (models only).
    recover: bool,
    errors: Vec<Error>,
}

fn describe(tok: &Tok) -> String {
    match tok {
        Tok::Word(w) => format!("\"{w}\""),
        Tok::Number(n) => format!("the number {n}"),
        Tok::Str(_) => "text in quotes".into(),
        Tok::Colon => "\":\"".into(),
        Tok::Comma => "\",\"".into(),
        Tok::Period => "\".\"".into(),
        Tok::LParen => "\"(\"".into(),
        Tok::RParen => "\")\"".into(),
        Tok::Dash => "\"-\"".into(),
        Tok::Description(_) => "a description (\">\")".into(),
        Tok::Eof => "the end of the file".into(),
    }
}

fn is_upper(w: &str) -> bool {
    w.starts_with(|c: char| c.is_ascii_uppercase())
}

fn is_name_word(w: &str) -> bool {
    w.starts_with(|c: char| c.is_ascii_lowercase()) && !RESERVED.contains(&w)
}

impl<'t> Parser<'t> {
    fn new(tokens: &'t [Token], recover: bool) -> Self {
        Parser {
            tokens,
            i: 0,
            probes: std::cell::RefCell::new((0, Vec::new())),
            recover,
            errors: Vec::new(),
        }
    }
    /// Note that `e` was tried at token `index`.
    fn probe(&self, index: usize, e: Expected) {
        let index = index.min(self.tokens.len() - 1);
        let mut p = self.probes.borrow_mut();
        if index > p.0 {
            *p = (index, Vec::new());
        }
        if index == p.0 && !p.1.contains(&e) {
            p.1.push(e);
        }
    }
    /// Whether the next token is `t` (a symbol or the end).
    fn at(&self, t: &Tok) -> bool {
        let e = match t {
            Tok::Colon => Expected::Symbol(":"),
            Tok::Comma => Expected::Symbol(","),
            Tok::Period => Expected::Symbol("."),
            Tok::LParen => Expected::Symbol("("),
            Tok::RParen => Expected::Symbol(")"),
            Tok::Dash => Expected::Symbol("-"),
            Tok::Eof => Expected::End,
            _ => return self.peek() == t,
        };
        self.probe(self.i, e);
        self.peek() == t
    }
    fn peek(&self) -> &Tok {
        &self.tokens[self.i].tok
    }
    fn peek_at(&self, k: usize) -> &Tok {
        &self.tokens[(self.i + k).min(self.tokens.len() - 1)].tok
    }
    fn pos(&self) -> Pos {
        self.tokens[self.i].pos
    }
    fn bump(&mut self) -> &Token {
        let t = &self.tokens[self.i];
        if self.i + 1 < self.tokens.len() {
            self.i += 1;
        }
        t
    }
    fn is_word(&self, w: &str) -> bool {
        self.probe(self.i, Expected::Word(w.to_string()));
        matches!(self.peek(), Tok::Word(x) if x == w)
    }
    fn is_word_at(&self, k: usize, w: &str) -> bool {
        self.probe(self.i + k, Expected::Word(w.to_string()));
        matches!(self.peek_at(k), Tok::Word(x) if x == w)
    }
    fn eat_word(&mut self, w: &str) -> bool {
        let yes = self.is_word(w);
        if yes {
            self.bump();
        }
        yes
    }
    fn error<T>(&self, expected: &str) -> Result<T, Error> {
        Err(self.error_value(expected))
    }
    /// The error at the current token, with what was expected there.
    fn error_value(&self, expected: &str) -> Error {
        let mut e = self.error_text(expected);
        let probes = self.probes.borrow();
        if probes.0 == self.i {
            e.expected = probes.1.clone();
        }
        e
    }
    fn error_text(&self, expected: &str) -> Error {
        if matches!(self.peek(), Tok::Description(_)) {
            return Error::at(
                self.pos(),
                format!(
                    "expected {expected}, found a description: a description (\">\") goes right after the line of the element it describes (for a rule, after its condition)"
                ),
            );
        }
        Error::at(
            self.pos(),
            format!("expected {expected}, found {}", describe(self.peek())),
        )
    }
    fn word(&mut self, w: &str) -> Result<(), Error> {
        if self.eat_word(w) {
            Ok(())
        } else {
            self.error(&format!("\"{w}\""))
        }
    }
    fn punct(&mut self, t: Tok) -> Result<(), Error> {
        if self.at(&t) {
            self.bump();
            Ok(())
        } else {
            self.error(&describe(&t))
        }
    }
    fn upper(&mut self, what: &str) -> Result<Ident, Error> {
        self.probe(self.i, Expected::Upper(what.to_string()));
        let pos = self.pos();
        match self.peek().clone() {
            Tok::Word(w) if is_upper(&w) => {
                self.bump();
                Ok(Ident { text: w, pos })
            }
            _ => self.error(&format!("{what} starting with a capital letter")),
        }
    }
    fn name(&mut self, what: &str) -> Result<Name, Error> {
        self.probe(self.i, Expected::Name(what.to_string()));
        let pos = self.pos();
        let mut words = Vec::new();
        while let Tok::Word(w) = self.peek() {
            if !is_name_word(w) {
                break;
            }
            words.push(w.clone());
            self.bump();
        }
        if words.is_empty() {
            return self.error(what);
        }
        Ok(Name { words, pos })
    }
    /// An optional description token.
    fn description(&mut self) -> Option<String> {
        match self.peek().clone() {
            Tok::Description(text) => {
                self.bump();
                Some(text)
            }
            _ => None,
        }
    }

    fn article(&mut self) -> Result<(), Error> {
        if self.eat_word("A") || self.eat_word("An") {
            Ok(())
        } else {
            self.error("\"A\" or \"An\"")
        }
    }
    fn lower_article(&mut self) -> Result<(), Error> {
        if self.eat_word("a") || self.eat_word("an") {
            Ok(())
        } else {
            self.error("\"a\" or \"an\"")
        }
    }

    fn document(&mut self) -> Result<Document, Error> {
        self.word("Model")?;
        let name = self.upper("a model name")?;
        self.punct(Tok::Comma)?;
        self.word("version")?;
        let version = self.version(&name)?;
        let (uses, libraries) = if self.at(&Tok::Comma) {
            self.bump();
            self.uses()?
        } else {
            (Vec::new(), Vec::new())
        };
        self.punct(Tok::Period)?;
        let description = self.description();
        let mut decls = Vec::new();
        let mut lines = Vec::new();
        loop {
            // Notes what may start a declaration, for completion.
            let _ = self.starts_declaration();
            if self.at(&Tok::Eof) {
                break;
            }
            let start = self.i;
            match self.declaration() {
                Ok(d) => {
                    lines.push(self.tokens[start].pos.line);
                    decls.push(d);
                }
                Err(e) if self.recover => {
                    self.errors.push(e);
                    if *self.peek() == Tok::Eof {
                        // Nothing left to resume at (and what the end
                        // allows stays as the error found it).
                        self.mark_skipped(start);
                        break;
                    }
                    self.skip_declaration();
                    self.mark_skipped(start);
                }
                Err(e) => return Err(e),
            }
        }
        Ok(Document {
            name,
            version,
            uses,
            libraries,
            description,
            decls,
            lines,
        })
    }

    /// `uses A, B and C and the libraries X and Y` (models, then libraries;
    /// either may be absent, not both).
    fn uses(&mut self) -> Result<(Vec<Ident>, Vec<Ident>), Error> {
        self.word("uses")?;
        let (mut models, mut libraries) = (Vec::new(), Vec::new());
        loop {
            if self.eat_word("the") {
                if !self.eat_word("library") {
                    self.word("libraries")?;
                }
                loop {
                    libraries.push(self.upper("a library name")?);
                    if self.at(&Tok::Comma) || self.is_word("and") {
                        self.bump();
                    } else {
                        break;
                    }
                }
                break;
            }
            models.push(self.upper("a model name, or \"the library\"")?);
            if self.at(&Tok::Comma) || self.is_word("and") {
                self.bump();
            } else {
                break;
            }
        }
        Ok((models, libraries))
    }

    /// `is defined in code.` and the description after it.
    fn defined_in_code(
        &mut self,
        kind: CodeDeclKind,
        name: String,
        quoted: bool,
        pos: Pos,
    ) -> Result<Decl, Error> {
        self.word("is")?;
        self.word("defined")?;
        self.word("in")?;
        // A type of another model (a capitalised name), or code.
        let model = if kind == CodeDeclKind::Type
            && !quoted
            && matches!(self.peek(), Tok::Word(w) if is_upper(w))
        {
            Some(self.upper("a model name")?)
        } else {
            self.word("code")?;
            None
        };
        self.punct(Tok::Period)?;
        Ok(Decl::Code {
            kind,
            name,
            quoted,
            pos,
            description: self.description(),
            model,
        })
    }

    /// Skip to the next declaration: a word at the start of a line, after at
    /// least one token.
    fn skip_declaration(&mut self) {
        let start = self.i;
        while *self.peek() != Tok::Eof {
            let t = &self.tokens[self.i];
            if self.i > start && t.pos.column == 1 && matches!(t.tok, Tok::Word(_)) {
                break;
            }
            self.bump();
        }
    }

    /// Skip to the next patch operation: `Add`, `Replace` or `Remove` at the
    /// start of a line, after the one that failed (which began at `begin`).
    fn skip_operation(&mut self, begin: usize) {
        while *self.peek() != Tok::Eof {
            let t = &self.tokens[self.i];
            if self.i > begin
                && t.pos.column == 1
                && matches!(&t.tok, Tok::Word(w) if ["Add", "Replace", "Remove", "Move"].contains(&w.as_str()))
            {
                break;
            }
            self.bump();
        }
    }

    fn version(&mut self, after: &Ident) -> Result<i64, Error> {
        match self.peek().clone() {
            Tok::Number(n) if !n.contains('.') => {
                self.bump();
                n.parse()
                    .map_err(|_| Error::at(after.pos, "version number too large"))
            }
            _ => self.error("a whole version number"),
        }
    }

    fn patch(&mut self) -> Result<Patch, Error> {
        self.word("Patch")?;
        self.word("for")?;
        let model = self.upper("a model name")?;
        self.punct(Tok::Comma)?;
        self.word("version")?;
        let version = self.version(&model)?;
        self.punct(Tok::Period)?;
        let mut ops = Vec::new();
        loop {
            let begin = self.i;
            match self.operation() {
                Ok(op) => ops.push(op),
                Err(e) if self.recover => {
                    self.errors.push(e);
                    self.skip_operation(begin);
                    self.mark_skipped(begin);
                }
                Err(e) => return Err(e),
            }
            if self.at(&Tok::Eof) {
                break;
            }
        }
        Ok(Patch {
            model,
            version,
            ops,
        })
    }

    fn starts_declaration(&self) -> bool {
        [
            "A",
            "An",
            "Rule",
            "State",
            "Association",
            "Operation",
            "Query",
            "Requirement",
            "The",
        ]
        .iter()
        .any(|w| self.is_word(w))
    }

    fn declarations(&mut self) -> Result<Vec<Decl>, Error> {
        self.punct(Tok::Colon)?;
        let mut decls = vec![self.declaration_in(false)?];
        while self.starts_declaration() {
            decls.push(self.declaration_in(false)?);
        }
        Ok(decls)
    }

    fn operation(&mut self) -> Result<Op, Error> {
        if self.eat_word("Add") {
            return Ok(Op::Add(self.declarations()?));
        }
        if self.eat_word("Replace") {
            return Ok(Op::Replace(self.declarations()?));
        }
        if self.eat_word("Move") {
            let mut names = vec![self.upper("the name of a class, enumeration or association")?];
            while self.at(&Tok::Comma) || self.is_word("and") {
                self.bump();
                names.push(self.upper("the name of a class, enumeration or association")?);
            }
            self.word("to")?;
            let to = self.upper("a model name")?;
            self.punct(Tok::Period)?;
            let description = self.description();
            return Ok(Op::Move {
                names,
                to,
                description,
            });
        }
        if !self.eat_word("Remove") {
            return self.error("\"Add:\", \"Replace:\", \"Remove\" or \"Move\"");
        }
        if self.eat_word("operation") {
            let name = self.name("an operation name")?;
            self.punct(Tok::Period)?;
            return Ok(Op::RemoveOperation(name));
        }
        if self.eat_word("query") {
            let name = self.name("a query name")?;
            self.punct(Tok::Period)?;
            return Ok(Op::RemoveQuery(name));
        }
        if self.eat_word("requirement") {
            let pos = self.pos();
            let name = self.requirement_name()?;
            self.punct(Tok::Period)?;
            return Ok(Op::RemoveRequirement(name, pos));
        }
        if !self.eat_word("from") {
            let name = self.upper("the name of a class, enumeration or association")?;
            self.punct(Tok::Period)?;
            return Ok(Op::RemoveElement(name));
        }
        if self.eat_word("state") {
            self.word("machine")?;
            let machine = self.upper("a state machine name")?;
            self.word("for")?;
            self.lower_article()?;
            let context = self.upper("a type name")?;
            self.punct(Tok::Colon)?;
            let mut items = Vec::new();
            loop {
                self.punct(Tok::Dash)?;
                items.push(self.machine_item()?);
                if !self.at(&Tok::Dash) {
                    break;
                }
            }
            return Ok(Op::RemoveFromMachine {
                machine,
                context,
                items,
            });
        }
        self.lower_article()?;
        let ty = self.upper("a type name")?;
        self.punct(Tok::Colon)?;
        let mut items = Vec::new();
        loop {
            self.punct(Tok::Dash)?;
            items.push(self.type_item()?);
            if !self.at(&Tok::Dash) {
                break;
            }
        }
        Ok(Op::RemoveFromType { ty, items })
    }

    fn type_item(&mut self) -> Result<TypeItem, Error> {
        if self.eat_word("Rule") {
            let pos = self.pos();
            return match self.peek().clone() {
                Tok::Str(s) => {
                    self.bump();
                    Ok(TypeItem::Rule(s, pos))
                }
                _ => self.error("the rule name in quotes"),
            };
        }
        if self.eat_word("the") {
            return Ok(TypeItem::Derived(self.name("a derived value name")?));
        }
        if self.is_word("State") && self.is_word_at(1, "machine") {
            self.bump();
            self.bump();
            return Ok(TypeItem::StateMachine(self.upper("a state machine name")?));
        }
        if matches!(self.peek(), Tok::Word(w) if is_upper(w)) {
            return Ok(TypeItem::Literal(self.upper("an enumeration value")?));
        }
        Ok(TypeItem::Attribute(self.name(
            "an attribute name, \"the\" derived value, \"Rule\" \"name\", \"State machine\" Name or an enumeration value",
        )?))
    }

    fn machine_item(&mut self) -> Result<MachineItem, Error> {
        if self.eat_word("state") {
            return Ok(MachineItem::State(self.upper("a state name")?));
        }
        let pos = self.pos();
        let (event, after) = self.trigger()?;
        self.punct(Tok::Comma)?;
        let source = self.upper("a state name")?;
        self.word("becomes")?;
        let target = self.upper("a state name")?;
        Ok(MachineItem::Transition {
            event,
            after,
            source,
            target,
            pos,
        })
    }

    fn declaration(&mut self) -> Result<Decl, Error> {
        self.declaration_in(true)
    }

    /// `full`: a complete declaration as in a model. In a patch (`full` false),
    /// a state machine may omit its states line when only transitions are added.
    fn declaration_in(&mut self, full: bool) -> Result<Decl, Error> {
        if self.is_word("A") || self.is_word("An") {
            self.enum_or_class()
        } else if self.is_word("Rule") {
            self.rule()
        } else if self.is_word("State") {
            self.statemachine(full)
        } else if self.is_word("Association") {
            self.association()
        } else if self.is_word("Operation") {
            self.operation_decl()
        } else if self.is_word("Query") {
            self.query()
        } else if self.is_word("Requirement") {
            self.requirement()
        } else if self.is_word("The") {
            self.derived()
        } else {
            self.error(
                "a declaration (\"A\", \"An\", \"Rule\", \"State machine\", \"Association\", \"Operation\", \"Query\", \"Requirement\" or \"The\")",
            )
        }
    }

    /// The name of a requirement in quotes: words of letters, digits and
    /// hyphens separated by single spaces (`"SRS-12 never overdose"`).
    fn requirement_name(&mut self) -> Result<String, Error> {
        let pos = self.pos();
        let name = match self.peek().clone() {
            Tok::Str(s) => {
                self.bump();
                s
            }
            _ => return self.error("the requirement name in quotes"),
        };
        let ok = !name.is_empty()
            && name.split(' ').all(|w| {
                w.starts_with(|c: char| c.is_ascii_alphanumeric())
                    && w.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
            });
        if !ok {
            return Err(Error::at(
                pos,
                "a requirement name is words of letters, digits and hyphens separated by single spaces",
            ));
        }
        Ok(name)
    }

    /// `Requirement "NAME" [for a CLASS][, refining "P" and "Q"]` then `.`,
    /// or `:` and the elements that meet it.
    fn requirement(&mut self) -> Result<Decl, Error> {
        self.word("Requirement")?;
        let name_pos = self.pos();
        let name = self.requirement_name()?;
        let context = if self.eat_word("for") {
            self.lower_article()?;
            Some(self.upper("a class name")?)
        } else if self.recover && (self.is_word("a") || self.is_word("an")) {
            // `for` left out (`Requirement "X" a Pump:`): reported, and the
            // rest read as if it were there, so the items are checked too.
            self.probe(self.i, Expected::Word("for".into()));
            let e = self.error_value("\"for\"");
            self.errors.push(e);
            self.lower_article()?;
            Some(self.upper("a class name")?)
        } else {
            None
        };
        let mut refines = Vec::new();
        if self.at(&Tok::Comma) {
            self.bump();
            self.word("refining")?;
            loop {
                let pos = self.pos();
                refines.push((self.requirement_name()?, pos));
                if !self.eat_word("and") {
                    break;
                }
            }
        }
        let mut items = Vec::new();
        let description;
        if self.at(&Tok::Period) {
            self.bump();
            description = self.description();
        } else {
            self.punct(Tok::Colon)?;
            description = self.description();
            loop {
                // Each item recovers on its own, as transitions do.
                let start = self.i;
                let item = self.punct(Tok::Dash).and_then(|()| self.trace_item());
                match item {
                    Ok(item) => items.push(item),
                    Err(e) if self.recover && start < self.i && *self.peek() != Tok::Eof => {
                        self.errors.push(e);
                        self.skip_item(start);
                        self.mark_skipped(start);
                    }
                    Err(e) => return Err(e),
                }
                if !self.at(&Tok::Dash) {
                    break;
                }
            }
        }
        Ok(Decl::Requirement(Box::new(RequirementDecl {
            name,
            name_pos,
            context,
            refines,
            items,
            description,
        })))
    }

    fn trace_item(&mut self) -> Result<TraceItem, Error> {
        if self.eat_word("Rule") {
            let pos = self.pos();
            return match self.peek().clone() {
                Tok::Str(s) => {
                    self.bump();
                    Ok(TraceItem::Rule(s, pos))
                }
                _ => self.error("the rule name in quotes"),
            };
        }
        if self.is_word("State") && self.is_word_at(1, "machine") {
            self.bump();
            self.bump();
            return Ok(TraceItem::StateMachine(self.upper("a state machine name")?));
        }
        if self.eat_word("state") {
            return Ok(TraceItem::State(self.upper("a state name")?));
        }
        if self.is_word("on") || self.is_word("after") {
            let pos = self.pos();
            let (event, after) = self.trigger()?;
            self.punct(Tok::Comma)?;
            let source = self.upper("a state name")?;
            self.word("becomes")?;
            let target = self.upper("a state name")?;
            return Ok(TraceItem::Transition {
                event,
                after,
                source,
                target,
                pos,
            });
        }
        if self.eat_word("operation") {
            return Ok(TraceItem::Operation(self.name("an operation name")?));
        }
        if self.eat_word("query") {
            return Ok(TraceItem::Query(self.name("a query name")?));
        }
        if self.eat_word("the") {
            return Ok(TraceItem::Attribute(self.name("an attribute name")?));
        }
        if matches!(self.peek(), Tok::Word(w) if is_upper(w)) {
            return Ok(TraceItem::Element(
                self.upper("a class, enumeration or association")?,
            ));
        }
        self.error(
            "an element that meets the requirement (a class, \"the\" attribute, \"Rule\", \"State machine\", \"state\", \"on\" event, \"operation\" or \"query\")",
        )
    }

    /// Lowercase words up to `of` (not included): a name in a query's result.
    fn name_before_of(&mut self, what: &str) -> Result<Name, Error> {
        self.probe(self.i, Expected::Name(what.to_string()));
        let pos = self.pos();
        let mut words = Vec::new();
        while let Tok::Word(w) = self.peek() {
            if !is_name_word(w) || w == "of" {
                break;
            }
            words.push(w.clone());
            self.bump();
        }
        if words.is_empty() {
            return self.error(what);
        }
        Ok(Name { words, pos })
    }

    /// `Query NAME [for a CLASS] [with P (T) and …]:` then `[the [distinct]
    /// NAME of] each (CLASS | NAME of the NAME) [such that CONDITION].`
    fn query(&mut self) -> Result<Decl, Error> {
        self.word("Query")?;
        let mut name = self.name("a query name")?;
        // `for` ends the name when a class follows: `… for a Sampler`.
        let context = if name.words.len() > 1
            && name.words.last().is_some_and(|w| w == "for")
            && (self.is_word("a") || self.is_word("an"))
        {
            name.words.pop();
            self.lower_article()?;
            Some(self.upper("a class name")?)
        } else {
            // An article here follows a missing `for` (`… readings a Sampler`).
            if self.is_word("a") || self.is_word("an") {
                self.probe(self.i, Expected::Word("for".into()));
            }
            None
        };
        let mut params = Vec::new();
        if self.eat_word("with") {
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
        self.punct(Tok::Colon)?;
        let (mut projection, mut distinct) = (None, false);
        if self.eat_word("the") {
            if self.is_word("distinct")
                && matches!(self.peek_at(1), Tok::Word(w) if is_name_word(w))
            {
                self.bump();
                distinct = true;
            }
            projection = Some(self.name_before_of("an attribute name")?);
            self.word("of")?;
        }
        self.word("each")?;
        let (mut selects, mut element, mut list) = (None, None, None);
        if matches!(self.peek(), Tok::Word(w) if is_upper(w)) {
            selects = Some(self.upper("a class name")?);
        } else {
            let start = self.i;
            element = Some(self.name_before_of("the name of an element")?);
            if !matches!(self.peek(), Tok::Word(w) if w == "of") {
                // No `of`: the word was meant as a class (`each rOder`).
                self.i = start;
                self.upper("a class name")?;
            }
            self.word("of")?;
            self.word("the")?;
            list = Some(self.name("a list attribute")?);
        }
        let condition = if self.eat_word("such") {
            self.word("that")?;
            Some(self.condition()?)
        } else {
            None
        };
        self.punct(Tok::Period)?;
        let description = self.description();
        Ok(Decl::Query(Box::new(QueryDecl {
            name,
            context,
            params,
            projection,
            distinct,
            selects,
            element,
            list,
            condition,
            description,
        })))
    }

    /// `Operation NAME [with P (T) and …] gives T [or refuses].`
    fn operation_decl(&mut self) -> Result<Decl, Error> {
        self.word("Operation")?;
        if let Tok::Str(s) = self.peek().clone() {
            let pos = self.pos();
            self.bump();
            return self.defined_in_code(CodeDeclKind::Operation, s, true, pos);
        }
        let name = self.name("an operation name")?;
        if self.is_word("is") {
            let text = name.words.join(" ");
            return self.defined_in_code(CodeDeclKind::Operation, text, false, name.pos);
        }
        let mut params = Vec::new();
        if self.eat_word("with") {
            loop {
                let p = self.name("a parameter name")?;
                self.punct(Tok::LParen)?;
                params.push(self.param_type(p, true)?);
                self.punct(Tok::RParen)?;
                if !self.eat_word("and") {
                    break;
                }
            }
        }
        let pos = self.pos();
        self.word("gives")?;
        let result = self.param_type(
            Name {
                words: vec!["result".into()],
                pos,
            },
            false,
        )?;
        let refuses = if self.eat_word("or") {
            self.word("refuses")?;
            true
        } else {
            false
        };
        let mut cases = Vec::new();
        let description;
        if self.at(&Tok::Colon) {
            self.bump();
            description = self.description();
            loop {
                cases.push(self.case()?);
                if !self.at(&Tok::Dash) {
                    break;
                }
            }
        } else {
            self.punct(Tok::Period)?;
            description = self.description();
        }
        Ok(Decl::Operation {
            name,
            params,
            result,
            refuses,
            description,
            cases,
        })
    }

    /// `- VALUE if CONDITION`, `- VALUE otherwise`, `- refuses if CONDITION`.
    fn case(&mut self) -> Result<CaseDecl, Error> {
        let pos = self.pos();
        self.punct(Tok::Dash)?;
        let result = if self.eat_word("refuses") {
            None
        } else {
            Some(self.value()?)
        };
        let condition = if self.eat_word("otherwise") {
            None
        } else if self.eat_word("if") {
            Some(self.condition()?)
        } else {
            return self.error("\"if\" or \"otherwise\"");
        };
        Ok(CaseDecl {
            condition,
            result,
            pos,
        })
    }

    /// The type of a parameter or result: `[list of at most N] TYPE [of at
    /// most N characters] [from MIN to MAX]`; lists only where `list`.
    fn param_type(&mut self, name: Name, list: bool) -> Result<ParamDecl, Error> {
        let capacity = if list && self.is_word("list") {
            self.bump();
            self.word("of")?;
            Some(self.at_most(2, "a list")?)
        } else {
            None
        };
        let ty = self.type_name()?;
        let length = if ty.text == "text" {
            self.text_length()?
        } else {
            None
        };
        let range = self.range()?;
        Ok(ParamDecl {
            name,
            ty,
            range,
            length,
            capacity,
        })
    }

    fn enum_or_class(&mut self) -> Result<Decl, Error> {
        self.article()?;
        if let Tok::Str(s) = self.peek().clone() {
            let pos = self.pos();
            self.bump();
            return self.defined_in_code(CodeDeclKind::Type, s, true, pos);
        }
        let name = self.upper("a type name")?;
        if self.is_word("is") && self.is_word_at(1, "defined") {
            return self.defined_in_code(CodeDeclKind::Type, name.text, false, name.pos);
        }
        if self.eat_word("has") {
            // `A Light has no attributes.`: a thing known by its state alone.
            if self.eat_word("no") {
                self.word("attributes")?;
                self.punct(Tok::Period)?;
                return Ok(Decl::Class {
                    name,
                    is_abstract: false,
                    superclass: None,
                    attrs: Vec::new(),
                    description: self.description(),
                });
            }
            self.punct(Tok::Colon)?;
            let description = self.description();
            let attrs = self.attributes()?;
            return Ok(Decl::Class {
                name,
                is_abstract: false,
                superclass: None,
                attrs,
                description,
            });
        }
        self.word("is")?;
        if self.eat_word("one") {
            self.word("of")?;
            self.punct(Tok::Colon)?;
            let mut description = self.description();
            let mut literals = Vec::new();
            if self.at(&Tok::Dash) {
                // Long form: one value per line, each with an optional description.
                while self.at(&Tok::Dash) {
                    self.bump();
                    let name = self.upper("an enumeration value")?;
                    literals.push(LiteralDecl {
                        name,
                        description: self.description(),
                    });
                }
            } else {
                if description.is_some() {
                    return self.error("an enumeration value (a description of a one-line enumeration goes after its \".\")");
                }
                loop {
                    literals.push(LiteralDecl {
                        name: self.upper("an enumeration value")?,
                        description: None,
                    });
                    if !self.at(&Tok::Comma) {
                        break;
                    }
                    self.bump();
                }
                self.punct(Tok::Period)?;
                description = self.description();
            }
            return Ok(Decl::Enum {
                name,
                literals,
                description,
            });
        }
        let (is_abstract, superclass) = if self.eat_word("abstract") {
            (true, None)
        } else if self.is_word("a") || self.is_word("an") {
            self.lower_article()?;
            let is_abstract = self.eat_word("abstract");
            self.word("kind")?;
            self.word("of")?;
            (is_abstract, Some(self.upper("a type name")?))
        } else {
            return self.error("\"one of\", \"abstract\", \"a kind of\" or \"defined in code\"");
        };
        let (attrs, description) = if self.eat_word("and") {
            self.word("has")?;
            self.punct(Tok::Colon)?;
            let description = self.description();
            (self.attributes()?, description)
        } else {
            self.punct(Tok::Period)?;
            (Vec::new(), self.description())
        };
        Ok(Decl::Class {
            name,
            is_abstract,
            superclass,
            attrs,
            description,
        })
    }

    fn attributes(&mut self) -> Result<Vec<AttrDecl>, Error> {
        let mut attrs = Vec::new();
        loop {
            let start = self.i;
            match self.attribute() {
                Ok(a) => attrs.push(a),
                Err(e) if self.recover && start < self.i && *self.peek() != Tok::Eof => {
                    self.errors.push(e);
                    self.skip_item(start);
                    self.mark_skipped(start);
                }
                Err(e) => return Err(e),
            }
            if !self.at(&Tok::Dash) {
                return Ok(attrs);
            }
        }
    }

    fn attribute(&mut self) -> Result<AttrDecl, Error> {
        {
            self.punct(Tok::Dash)?;
            let name = self.name("an attribute name")?;
            self.punct(Tok::Colon)?;
            let spec = self.type_spec()?;
            let range = self.range()?;
            // After the type and range, a comma is always `, initially`: a
            // missing word is reported (and repaired) where it belongs.
            let initial = if self.at(&Tok::Comma) {
                self.bump();
                self.word("initially")?;
                Some(self.factor()?)
            } else {
                None
            };
            let description = self.description();
            Ok(AttrDecl {
                name,
                spec,
                range,
                initial,
                description,
            })
        }
    }

    /// Note on the last error the lines skipped because of it: from the line
    /// of token `start` to the line where parsing resumes (excluded).
    fn mark_skipped(&mut self, start: usize) {
        let from = self.tokens[start.min(self.tokens.len() - 1)].pos.line;
        let to = if *self.peek() == Tok::Eof {
            u32::MAX
        } else {
            self.tokens[self.i].pos.line
        };
        if let Some(e) = self.errors.last_mut() {
            e.skipped = Some((from, to));
        }
    }

    /// After an error in a list item (an attribute, a transition) that began
    /// at token `start`: skip to the next item of the same list (a "-" first
    /// on its line, at the column of the failed one), or to the next
    /// declaration (a word at column 1).
    fn skip_item(&mut self, start: usize) {
        let column = self.tokens[start].pos.column;
        if self.i == start {
            self.bump();
        }
        while *self.peek() != Tok::Eof {
            let t = &self.tokens[self.i];
            let first_on_line = self.tokens[self.i - 1].pos.line < t.pos.line;
            if first_on_line
                && (t.tok == Tok::Dash && t.pos.column == column
                    || t.pos.column == 1 && matches!(t.tok, Tok::Word(_)))
            {
                break;
            }
            self.bump();
        }
    }

    /// `at most N`, after `list of` or `text of`: a whole number, at least
    /// `least`.
    fn at_most(&mut self, least: i64, what: &str) -> Result<i64, Error> {
        self.word("at")?;
        self.word("most")?;
        let pos = self.pos();
        let n = self.bound()?;
        if n < least {
            return Err(Error::at(pos, format!("{what} holds at least {least}")));
        }
        Ok(n)
    }

    /// `of at most N characters`, after `text`.
    fn text_length(&mut self) -> Result<Option<i64>, Error> {
        if !self.is_word("of") {
            return Ok(None);
        }
        self.bump();
        let n = self.at_most(1, "a text")?;
        self.word("characters")?;
        Ok(Some(n))
    }

    fn multiplicity(&mut self) -> Result<Mult, Error> {
        if self.eat_word("optional") {
            Ok(Mult::Optional)
        } else if self.is_word("list") {
            self.bump();
            self.word("of")?;
            Ok(Mult::List)
        } else if self.is_word("one") {
            self.bump();
            self.word("or")?;
            self.word("more")?;
            Ok(Mult::OneOrMore)
        } else {
            Ok(Mult::One)
        }
    }

    /// `from [negative] N to [negative] M`, after an integer type.
    fn range(&mut self) -> Result<Option<RangeDecl>, Error> {
        if !self.is_word("from") {
            return Ok(None);
        }
        let pos = self.pos();
        self.bump();
        let min = self.bound()?;
        self.word("to")?;
        let max = self.bound()?;
        Ok(Some(RangeDecl { min, max, pos }))
    }

    fn bound(&mut self) -> Result<i64, Error> {
        let negative = self.eat_word("negative");
        let pos = self.pos();
        match self.peek().clone() {
            Tok::Number(n) if !n.contains('.') => {
                self.bump();
                let v: i64 = n.parse().map_err(|_| Error::at(pos, "number too large"))?;
                Ok(if negative { -v } else { v })
            }
            _ => self.error("a whole number (a bound of the range)"),
        }
    }

    fn type_spec(&mut self) -> Result<TypeSpec, Error> {
        let mult = self.multiplicity()?;
        let max = if mult == Mult::List && self.is_word("at") {
            // A list of at most 1 is an optional value.
            Some(self.at_most(2, "a list (write \"optional\" for at most one)")?)
        } else {
            None
        };
        let plural = matches!(mult, Mult::List | Mult::OneOrMore);
        let reference = if self.is_word("reference") || self.is_word("references") {
            let pos = self.pos();
            let used_plural = self.is_word("references");
            self.bump();
            if used_plural != plural {
                let want = if plural { "references" } else { "reference" };
                return Err(Error::at(pos, format!("write \"{want} to\" here")));
            }
            self.word("to")?;
            true
        } else {
            false
        };
        let ty = self.type_name()?;
        let length = if ty.text == "text" {
            self.text_length()?
        } else {
            None
        };
        Ok(TypeSpec {
            mult,
            max,
            reference,
            ty,
            length,
        })
    }

    fn type_name(&mut self) -> Result<Ident, Error> {
        for w in ["text", "integer", "decimal", "boolean", "identifier"] {
            self.probe(self.i, Expected::Word(w.into()));
        }
        self.probe(self.i, Expected::Upper("a type name".into()));
        let pos = self.pos();
        match self.peek().clone() {
            Tok::Word(w)
                if is_upper(&w)
                    || ["text", "integer", "decimal", "boolean", "identifier"]
                        .contains(&w.as_str()) =>
            {
                self.bump();
                Ok(Ident { text: w, pos })
            }
            _ => self.error("a type (text, integer, decimal, boolean, identifier or a type name)"),
        }
    }

    /// `The NAME of a CLASS is VALUE.`, then its description.
    fn derived(&mut self) -> Result<Decl, Error> {
        self.word("The")?;
        let name = self.element_name()?;
        self.word("of")?;
        self.lower_article()?;
        let context = self.upper("a class name")?;
        self.word("is")?;
        let value = self.value()?;
        self.punct(Tok::Period)?;
        let description = self.description();
        Ok(Decl::Derived {
            name,
            context,
            value,
            description,
        })
    }

    fn rule(&mut self) -> Result<Decl, Error> {
        self.word("Rule")?;
        let name_pos = self.pos();
        let name = match self.peek().clone() {
            Tok::Str(s) => {
                self.bump();
                s
            }
            _ => return self.error("the rule name in quotes"),
        };
        let ok = !name.is_empty()
            && name
                .split(' ')
                .all(|w| !w.is_empty() && w.starts_with(|c: char| c.is_ascii_lowercase()))
            && name
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == ' ');
        if !ok {
            return Err(Error::at(
                name_pos,
                "a rule name is lowercase words separated by single spaces",
            ));
        }
        self.word("for")?;
        self.lower_article()?;
        let context = self.upper("a type name")?;
        self.punct(Tok::Colon)?;
        let condition = self.condition()?;
        self.punct(Tok::Period)?;
        let description = self.description();
        Ok(Decl::Rule {
            name,
            name_pos,
            context,
            condition,
            description,
        })
    }

    fn statemachine(&mut self, full: bool) -> Result<Decl, Error> {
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

    fn state(&mut self) -> Result<StateDecl, Error> {
        let name = self.upper("a state name")?;
        let (mut initial, mut is_final) = (false, false);
        if self.at(&Tok::LParen) {
            self.bump();
            if self.eat_word("initial") {
                initial = true;
                if self.eat_word("and") {
                    self.word("final")?;
                    is_final = true;
                }
            } else if self.eat_word("final") {
                is_final = true;
            } else {
                return self.error("\"initial\" or \"final\"");
            }
            self.punct(Tok::RParen)?;
        }
        Ok(StateDecl {
            name,
            initial,
            is_final,
            description: None,
        })
    }

    /// `on EVENT` or `after N UNIT` (a timed transition, whose event is
    /// `time passes`): the event and, for a timed transition, its milliseconds.
    fn trigger(&mut self) -> Result<(Name, Option<i64>), Error> {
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
            let Some(ms) = super::names::unit_ms(&unit, n) else {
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

    fn transition(&mut self) -> Result<TransitionDecl, Error> {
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
    fn call(&mut self, target: Name) -> Result<CallDecl, Error> {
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

    fn association(&mut self) -> Result<Decl, Error> {
        self.word("Association")?;
        let name = self.upper("an association name")?;
        self.punct(Tok::Colon)?;
        let description = self.description();
        let mut ends = Vec::new();
        while self.at(&Tok::Dash) {
            self.bump();
            let end_name = self.name("an association end name")?;
            self.punct(Tok::Colon)?;
            let mult = self.multiplicity()?;
            let participant = self.upper("a type name")?;
            ends.push(EndDecl {
                name: end_name,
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
            description,
        })
    }

    // ---- conditions -------------------------------------------------------

    fn condition(&mut self) -> Result<Expr, Error> {
        let mut e = self.clause()?;
        let connector = if self.is_word("and") {
            Some(("and", BinOp::And, "or"))
        } else if self.is_word("or") {
            Some(("or", BinOp::Or, "and"))
        } else {
            None
        };
        if let Some((word, op, other)) = connector {
            while self.eat_word(word) {
                let rhs = self.clause()?;
                e = Expr::Binary(op, Box::new(e), Box::new(rhs));
            }
            if self.is_word(other) {
                return Err(Error::at(
                    self.pos(),
                    "\"and\" and \"or\" cannot be mixed without parentheses: group the parts with ( )",
                ));
            }
        }
        Ok(e)
    }

    /// The name of a quantifier's element: the words before `of`.
    fn element_name(&mut self) -> Result<Name, Error> {
        let pos = self.pos();
        let mut words = Vec::new();
        while let Tok::Word(w) = self.peek().clone() {
            if w == "of" || !is_name_word(&w) {
                break;
            }
            self.bump();
            words.push(w);
        }
        if words.is_empty() {
            self.probe(self.i, Expected::Name("an element name".into()));
            return self.error("an element name");
        }
        Ok(Name { words, pos })
    }

    /// `the ends of the association`: a list name that ends in `of`, then
    /// the object whose list it is.
    fn list_object(&mut self, list: &mut Name) -> Result<Option<Expr>, Error> {
        if list.words.len() > 1
            && list.words.last().is_some_and(|w| w == "of")
            && self.is_word("the")
        {
            list.words.pop();
            return Ok(Some(self.factor()?));
        }
        Ok(None)
    }

    /// `of the LIST` after a quantified element, or nothing: then the list
    /// is the one whose elements are of the class the element names, found
    /// when names are resolved (`for each state, …`, step 29e).
    fn quantified_list(&mut self, var: &Name) -> Result<(Name, Option<Expr>), Error> {
        if !self.eat_word("of") {
            let list = Name {
                words: Vec::new(),
                pos: var.pos,
            };
            return Ok((list, None));
        }
        self.word("the")?;
        let mut list = self.name("a list attribute name")?;
        let object = self.list_object(&mut list)?;
        Ok((list, object))
    }

    /// `no two states [such that …] have the same name [and the same name
    /// of the event]`: no two elements of a list share their keys (31a).
    fn distinct(&mut self) -> Result<Expr, Error> {
        self.word("no")?;
        self.word("two")?;
        let list = self.element_name()?;
        let filter = if self.eat_word("such") {
            self.word("that")?;
            Some(Box::new(self.condition()?))
        } else {
            None
        };
        self.word("have")?;
        let mut keys = Vec::new();
        loop {
            self.word("the")?;
            self.word("same")?;
            // `name of the event`: the name, then the objects it is read
            // through, innermost last.
            let mut path = vec![self.element_name()?];
            while self.is_word("of") && self.is_word_at(1, "the") {
                self.bump();
                self.bump();
                path.push(self.element_name()?);
            }
            keys.push(path);
            if !(self.is_word("and") && self.is_word_at(1, "the") && self.is_word_at(2, "same")) {
                break;
            }
            self.bump();
        }
        Ok(Expr::Distinct(list, filter, keys))
    }

    fn clause(&mut self) -> Result<Expr, Error> {
        if self.is_word("no") && self.is_word_at(1, "two") {
            return self.distinct();
        }
        if self.is_word("there") && self.is_word_at(1, "is") {
            self.bump();
            self.bump();
            // `there is no state such that …` (step 29e).
            let none = self.eat_word("no");
            if !none {
                self.lower_article()?;
            }
            let var = self.element_name()?;
            let (list, object) = self.quantified_list(&var)?;
            self.word("such")?;
            self.word("that")?;
            let body = self.condition()?;
            let e = match object {
                Some(o) => Expr::ElementsOf(false, var, list, Box::new(o), Box::new(body)),
                None => Expr::Exists(var, list, Box::new(body)),
            };
            return Ok(if none { Expr::Not(Box::new(e)) } else { e });
        }
        if self.is_word("for") && self.is_word_at(1, "each") {
            self.bump();
            self.bump();
            let var = self.element_name()?;
            let (list, object) = self.quantified_list(&var)?;
            self.punct(Tok::Comma)?;
            let body = self.condition()?;
            return Ok(match object {
                Some(o) => Expr::ElementsOf(true, var, list, Box::new(o), Box::new(body)),
                None => Expr::ForAll(var, list, Box::new(body)),
            });
        }
        if self.eat_word("not") {
            self.punct(Tok::LParen)?;
            let e = self.condition()?;
            self.punct(Tok::RParen)?;
            return Ok(Expr::Not(Box::new(e)));
        }
        if self.at(&Tok::LParen) && !self.paren_group_is_value() {
            self.bump();
            let e = self.condition()?;
            self.punct(Tok::RParen)?;
            return Ok(e);
        }
        self.comparison()
    }

    /// Bounded scan: a "(" starts a value when the word after its matching ")"
    /// continues a value or a comparison ("is", "plus", "minus", "times"), as in
    /// "(the a plus the b) times 2 is at least 3". Otherwise it groups a condition.
    fn paren_group_is_value(&self) -> bool {
        let mut depth = 0usize;
        let mut k = 0usize;
        loop {
            match self.peek_at(k) {
                Tok::LParen => depth += 1,
                Tok::RParen => {
                    depth -= 1;
                    if depth == 0 {
                        return ["is", "plus", "minus", "times"]
                            .iter()
                            .any(|w| self.is_word_at(k + 1, w));
                    }
                }
                Tok::Eof => return false,
                _ => {}
            }
            k += 1;
        }
    }

    fn comparison(&mut self) -> Result<Expr, Error> {
        let lhs = self.value()?;
        self.comparison_tail(lhs)
    }

    /// What follows the value a comparison is about.
    fn comparison_tail(&mut self, lhs: Expr) -> Result<Expr, Error> {
        if self.eat_word("contains") {
            let rhs = self.value()?;
            return Ok(Expr::Contains(Box::new(lhs), Box::new(rhs)));
        }
        if self.eat_word("starts") {
            self.word("with")?;
            self.lower_article()?;
            let shape = if self.eat_word("capital") {
                crate::ir::TextShape::CapitalFirst
            } else if self.eat_word("lowercase") {
                crate::ir::TextShape::LowercaseFirst
            } else {
                return self.error("\"capital\" or \"lowercase\"");
            };
            self.word("letter")?;
            return Ok(Expr::TextTest(Box::new(lhs), shape));
        }
        if self.eat_word("has") {
            self.word("only")?;
            self.word("letters")?;
            self.word("and")?;
            self.word("digits")?;
            return Ok(Expr::TextTest(
                Box::new(lhs),
                crate::ir::TextShape::LettersAndDigits,
            ));
        }
        self.word("is")?;
        if self.eat_word("present") {
            return Ok(Expr::Presence(Box::new(lhs), true));
        }
        if self.eat_word("absent") {
            return Ok(Expr::Presence(Box::new(lhs), false));
        }
        if self.eat_word("reachable") {
            self.word("from")?;
            let origin = self.value()?;
            self.word("through")?;
            self.word("the")?;
            let mut edges = self.name("a list attribute name")?;
            // `the transitions from the source`: the list's name ends before
            // `from`.
            if edges.words.len() > 1 && edges.words.last().is_some_and(|w| w == "from") {
                edges.words.pop();
            } else {
                self.word("from")?;
            }
            self.word("the")?;
            let source = self.name("the attribute an edge starts from")?;
            self.word("to")?;
            self.word("the")?;
            let target = self.name("the attribute an edge leads to")?;
            return Ok(Expr::Reachable(
                Box::new(lhs),
                Box::new(origin),
                edges,
                source,
                target,
            ));
        }
        // Compact comparisons (step 29e), read as the comparisons they stand
        // for: `is between 1 and 10`, `is one of Open, Closed`, and their
        // negations.
        let negated = self.is_word("not")
            && ["between", "one", "positive", "empty"]
                .iter()
                .any(|w| self.is_word_at(1, w));
        if negated {
            self.bump();
        }
        // `is positive`: greater than 0 (`is not positive`: at most 0).
        if self.eat_word("positive") {
            let zero = Expr::Number("0".to_string(), self.pos());
            let op = if negated { BinOp::Le } else { BinOp::Gt };
            return Ok(Expr::Binary(op, Box::new(lhs), Box::new(zero)));
        }
        // `is empty`: a list without elements, or a text without characters.
        if self.eat_word("empty") {
            return Ok(Expr::Empty(Box::new(lhs), !negated));
        }
        if self.eat_word("between") {
            let low = self.value()?;
            self.word("and")?;
            let high = self.value()?;
            let (a, b, join) = if negated {
                (BinOp::Lt, BinOp::Gt, BinOp::Or)
            } else {
                (BinOp::Ge, BinOp::Le, BinOp::And)
            };
            return Ok(Expr::Binary(
                join,
                Box::new(Expr::Binary(a, Box::new(lhs.clone()), Box::new(low))),
                Box::new(Expr::Binary(b, Box::new(lhs), Box::new(high))),
            ));
        }
        if self.eat_word("one") {
            self.word("of")?;
            let (op, join) = if negated {
                (BinOp::Ne, BinOp::And)
            } else {
                (BinOp::Eq, BinOp::Or)
            };
            let mut e = Expr::Binary(op, Box::new(lhs.clone()), Box::new(self.value()?));
            // More values follow a comma when the next word is a value
            // written as is (`Closed`, `5`, `"x"`, `true`): `if the mode is one
            // of Idle, Off, then …` ends before `then`.
            while self.peek() == &Tok::Comma
                && match self.peek_at(1) {
                    Tok::Number(_) | Tok::Str(_) => true,
                    Tok::Word(w) => {
                        w.chars().next().is_some_and(char::is_uppercase)
                            || w == "true"
                            || w == "false"
                    }
                    _ => false,
                }
            {
                self.bump();
                let next = Expr::Binary(op, Box::new(lhs.clone()), Box::new(self.value()?));
                e = Expr::Binary(join, Box::new(e), Box::new(next));
            }
            return Ok(e);
        }
        let op = if self.eat_word("equal") {
            self.word("to")?;
            BinOp::Eq
        } else if self.eat_word("not") {
            self.word("equal")?;
            self.word("to")?;
            BinOp::Ne
        } else if self.eat_word("greater") {
            self.word("than")?;
            BinOp::Gt
        } else if self.eat_word("less") {
            self.word("than")?;
            BinOp::Lt
        } else if self.eat_word("at") {
            if self.eat_word("least") {
                BinOp::Ge
            } else if self.eat_word("most") {
                BinOp::Le
            } else {
                return self.error("\"least\" or \"most\"");
            }
        } else {
            return self.error(
                "a comparison (\"equal to\", \"not equal to\", \"greater than\", \"less than\", \"at least\", \"at most\")",
            );
        };
        let rhs = self.value()?;
        Ok(Expr::Binary(op, Box::new(lhs), Box::new(rhs)))
    }

    // ---- values -----------------------------------------------------------

    fn value(&mut self) -> Result<Expr, Error> {
        let mut e = self.term()?;
        loop {
            let op = if self.eat_word("plus") {
                BinOp::Plus
            } else if self.eat_word("minus") {
                BinOp::Minus
            } else {
                return Ok(e);
            };
            let rhs = self.term()?;
            e = Expr::Binary(op, Box::new(e), Box::new(rhs));
        }
    }

    fn term(&mut self) -> Result<Expr, Error> {
        let mut e = self.factor()?;
        while self.eat_word("times") {
            let rhs = self.factor()?;
            e = Expr::Binary(BinOp::Times, Box::new(e), Box::new(rhs));
        }
        Ok(e)
    }

    fn factor(&mut self) -> Result<Expr, Error> {
        let pos = self.pos();
        match self.peek().clone() {
            Tok::Number(n) => {
                self.bump();
                Ok(Expr::Number(n, pos))
            }
            Tok::Str(s) => {
                self.bump();
                Ok(Expr::Text(s))
            }
            Tok::LParen => {
                self.bump();
                let e = self.value()?;
                self.probe(self.i, Expected::Word("if".into()));
                let e = if self.is_word("if") { self.choice(e)? } else { e };
                self.punct(Tok::RParen)?;
                Ok(e)
            }
            Tok::Word(w) => match self.note_value_words(&w) {
                "true" | "false" => {
                    self.bump();
                    Ok(Expr::Bool(w == "true"))
                }
                "negative" => {
                    self.bump();
                    Ok(Expr::Negative(Box::new(self.factor()?)))
                }
                "its" => {
                    self.bump();
                    let name = self.name("an attribute name")?;
                    Ok(Expr::Its(name))
                }
                "the" => {
                    self.bump();
                    const AGGREGATES: [&str; 5] = ["number", "sum", "largest", "smallest", "length"];
                    for w in AGGREGATES {
                        self.probe(self.i, Expected::Word(w.into()));
                    }
                    if self.is_word_at(1, "of") && AGGREGATES.iter().any(|w| self.is_word(w)) {
                        let what = self.bump().clone();
                        self.bump();
                        if matches!(&what.tok, Tok::Word(w) if w == "length") {
                            return Ok(Expr::Length(Box::new(self.factor()?)));
                        }
                        self.word("the")?;
                        let list = self.name("a list attribute name")?;
                        return Ok(match &what.tok {
                            Tok::Word(w) if w == "number" => Expr::Count(list),
                            Tok::Word(w) if w == "largest" => Expr::Extreme(true, list),
                            Tok::Word(w) if w == "smallest" => Expr::Extreme(false, list),
                            _ => Expr::Sum(list),
                        });
                    }
                    let mut name = self.name("an attribute or parameter name")?;
                    // `the source of the transition`: the name ends in `of`
                    // and an object follows.
                    if name.words.len() > 1
                        && name.words.last().is_some_and(|w| w == "of")
                        && self.is_word("the")
                    {
                        name.words.pop();
                        return Ok(Expr::Member(name, Box::new(self.factor()?)));
                    }
                    self.probe(self.i, Expected::Word("before".into()));
                    if self.eat_word("before") {
                        self.word("the")?;
                        self.word("event")?;
                        return Ok(Expr::Before(name));
                    }
                    Ok(Expr::The(name))
                }
                _ if is_upper(&w) => Ok(Expr::Upper(self.upper("an enumeration value")?)),
                _ => self.error("a value (a number, text in quotes, true, false, an enumeration value or \"the …\")"),
            },
            _ => {
                self.note_value_words("");
                self.error("a value (a number, text in quotes, true, false, an enumeration value or \"the …\")")
            }
        }
    }

    /// After `(VALUE`: `if CONDITION, VALUE if CONDITION, …, otherwise
    /// VALUE`, the cases in order (the first whose condition holds gives the
    /// value); the closing `)` is left to the caller.
    fn choice(&mut self, chosen: Expr) -> Result<Expr, Error> {
        self.word("if")?;
        let condition = self.condition()?;
        if self.at(&Tok::RParen) {
            return Err(Error::at(
                self.pos(),
                "expected \", otherwise …\": a conditional value ends with the value it takes when no condition holds",
            ));
        }
        self.punct(Tok::Comma)?;
        self.probe(self.i, Expected::Word("otherwise".into()));
        let other = if self.eat_word("otherwise") {
            self.value()?
        } else {
            let next = self.value()?;
            self.choice(next)?
        };
        Ok(Expr::Choice(
            Box::new(condition),
            Box::new(chosen),
            Box::new(other),
        ))
    }

    /// Notes the words that may start a value, for completion; returns `w`.
    fn note_value_words<'w>(&self, w: &'w str) -> &'w str {
        for v in ["the", "its", "true", "false", "negative"] {
            self.probe(self.i, Expected::Word(v.into()));
        }
        self.probe(self.i, Expected::Upper("an enumeration value".into()));
        w
    }
}
