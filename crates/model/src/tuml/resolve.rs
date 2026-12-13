//! Name resolution: syntax tree -> IR. Assigns qualified-name ids, resolves
//! types, attribute and parameter references, and enumeration values.
//! Deterministic: declaration order is preserved; lookups use ordered maps.
//!
//! Only what is needed to build a well-typed IR value is checked here; model
//! well-formedness (reachability, typing of rules, …) is the Lean gate's job.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};

use super::Error;
use super::lexer::Pos;
use super::names::{camel, is_valid_word, transition_id, words};
use super::syntax::{
    self, AttrDecl, BinOp, Decl, Document, Ident, LiteralDecl, Mult, Name, ParamDecl, TypeSpec,
};
use crate::IR_VERSION;
use crate::ir::{
    Assignment, Association, AssociationEnd, AttrKind, Attribute, BinaryOp, Call, Case, Class,
    CodeElement, CodeKind, Derived, Enum, EnumLiteral, Event, Expr, Invariant, ListOp, ListUpdate,
    Model, Multiplicity, Operation, Parameter, PrimType, Query, Range, Requirement, State,
    StateMachine, Transition, TypeRef, UnaryOp,
};

/// The identifier of an element defined in code, from its symbol alone (so
/// that the quoted and unquoted spellings of a symbol agree): an operation
/// whose symbol is words joined by `_` gets the name of those words
/// (`bulk_create`: `bulkCreate`); anything else keeps its symbol.
pub fn code_id(kind: syntax::CodeDeclKind, code: &str) -> String {
    match kind {
        syntax::CodeDeclKind::Operation => match code_words(code) {
            Some(w) => camel(&w),
            None => code.to_string(),
        },
        syntax::CodeDeclKind::Type => code.to_string(),
    }
}

/// The words of an operation's symbol, if it can be written as a name:
/// lowercase words joined by `_`, none of them reserved.
pub fn code_words(code: &str) -> Option<Vec<String>> {
    let w: Vec<String> = code.split('_').map(String::from).collect();
    w.iter()
        .all(|x| {
            is_valid_word(x)
                && x.starts_with(|c: char| c.is_ascii_lowercase())
                && !syntax::RESERVED.contains(&x.as_str())
        })
        .then_some(w)
}

/// Resolve a document; the first problem if any.
pub fn resolve(doc: &Document) -> Result<Model, Error> {
    resolve_all(doc).map_err(|mut errors| errors.remove(0))
}

/// Resolve a document and report every problem, in source order. A
/// declaration, attribute, case or transition with a problem is skipped and
/// the rest resolved; a reference to a skipped element is not reported again
/// (its problem is the root cause).
pub fn resolve_all(doc: &Document) -> Result<Model, Vec<Error>> {
    resolve_all_with(doc, &[])
}

/// Like [`resolve_all`], with the models this one uses (and the models they
/// use, in any order): their enumerations and classes are in scope, as if
/// declared before this model's own, and are not part of the result
/// (step 32a).
pub fn resolve_all_with(doc: &Document, used: &[Model]) -> Result<Model, Vec<Error>> {
    let mut r = Resolver::default();
    let model = r.run(doc, used);
    let quiet = r.quiet.into_inner();
    let mut errors: Vec<Error> = r
        .errors
        .into_inner()
        .into_iter()
        .filter(|e| !quiet.contains(&e.pos))
        .collect();
    if errors.is_empty() {
        return Ok(model);
    }
    errors.sort_by_key(|e| e.pos);
    errors.dedup();
    Err(errors)
}

impl Resolver {
    fn run(&mut self, doc: &Document, used: &[Model]) -> Model {
        let r = self;
        // Types of used models first: same indexes as in `model.classes`
        // below, stripped at the end.
        let mut imported_enums = Vec::new();
        let mut imported_classes = Vec::new();
        for m in used {
            for e in &m.enums {
                if r.names.insert(e.name.clone()) {
                    r.origin.insert(e.name.clone(), m.name.clone());
                    r.enums.insert(
                        e.name.clone(),
                        e.literals.iter().map(|l| l.name.clone()).collect(),
                    );
                    imported_enums.push(e.clone());
                } else {
                    r.note(Error::at(
                        doc.name.pos,
                        format!(
                            "{} is declared by both {} and {}: a model cannot use both",
                            e.name, r.origin[&e.name], m.name
                        ),
                    ));
                }
            }
            for c in &m.classes {
                if r.names.insert(c.name.clone()) {
                    r.origin.insert(c.name.clone(), m.name.clone());
                    r.classes.insert(c.name.clone(), imported_classes.len());
                    r.supers.insert(c.name.clone(), c.superclass.clone());
                    imported_classes.push(c.clone());
                } else {
                    r.note(Error::at(
                        doc.name.pos,
                        format!(
                            "{} is declared by both {} and {}: a model cannot use both",
                            c.name, r.origin[&c.name], m.name
                        ),
                    ));
                }
            }
        }
        // Types of other models named before they are known (`An Attribute
        // is defined in Qed.`): classes without attributes, to refer to.
        for decl in &doc.decls {
            if let Decl::Code {
                kind: syntax::CodeDeclKind::Type,
                name,
                pos,
                model: Some(m),
                ..
            } = decl
            {
                if r.names.insert(name.clone()) {
                    r.origin.insert(name.clone(), m.text.clone());
                    r.forward.insert(name.clone());
                    r.classes.insert(name.clone(), imported_classes.len());
                    r.supers.insert(name.clone(), None);
                    imported_classes.push(crate::ir::Class {
                        id: name.clone(),
                        name: name.clone(),
                        r#abstract: false,
                        superclass: None,
                        attrs: Vec::new(),
                        invariants: Vec::new(),
                        statemachine: None,
                        description: None,
                        derived: Vec::new(),
                    });
                } else {
                    r.note(Error::at(
                        *pos,
                        format!("{name} is already declared: it needs no declaration here"),
                    ));
                }
            }
        }
        let (n_enums, n_classes) = (imported_enums.len(), imported_classes.len());
        r.declare_types(doc, n_classes);
        for decl in &doc.decls {
            if let Decl::Derived { name, context, .. } = decl {
                r.derived
                    .insert(format!("{}.{}", context.text, camel(&name.words)));
            }
        }
        let mut model = Model {
            ir_version: IR_VERSION,
            name: doc.name.text.clone(),
            version: doc.version,
            description: doc.description.clone(),
            enums: imported_enums,
            classes: imported_classes,
            associations: Vec::new(),
            operations: Vec::new(),
            queries: Vec::new(),
            requirements: Vec::new(),
            uses: Vec::new(),
            libraries: Vec::new(),
            declared: Vec::new(),
        };
        for (list, out, what) in [
            (&doc.uses, &mut model.uses, "model"),
            (&doc.libraries, &mut model.libraries, "library"),
        ] {
            for u in list {
                if u.text == doc.name.text && what == "model" {
                    r.note(Error::at(u.pos, "a model does not use itself"));
                } else if out.contains(&u.text) {
                    r.note(Error::at(
                        u.pos,
                        format!("{what} \"{}\" is named twice", u.text),
                    ));
                } else {
                    out.push(u.text.clone());
                }
            }
        }
        // Enumerations and classes first, so rules and state machines can refer to them.
        for decl in &doc.decls {
            match decl {
                Decl::Enum {
                    name,
                    literals,
                    description,
                } => {
                    let mut e = r.enumeration(name, literals);
                    e.description = description.clone();
                    model.enums.push(e);
                }
                Decl::Class {
                    name,
                    is_abstract,
                    superclass,
                    attrs,
                    description,
                } => {
                    let mut c = r.class(name, *is_abstract, superclass.as_ref(), attrs);
                    c.description = description.clone();
                    model.classes.push(c);
                }
                _ => {}
            }
        }
        r.check_inheritance(&model);
        // Elements defined in code: known by their kind and symbol only.
        for decl in &doc.decls {
            if let Decl::Code {
                kind,
                name,
                quoted,
                pos,
                description,
                model: elsewhere,
            } = decl
            {
                let code = if *quoted || *kind == syntax::CodeDeclKind::Type {
                    name.clone()
                } else {
                    name.replace(' ', "_")
                };
                if code.is_empty() || code.contains('"') {
                    r.note(Error::at(
                        *pos,
                        "a symbol in code is not empty and has no quotes",
                    ));
                    continue;
                }
                let id = code_id(*kind, &code);
                let kind = match kind {
                    syntax::CodeDeclKind::Type => CodeKind::Type,
                    syntax::CodeDeclKind::Operation => CodeKind::Operation,
                };
                if model.declared.iter().any(|d| d.id == id && d.kind == kind) {
                    r.note(Error::at(
                        *pos,
                        format!("\"{name}\" is already defined in code"),
                    ));
                    continue;
                }
                model.declared.push(CodeElement {
                    id: id.clone(),
                    name: id,
                    kind,
                    code,
                    description: description.clone(),
                    model: elsewhere.as_ref().map(|m| m.text.clone()),
                });
            }
        }
        // Operations before state machines, which call them.
        for decl in &doc.decls {
            if let Decl::Operation {
                name,
                params,
                result,
                refuses,
                description,
                cases,
            } = decl
            {
                let Some(id) = r.ok(r.name(name)) else {
                    continue;
                };
                if model.operations.iter().any(|o| o.id == id)
                    || model
                        .declared
                        .iter()
                        .any(|d| d.id == id && d.kind == CodeKind::Operation)
                {
                    r.note(Error::at(
                        name.pos,
                        format!("operation \"{}\" is already declared", name.words.join(" ")),
                    ));
                    continue;
                }
                let mut ps: Vec<Parameter> = Vec::new();
                for p in params {
                    let Some(q) = r.ok(r.param(p)) else {
                        r.fail(format!("{id}({})", camel(&p.name.words)));
                        continue;
                    };
                    if ps.iter().any(|o| o.name == q.name) {
                        r.note(Error::at(p.name.pos, "parameter declared twice"));
                        continue;
                    }
                    ps.push(q);
                }
                let result = r.ok(r.param(result));
                // A body sees the operation's parameters only.
                let scope = Scope {
                    model: &model,
                    class: None,
                    params: &ps,
                    post: false,
                    bound: None,
                };
                let mut body = Vec::new();
                for c in cases {
                    let condition = c.condition.as_ref().map(|g| r.expr(&scope, g)).transpose();
                    let value = c.result.as_ref().map(|v| r.expr(&scope, v)).transpose();
                    if let (Some(condition), Some(result)) = (r.ok(condition), r.ok(value)) {
                        body.push(Case { condition, result });
                    }
                }
                let Some(result) = result else {
                    continue;
                };
                model.operations.push(Operation {
                    id: id.clone(),
                    name: id,
                    params: ps,
                    result,
                    refuses: *refuses,
                    description: description.clone(),
                    cases: body,
                });
            }
        }
        // Derived values, in the order written: each sees the attributes of
        // its class and the derived values before it, so none depends on
        // itself.
        for decl in &doc.decls {
            let Decl::Derived {
                name,
                context,
                value,
                description,
            } = decl
            else {
                continue;
            };
            let Some(idx) = r.ok(r.own_class_index(context)) else {
                continue;
            };
            let n = camel(&name.words);
            let id = format!("{}.{n}", context.text);
            if r.find_attr(&model, Some(idx), &n).is_some()
                || r.find_derived(&model, Some(idx), &n).is_some()
            {
                r.note(Error::at(
                    name.pos,
                    format!(
                        "{} already has \"{}\": give the derived value another name",
                        context.text,
                        name.words.join(" ")
                    ),
                ));
                continue;
            }
            let scope = Scope {
                model: &model,
                class: Some(idx),
                params: &[],
                post: false,
                bound: None,
            };
            let Some(value) = r.ok(r.expr(&scope, value)) else {
                r.fail(id);
                continue;
            };
            model.classes[idx].derived.push(Derived {
                id,
                name: n,
                value,
                description: description.clone(),
            });
        }
        for decl in &doc.decls {
            if let Decl::Query(q) = decl
                && let Some(query) = r.query(&model, q)
            {
                if model.queries.iter().any(|o| o.id == query.id) {
                    r.note(Error::at(
                        q.name.pos,
                        format!("query \"{}\" is already declared", q.name.words.join(" ")),
                    ));
                } else {
                    model.queries.push(query);
                }
            }
        }
        for decl in &doc.decls {
            match decl {
                Decl::Rule {
                    name,
                    name_pos,
                    context,
                    condition,
                    description,
                } => {
                    let Some(idx) = r.ok(r.own_class_index(context)) else {
                        continue;
                    };
                    let words: Vec<String> = name.split(' ').map(str::to_string).collect();
                    let rule_name = camel(&words);
                    let id = format!("{}.{}", context.text, rule_name);
                    if model.classes[idx].invariants.iter().any(|i| i.id == id) {
                        r.note(Error::at(
                            *name_pos,
                            format!("rule \"{name}\" is already declared for {}", context.text),
                        ));
                        continue;
                    }
                    let scope = Scope {
                        model: &model,
                        class: Some(idx),
                        params: &[],
                        post: false,
                        bound: None,
                    };
                    let Some(expr) = r.ok(r.expr(&scope, condition)) else {
                        continue;
                    };
                    model.classes[idx].invariants.push(Invariant {
                        id,
                        name: rule_name,
                        expr,
                        description: description.clone(),
                    });
                }
                Decl::StateMachine {
                    name,
                    context,
                    states,
                    transitions,
                    description,
                } => {
                    let Some(idx) = r.ok(r.own_class_index(context)) else {
                        continue;
                    };
                    if model.classes[idx].statemachine.is_some() {
                        r.note(Error::at(
                            name.pos,
                            format!("{} already has a state machine", context.text),
                        ));
                        continue;
                    }
                    let Some(mut sm) = r.statemachine(&model, idx, name, states, transitions)
                    else {
                        continue;
                    };
                    sm.description = description.clone();
                    model.classes[idx].statemachine = Some(sm);
                }
                Decl::Association {
                    name,
                    ends,
                    description,
                } => {
                    if let Err(e) = r.declare_unique(&name.text, name.pos) {
                        r.note(e);
                        continue;
                    }
                    let mut out = Vec::new();
                    let mut seen = BTreeSet::new();
                    for end in ends {
                        let Some(end_name) = r.ok(r.name(&end.name)) else {
                            continue;
                        };
                        if !seen.insert(end_name.clone()) {
                            r.note(Error::at(end.name.pos, "association end declared twice"));
                            continue;
                        }
                        let participant = r
                            .classes
                            .get(&end.participant.text)
                            .map(|_| end.participant.text.clone());
                        let Some(participant) = participant else {
                            r.note(
                                Error::at(
                                    end.participant.pos,
                                    format!("unknown class {}", end.participant.text),
                                )
                                .about(&end.participant.text, r.class_names()),
                            );
                            continue;
                        };
                        out.push(AssociationEnd {
                            id: format!("{}.{}", name.text, end_name),
                            name: end_name,
                            participant,
                            multiplicity: multiplicity(end.mult, None),
                            description: end.description.clone(),
                        });
                    }
                    model.associations.push(Association {
                        id: name.text.clone(),
                        name: name.text.clone(),
                        ends: out,
                        description: description.clone(),
                    });
                }
                Decl::Enum { .. }
                | Decl::Class { .. }
                | Decl::Operation { .. }
                | Decl::Query(_)
                | Decl::Requirement(_)
                | Decl::Derived { .. }
                | Decl::Code { .. } => {}
            }
        }
        // Requirements last: they name every other kind of element.
        let names: Vec<String> = doc
            .decls
            .iter()
            .filter_map(|d| match d {
                Decl::Requirement(q) => Some(q.name.clone()),
                _ => None,
            })
            .collect();
        for decl in &doc.decls {
            if let Decl::Requirement(q) = decl
                && let Some(req) = r.requirement(&model, doc, &names, q)
            {
                if model.requirements.iter().any(|o| o.id == req.id) {
                    r.note(Error::at(
                        q.name_pos,
                        format!("requirement \"{}\" is already declared", q.name),
                    ));
                } else {
                    model.requirements.push(req);
                }
            }
        }
        model.enums.drain(..n_enums);
        model.classes.drain(..n_classes);
        model
    }
}

#[derive(Default)]
struct Resolver {
    /// Enumeration name -> literal names.
    enums: BTreeMap<String, Vec<String>>,
    /// Class name -> index in `Model::classes`.
    classes: BTreeMap<String, usize>,
    /// Superclass of each class, by name.
    supers: BTreeMap<String, Option<String>>,
    /// Every top-level name (types and associations share one namespace).
    names: BTreeSet<String>,
    /// Problems found so far, in the order found.
    errors: RefCell<Vec<Error>>,
    /// Elements skipped because of a problem: `Class.attribute`,
    /// `operation(parameter)`.
    failed: RefCell<BTreeSet<String>>,
    /// Positions of references to skipped elements: follow-on problems,
    /// not reported.
    quiet: RefCell<Vec<Pos>>,
    /// Every derived value written, `Class.name`, to explain a use before
    /// its declaration and an attempt to set one.
    derived: BTreeSet<String>,
    /// Type name -> the used model that declares it (step 32a).
    origin: BTreeMap<String, String>,
    /// Types of other models named here before they are known: only
    /// references to them are allowed.
    forward: BTreeSet<String>,
}

struct Scope<'m> {
    model: &'m Model,
    /// None: the body of an operation, which sees only its parameters.
    class: Option<usize>,
    params: &'m [Parameter],
    /// In a postcondition: `the X before the event` may be read.
    post: bool,
    /// The element of the innermost quantifier: what `its` refers to.
    bound: Option<syntax::Name>,
}

/// Whether the model text declares the element an item names (which may
/// still have been skipped because of a problem of its own).
fn written(
    doc: &Document,
    model: &Model,
    context: Option<&Ident>,
    item: &syntax::TraceItem,
) -> bool {
    use syntax::TraceItem as T;
    let Some(context) = context else {
        return false;
    };
    doc.decls.iter().any(|d| match (d, item) {
        (
            Decl::Rule {
                name, context: c, ..
            },
            T::Rule(text, _),
        ) => {
            // The rule, or one of that name skipped because its class does
            // not resolve.
            name == text
                && (c.text == context.text || !model.classes.iter().any(|k| k.name == c.text))
        }
        (Decl::StateMachine { context: c, .. }, _) if c.text != context.text => false,
        (Decl::StateMachine { name, .. }, T::StateMachine(m)) => name.text == m.text,
        (Decl::StateMachine { states, .. }, T::State(st)) => {
            states.iter().any(|x| x.name.text == st.text)
        }
        (
            Decl::StateMachine {
                name,
                states,
                transitions,
                ..
            },
            T::Transition {
                event,
                after,
                source,
                target,
                ..
            },
        ) => transitions.iter().any(|t| {
            // The same transition, or one of the same event and source that
            // was skipped (its target may be the misspelled part).
            let id = transition_id(
                &format!("{}.{}", context.text, name.text),
                &t.source.text,
                &t.target.text,
                &camel(&t.event.words),
                t.after,
            );
            let skipped = !model
                .classes
                .iter()
                .filter_map(|c| c.statemachine.as_ref())
                .any(|sm| sm.transitions.iter().any(|x| x.id == id));
            let same = t.event.words == event.words
                && t.after == *after
                && t.source.text == source.text
                && t.target.text == target.text;
            // A skipped transition of the same event that agrees on one end:
            // its other end may be the misspelled part.
            // Both ends of the item must be states the machine declares: a
            // misspelled end in the item itself is its own problem.
            let declared = |x: &Ident| states.iter().any(|st| st.name.text == x.text);
            same || (skipped
                && t.event.words == event.words
                && declared(source)
                && declared(target)
                && (t.source.text == source.text || t.target.text == target.text))
        }),
        _ => false,
    })
}

/// The first character of a text in quotes, where a correction of the
/// text starts.
fn inside_quotes(pos: Pos) -> Pos {
    Pos {
        column: pos.column + 1,
        ..pos
    }
}

/// Where an item of a requirement is written.
fn item_pos(item: &syntax::TraceItem) -> Pos {
    use syntax::TraceItem as T;
    match item {
        T::Element(i) | T::StateMachine(i) | T::State(i) => i.pos,
        T::Attribute(n) | T::Operation(n) | T::Query(n) => n.pos,
        T::Rule(_, pos) | T::Transition { pos, .. } => *pos,
    }
}

fn multiplicity(m: Mult, max: Option<i64>) -> Multiplicity {
    let (lower, upper) = match m {
        Mult::One => (1, Some(1)),
        Mult::Optional => (0, Some(1)),
        Mult::List => (0, max),
        Mult::OneOrMore => (1, None),
    };
    Multiplicity { lower, upper }
}

impl Resolver {
    fn note(&self, e: Error) {
        self.errors.borrow_mut().push(e);
    }

    /// The value, or `None` after noting the problem.
    fn ok<T>(&self, r: Result<T, Error>) -> Option<T> {
        r.map_err(|e| self.note(e)).ok()
    }

    fn class_names(&self) -> Vec<String> {
        self.classes.keys().cloned().collect()
    }

    /// The attributes visible in a class (its own and inherited), as
    /// written; only lists when `lists`.
    fn attr_names(&self, model: &Model, class: Option<usize>, lists: bool) -> Vec<String> {
        let mut out = Vec::new();
        let mut cur = class;
        while let Some(i) = cur {
            let c = &model.classes[i];
            out.extend(
                c.attrs
                    .iter()
                    .filter(|a| !lists || a.multiplicity.upper != Some(1))
                    .map(|a| words(&a.name)),
            );
            if !lists {
                out.extend(c.derived.iter().map(|d| words(&d.name)));
            }
            cur = c
                .superclass
                .as_ref()
                .and_then(|s| self.classes.get(s).copied());
        }
        out
    }

    fn fail(&self, key: String) {
        self.failed.borrow_mut().insert(key);
    }

    /// A reference to `key` that does not resolve: a follow-on problem (not
    /// reported) when `key` was skipped because of its own problem.
    fn missing(&self, key: &str, e: Error) -> Error {
        if self.failed.borrow().contains(key) {
            self.quiet.borrow_mut().push(e.pos);
        }
        e
    }

    fn declare_unique(&mut self, name: &str, pos: Pos) -> Result<(), Error> {
        if self.names.insert(name.to_string()) {
            Ok(())
        } else if let Some(m) = self.origin.get(name) {
            Err(Error::at(
                pos,
                format!("{name} is already declared by {m}, which this model uses"),
            ))
        } else {
            Err(Error::at(pos, format!("{name} is already declared")))
        }
    }

    fn declare_types(&mut self, doc: &Document, imported: usize) {
        let mut class_count = imported;
        for decl in &doc.decls {
            match decl {
                Decl::Enum { name, literals, .. } => {
                    if let Err(e) = self.declare_unique(&name.text, name.pos) {
                        self.note(e);
                    }
                    self.enums.insert(
                        name.text.clone(),
                        literals.iter().map(|l| l.name.text.clone()).collect(),
                    );
                }
                Decl::Code {
                    kind: syntax::CodeDeclKind::Type,
                    name,
                    pos,
                    model: None,
                    ..
                } => {
                    if let Err(e) = self.declare_unique(name, *pos) {
                        self.note(e);
                    }
                }
                Decl::Class {
                    name, superclass, ..
                } => {
                    if let Err(e) = self.declare_unique(&name.text, name.pos) {
                        self.note(e);
                    }
                    self.classes.insert(name.text.clone(), class_count);
                    self.supers.insert(
                        name.text.clone(),
                        superclass.as_ref().map(|s| s.text.clone()),
                    );
                    class_count += 1;
                }
                _ => {}
            }
        }
    }

    fn name(&self, name: &Name) -> Result<String, Error> {
        if let Some(bad) = name.words.iter().find(|w| !is_valid_word(w)) {
            return Err(Error::at(
                name.pos,
                format!("\"{bad}\": name words use lowercase letters and digits only"),
            ));
        }
        Ok(camel(&name.words))
    }

    fn param(&self, p: &ParamDecl) -> Result<Parameter, Error> {
        Ok(Parameter {
            name: self.name(&p.name)?,
            r#type: self.type_ref(&p.ty)?,
            range: p.range.map(|r| Range {
                min: r.min,
                max: r.max,
            }),
            length: p.length,
            capacity: p.capacity,
        })
    }

    /// A class of this model, to give rules, derived values or a state
    /// machine: a used model's classes are complete where they are declared.
    fn own_class_index(&self, id: &Ident) -> Result<usize, Error> {
        if let Some(m) = self.origin.get(&id.text) {
            return Err(Error::at(
                id.pos,
                format!(
                    "{} is declared by {m}: write its rules, derived values and state machine there",
                    id.text
                ),
            ));
        }
        self.class_index(id)
    }

    fn class_index(&self, id: &Ident) -> Result<usize, Error> {
        self.classes.get(&id.text).copied().ok_or_else(|| {
            Error::at(id.pos, format!("unknown class {}", id.text))
                .about(&id.text, self.class_names())
        })
    }

    fn enumeration(&self, name: &Ident, literals: &[LiteralDecl]) -> Enum {
        let mut seen = BTreeSet::new();
        let mut out = Vec::new();
        for LiteralDecl {
            name: l,
            description,
        } in literals
        {
            if !seen.insert(&l.text) {
                self.note(Error::at(l.pos, format!("{} is listed twice", l.text)));
                continue;
            }
            out.push(EnumLiteral {
                id: format!("{}.{}", name.text, l.text),
                name: l.text.clone(),
                description: description.clone(),
            });
        }
        Enum {
            id: name.text.clone(),
            name: name.text.clone(),
            literals: out,
            description: None,
        }
    }

    fn type_ref(&self, ty: &Ident) -> Result<TypeRef, Error> {
        let prim = match ty.text.as_str() {
            "text" => Some(PrimType::String),
            "integer" => Some(PrimType::Int),
            "decimal" => Some(PrimType::Decimal),
            "boolean" => Some(PrimType::Bool),
            "identifier" => Some(PrimType::Id),
            _ => None,
        };
        if let Some(prim) = prim {
            Ok(TypeRef::PrimTypeRef { prim })
        } else if self.enums.contains_key(&ty.text) {
            Ok(TypeRef::EnumTypeRef {
                target: ty.text.clone(),
            })
        } else if self.classes.contains_key(&ty.text) {
            Ok(TypeRef::ClassTypeRef {
                target: ty.text.clone(),
            })
        } else {
            let prims = ["text", "integer", "decimal", "boolean", "identifier"];
            Err(
                Error::at(ty.pos, format!("unknown type {}", ty.text)).about(
                    &ty.text,
                    prims
                        .iter()
                        .map(|p| (*p).to_string())
                        .chain(self.enums.keys().cloned())
                        .chain(self.class_names()),
                ),
            )
        }
    }

    fn attribute(&self, class: &str, decl: &AttrDecl) -> Result<Attribute, Error> {
        let name = self.name(&decl.name)?;
        let TypeSpec {
            mult,
            max,
            reference,
            ty,
            length,
        } = &decl.spec;
        let r#type = self.type_ref(ty)?;
        if *reference && !matches!(r#type, TypeRef::ClassTypeRef { .. }) {
            return Err(Error::at(ty.pos, "only a class can be referred to"));
        }
        if !*reference && self.forward.contains(&ty.text) {
            return Err(Error::at(
                ty.pos,
                format!(
                    "{} is defined in {}, named here before it is known: write \"reference to {}\", or use {}",
                    ty.text, self.origin[&ty.text], ty.text, self.origin[&ty.text]
                ),
            ));
        }
        Ok(Attribute {
            id: format!("{class}.{name}"),
            name,
            kind: if *reference {
                AttrKind::Ref
            } else {
                AttrKind::Value
            },
            r#type,
            multiplicity: multiplicity(*mult, *max),
            range: decl.range.map(|r| Range {
                min: r.min,
                max: r.max,
            }),
            initial: match &decl.initial {
                Some(e) => Some(self.literal(e)?),
                None => None,
            },
            length: *length,
            description: decl.description.clone(),
        })
    }

    fn class(
        &self,
        name: &Ident,
        is_abstract: bool,
        superclass: Option<&Ident>,
        attrs: &[AttrDecl],
    ) -> Class {
        let mut superclass = superclass;
        if let Some(s) = superclass
            && !self.classes.contains_key(&s.text)
        {
            self.note(
                Error::at(s.pos, format!("unknown class {}", s.text))
                    .about(&s.text, self.class_names()),
            );
            superclass = None;
        }
        let mut out: Vec<Attribute> = Vec::new();
        for a in attrs {
            let Some(attr) = self.ok(self.attribute(&name.text, a)) else {
                self.fail(format!("{}.{}", name.text, camel(&a.name.words)));
                continue;
            };
            if out.iter().any(|b| b.name == attr.name) {
                self.note(Error::at(a.name.pos, "attribute declared twice"));
                continue;
            }
            out.push(attr);
        }
        Class {
            id: name.text.clone(),
            name: name.text.clone(),
            r#abstract: is_abstract,
            superclass: superclass.map(|s| s.text.clone()),
            attrs: out,
            derived: Vec::new(),
            invariants: Vec::new(),
            statemachine: None,
            description: None,
        }
    }

    fn check_inheritance(&self, model: &Model) {
        for class in &model.classes {
            let mut seen = BTreeSet::from([class.name.clone()]);
            let mut cur = class.superclass.clone();
            while let Some(s) = cur {
                if !seen.insert(s.clone()) {
                    self.note(Error::at(
                        Pos::default(),
                        format!("{} inherits from itself", class.name),
                    ));
                    break;
                }
                cur = self.supers.get(&s).cloned().flatten();
            }
        }
    }

    /// Attributes visible in a class: its own, then inherited ones.
    fn find_attr<'m>(
        &self,
        model: &'m Model,
        class: Option<usize>,
        name: &str,
    ) -> Option<&'m Attribute> {
        let mut cur = class;
        while let Some(i) = cur {
            let c = &model.classes[i];
            if let Some(a) = c.attrs.iter().find(|a| a.name == name) {
                return Some(a);
            }
            cur = c
                .superclass
                .as_ref()
                .and_then(|s| self.classes.get(s).copied());
        }
        None
    }

    /// A derived value of the class or of a superclass, by IR name.
    fn find_derived<'m>(
        &self,
        model: &'m Model,
        class: Option<usize>,
        name: &str,
    ) -> Option<&'m Derived> {
        let mut cur = class;
        while let Some(i) = cur {
            let c = &model.classes[i];
            if let Some(d) = c.derived.iter().find(|d| d.name == name) {
                return Some(d);
            }
            cur = c
                .superclass
                .as_ref()
                .and_then(|s| self.classes.get(s).copied());
        }
        None
    }

    fn statemachine(
        &self,
        model: &Model,
        class: usize,
        name: &Ident,
        states: &[syntax::StateDecl],
        transitions: &[syntax::TransitionDecl],
    ) -> Option<StateMachine> {
        let class_name = &model.classes[class].name;
        let sm_id = format!("{class_name}.{}", name.text);
        let mut out_states = Vec::new();
        let mut initial = None;
        for s in states {
            if out_states.iter().any(|o: &State| o.name == s.name.text) {
                self.note(Error::at(
                    s.name.pos,
                    format!("state {} is listed twice", s.name.text),
                ));
                continue;
            }
            let id = format!("{sm_id}.{}", s.name.text);
            if s.initial {
                if initial.is_some() {
                    self.note(Error::at(s.name.pos, "only one state can be initial"));
                } else {
                    initial = Some(id.clone());
                }
            }
            out_states.push(State {
                id,
                name: s.name.text.clone(),
                r#final: s.is_final,
                description: s.description.clone(),
            });
        }
        if initial.is_none() {
            self.note(Error::at(name.pos, "mark one state as (initial)"));
        }
        let state_id = |s: &Ident| -> Result<String, Error> {
            if out_states.iter().any(|o| o.name == s.text) {
                Ok(format!("{sm_id}.{}", s.text))
            } else {
                Err(Error::at(s.pos, format!("unknown state {}", s.text))
                    .about(&s.text, out_states.iter().map(|o| o.name.clone())))
            }
        };
        let mut out_transitions: Vec<Transition> = Vec::new();
        for t in transitions {
            if let Some(tr) = self.transition(model, class, &sm_id, t, &state_id) {
                if out_transitions.iter().any(|o| o.id == tr.id) {
                    self.note(Error::at(t.pos, "this transition is declared twice"));
                    continue;
                }
                out_transitions.push(tr);
            }
        }
        Some(StateMachine {
            id: sm_id,
            name: name.text.clone(),
            initial: initial?,
            states: out_states,
            transitions: out_transitions,
            description: None,
        })
    }

    /// One transition; every problem in it is noted (it is then skipped).
    fn transition(
        &self,
        model: &Model,
        class: usize,
        sm_id: &str,
        t: &syntax::TransitionDecl,
        state_id: &dyn Fn(&Ident) -> Result<String, Error>,
    ) -> Option<Transition> {
        let class_name = &model.classes[class].name;
        let before = self.errors.borrow().len();
        let source = self.ok(state_id(&t.source));
        let target = self.ok(state_id(&t.target));
        let event = self.ok(self.name(&t.event));
        if t.after.is_none() && event.as_deref() == Some(super::names::TICK) {
            self.note(Error::at(
                t.event.pos,
                "\"time passes\" is the event of timed transitions (\"after 30 seconds, …\"): give this event another name",
            ));
        }
        if t.after.is_some()
            && self
                .find_attr(model, Some(class), crate::time::COUNTER)
                .is_some()
        {
            self.note(Error::at(
                t.event.pos,
                "a class with timed transitions keeps its time in the state in \"time in state\": rename that attribute",
            ));
        }
        let mut params = Vec::new();
        for decl in &t.params {
            let p = &decl.name;
            let Some(pname) = self.ok(self.name(p)) else {
                continue;
            };
            if params.iter().any(|q: &Parameter| q.name == pname) {
                self.note(Error::at(p.pos, "parameter declared twice"));
                continue;
            }
            if self.find_attr(model, Some(class), &pname).is_some() {
                self.note(Error::at(
                    p.pos,
                    format!(
                        "parameter \"{}\" has the same name as an attribute",
                        p.words.join(" ")
                    ),
                ));
                continue;
            }
            if let Some(q) = self.ok(self.param(decl)) {
                params.push(q);
            }
        }
        let scope = Scope {
            model,
            class: Some(class),
            params: &params,
            post: false,
            bound: None,
        };
        let guard = self.ok(t.guard.as_ref().map(|g| self.expr(&scope, g)).transpose());
        let post_scope = Scope {
            post: true,
            bound: scope.bound.clone(),
            ..scope
        };
        let afterwards = self.ok(t
            .afterwards
            .as_ref()
            .map(|g| self.expr(&post_scope, g))
            .transpose());
        let mut effect = Vec::new();
        for (target, value) in &t.effects {
            let attr = self.name(target).and_then(|tname| {
                self.find_attr(model, Some(class), &tname).ok_or_else(|| {
                    self.missing_attr(
                        model,
                        Some(class),
                        &tname,
                        Error::at(
                            target.pos,
                            format!(
                                "{class_name} has no attribute \"{}\"",
                                target.words.join(" ")
                            ),
                        )
                        .about(
                            target.words.join(" "),
                            self.attr_names(model, Some(class), false),
                        ),
                    )
                })
            });
            let attr = self.ok(attr);
            let value = self.ok(self.expr(&scope, value));
            if let (Some(attr), Some(value)) = (attr, value) {
                effect.push(Assignment {
                    target: attr.id.clone(),
                    value,
                });
            }
        }
        let mut updates = Vec::new();
        for (target, value) in &t.updates {
            let attr = self.ok(self.list_attr(&scope, target));
            let value = self.ok(value.as_ref().map(|v| self.expr(&scope, v)).transpose());
            if let (Some(attr), Some(value)) = (attr, value) {
                updates.push(ListUpdate {
                    target: attr.id.clone(),
                    op: if value.is_some() {
                        ListOp::Append
                    } else {
                        ListOp::Clear
                    },
                    value,
                });
            }
        }
        let mut calls = Vec::new();
        for c in &t.calls {
            let attr = self.name(&c.target).and_then(|tname| {
                self.find_attr(model, Some(class), &tname).ok_or_else(|| {
                    self.missing_attr(
                        model,
                        Some(class),
                        &tname,
                        Error::at(
                            c.target.pos,
                            format!(
                                "{class_name} has no attribute \"{}\"",
                                c.target.words.join(" ")
                            ),
                        )
                        .about(
                            c.target.words.join(" "),
                            self.attr_names(model, Some(class), false),
                        ),
                    )
                })
            });
            let attr = self.ok(attr);
            let op = self.name(&c.operation).and_then(|oname| {
                model
                    .operations
                    .iter()
                    .find(|o| o.id == oname)
                    .ok_or_else(|| {
                        Error::at(
                            c.operation.pos,
                            format!("there is no operation \"{}\"", c.operation.words.join(" ")),
                        )
                        .about(
                            c.operation.words.join(" "),
                            model.operations.iter().map(|o| words(&o.name)),
                        )
                    })
            });
            let op = self.ok(op);
            let args: Vec<Option<Expr>> = c
                .args
                .iter()
                .map(|a| self.ok(self.expr(&scope, a)))
                .collect();
            if let (Some(attr), Some(op)) = (attr, op)
                && args.iter().all(Option::is_some)
            {
                calls.push(Call {
                    target: attr.id.clone(),
                    operation: op.id.clone(),
                    args: args.into_iter().flatten().collect(),
                    refuse: c.refuse,
                });
            }
        }
        if self.errors.borrow().len() > before {
            return None;
        }
        let (source, target, event, guard, afterwards) =
            (source?, target?, event?, guard?, afterwards?);
        Some(Transition {
            id: transition_id(sm_id, &t.source.text, &t.target.text, &event, t.after),
            after: t.after,
            source,
            target,
            event: Event {
                name: event,
                params: params.clone(),
            },
            guard,
            effect,
            updates,
            calls,
            afterwards,
            description: t.description.clone(),
        })
    }

    /// A reference to an attribute that does not resolve: a follow-on
    /// problem when the attribute (in the class or a superclass) was skipped.
    fn missing_attr(&self, model: &Model, class: Option<usize>, name: &str, e: Error) -> Error {
        // Looked up as an attribute only where values are set or listed.
        if self.find_derived(model, class, name).is_some() {
            return Error::at(
                e.pos,
                format!(
                    "the {} is a derived value: it is computed from the others, never set",
                    words(name)
                ),
            );
        }
        let mut cur = class;
        while let Some(i) = cur {
            let c = &model.classes[i];
            let key = format!("{}.{name}", c.name);
            if self.failed.borrow().contains(&key) {
                return self.missing(&key, e);
            }
            if self.derived.contains(&key) {
                return Error::at(
                    e.pos,
                    format!(
                        "the {} is a derived value written later: write each derived value before the ones that use it; none may use itself",
                        words(name)
                    ),
                );
            }
            cur = c
                .superclass
                .as_ref()
                .and_then(|s| self.classes.get(s).copied());
        }
        e
    }

    /// A requirement: what it refines and the identifiers of the elements
    /// that meet it. `names`: every requirement of the model.
    fn requirement(
        &self,
        model: &Model,
        doc: &Document,
        names: &[String],
        q: &syntax::RequirementDecl,
    ) -> Option<Requirement> {
        if q.description.is_none() {
            self.note(Error::at(
                q.name_pos,
                format!(
                    "requirement \"{}\" says what it requires in a description (\">\") right after its first line",
                    q.name
                ),
            ));
            return None;
        }
        let class = match &q.context {
            Some(c) => Some(self.ok(self.class_index(c))?),
            None => None,
        };
        let mut refines: Vec<String> = Vec::new();
        for (name, pos) in &q.refines {
            let id = format!("requirement.{name}");
            if !names.contains(name) {
                self.note(
                    Error::at(
                        inside_quotes(*pos),
                        format!(
                            "requirement \"{}\" refines \"{name}\", which does not exist",
                            q.name
                        ),
                    )
                    .about(name.clone(), names.iter().cloned()),
                );
            } else if *name == q.name {
                self.note(Error::at(*pos, "a requirement does not refine itself"));
            } else if refines.contains(&id) {
                self.note(Error::at(*pos, format!("\"{name}\" is named twice")));
            } else {
                refines.push(id);
            }
        }
        let mut satisfied_by: Vec<String> = Vec::new();
        for item in &q.items {
            let traced = self.trace_item(model, class, item).map_err(|mut e| {
                // An element written in the model but skipped because of
                // its own problem: a follow-on, not reported again.
                if written(doc, model, q.context.as_ref(), item) {
                    self.quiet.borrow_mut().push(e.pos);
                }
                e.message = format!(
                    "requirement \"{}\" names an element that does not exist: {} (if a change removed it, remove it from the requirement or name what meets the requirement now)",
                    q.name, e.message
                );
                e
            });
            let Some(id) = self.ok(traced) else {
                continue;
            };
            if satisfied_by.contains(&id) {
                self.note(Error::at(
                    item_pos(item),
                    "this element is named twice in the requirement",
                ));
            } else {
                satisfied_by.push(id);
            }
        }
        Some(Requirement {
            id: format!("requirement.{}", q.name),
            name: q.name.clone(),
            context: q.context.as_ref().map(|c| c.text.clone()),
            satisfied_by,
            refines,
            description: q.description.clone(),
        })
    }

    /// The identifier of the element a requirement's item names.
    fn trace_item(
        &self,
        model: &Model,
        class: Option<usize>,
        item: &syntax::TraceItem,
    ) -> Result<String, Error> {
        use syntax::TraceItem as T;
        if let T::Element(e) = item {
            let known = self.classes.contains_key(&e.text)
                || self.enums.contains_key(&e.text)
                || model.associations.iter().any(|a| a.id == e.text);
            if known {
                return Ok(e.text.clone());
            }
            let mut all: Vec<String> = self.classes.keys().cloned().collect();
            all.extend(self.enums.keys().cloned());
            all.extend(model.associations.iter().map(|a| a.id.clone()));
            return Err(self.missing(
                &e.text,
                Error::at(
                    e.pos,
                    format!("there is no class, enumeration or association {}", e.text),
                )
                .about(e.text.clone(), all),
            ));
        }
        if let T::Operation(n) = item {
            let id = self.name(n)?;
            let mut all = model.operations.iter().map(|o| o.id.clone()).chain(
                model
                    .declared
                    .iter()
                    .filter(|d| d.kind == CodeKind::Operation)
                    .map(|d| d.id.clone()),
            );
            if all.any(|o| o == id) {
                return Ok(id);
            }
            let all = model.operations.iter().map(|o| words(&o.name));
            return Err(Error::at(
                n.pos,
                format!("there is no operation \"{}\"", n.words.join(" ")),
            )
            .about(n.words.join(" "), all));
        }
        if let T::Query(n) = item {
            let id = format!("query.{}", self.name(n)?);
            if model.queries.iter().any(|q| q.id == id) {
                return Ok(id);
            }
            let all = model.queries.iter().map(|q| words(&q.name));
            return Err(Error::at(
                n.pos,
                format!("there is no query \"{}\"", n.words.join(" ")),
            )
            .about(n.words.join(" "), all));
        }
        let Some(idx) = class else {
            return Err(Error::at(
                item_pos(item),
                "a requirement names the rules, attributes, states and transitions of the class it is for: write \"for a CLASS\" after its name",
            ));
        };
        let c = &model.classes[idx];
        let machine = |pos: Pos| {
            c.statemachine
                .as_ref()
                .ok_or_else(|| Error::at(pos, format!("{} has no state machine", c.name)))
        };
        match item {
            T::Attribute(n) => {
                let name = self.name(n)?;
                match self.find_attr(model, class, &name) {
                    Some(a) => Ok(a.id.clone()),
                    None => Err(self.missing_attr(
                        model,
                        class,
                        &name,
                        Error::at(
                            n.pos,
                            format!("{} has no attribute \"{}\"", c.name, n.words.join(" ")),
                        )
                        .about(n.words.join(" "), self.attr_names(model, class, false)),
                    )),
                }
            }
            T::Rule(text, pos) => {
                let w: Vec<String> = text.split(' ').map(str::to_string).collect();
                let id = format!("{}.{}", c.name, camel(&w));
                if c.invariants.iter().any(|i| i.id == id) {
                    Ok(id)
                } else {
                    Err(Error::at(
                        inside_quotes(*pos),
                        format!("{} has no rule \"{text}\"", c.name),
                    )
                    .about(text.clone(), c.invariants.iter().map(|i| words(&i.name))))
                }
            }
            T::StateMachine(m) => {
                let sm = machine(m.pos)?;
                if sm.name == m.text {
                    Ok(sm.id.clone())
                } else {
                    Err(Error::at(
                        m.pos,
                        format!(
                            "the state machine of {} is {}, not {}",
                            c.name, sm.name, m.text
                        ),
                    )
                    .about(m.text.clone(), [sm.name.clone()]))
                }
            }
            T::State(st) => {
                let sm = machine(st.pos)?;
                match sm.states.iter().find(|x| x.name == st.text) {
                    Some(x) => Ok(x.id.clone()),
                    None => Err(
                        Error::at(st.pos, format!("{} has no state {}", sm.name, st.text))
                            .about(st.text.clone(), sm.states.iter().map(|x| x.name.clone())),
                    ),
                }
            }
            T::Transition {
                event,
                after,
                source,
                target,
                pos,
            } => {
                let sm = machine(*pos)?;
                let id = transition_id(
                    &sm.id,
                    &source.text,
                    &target.text,
                    &self.name(event)?,
                    *after,
                );
                let states: Vec<String> = sm.states.iter().map(|x| x.name.clone()).collect();
                if sm.transitions.iter().any(|t| t.id == id) {
                    Ok(id)
                } else if let Some(bad) = [source, target]
                    .into_iter()
                    .find(|x| !states.contains(&x.text))
                {
                    Err(
                        Error::at(bad.pos, format!("{} has no state {}", sm.name, bad.text))
                            .about(bad.text.clone(), states),
                    )
                } else if !sm
                    .transitions
                    .iter()
                    .any(|t| t.event.name == camel(&event.words))
                {
                    let events = sm.transitions.iter().map(|t| words(&t.event.name));
                    Err(Error::at(
                        event.pos,
                        format!("{} has no event \"{}\"", sm.name, event.words.join(" ")),
                    )
                    .about(event.words.join(" "), events))
                } else {
                    Err(Error::at(
                        *pos,
                        format!(
                            "{} has no transition \"on {}, {} becomes {}\"",
                            sm.name,
                            event.words.join(" "),
                            source.text,
                            target.text
                        ),
                    ))
                }
            }
            T::Element(_) | T::Operation(_) | T::Query(_) => unreachable!("handled above"),
        }
    }

    fn enum_literal(&self, id: &Ident) -> Result<Expr, Error> {
        let owners: Vec<&String> = self
            .enums
            .iter()
            .filter(|(_, ls)| ls.contains(&id.text))
            .map(|(e, _)| e)
            .collect();
        match owners.as_slice() {
            [owner] => Ok(Expr::EnumLit {
                literal: format!("{owner}.{}", id.text),
            }),
            [] => Err(Error::at(
                id.pos,
                format!("{} is not a value of any enumeration", id.text),
            )
            .about(&id.text, self.enums.values().flatten().cloned())),
            _ => Err(Error::at(
                id.pos,
                format!("{} is a value of several enumerations", id.text),
            )),
        }
    }

    /// An initial value: a literal (a number, text, true or false, or an
    /// enumeration value).
    fn literal(&self, e: &syntax::Expr) -> Result<Expr, Error> {
        use syntax::Expr as S;
        match e {
            S::Number(n, pos) => number(n, false, *pos),
            S::Negative(inner) => match inner.as_ref() {
                S::Number(n, pos) => number(n, true, *pos),
                _ => Err(Error::at(Pos::default(), "an initial value is a literal")),
            },
            S::Text(s) => Ok(Expr::StringLit { value: s.clone() }),
            S::Bool(b) => Ok(Expr::BoolLit { value: *b }),
            S::Upper(id) => self.enum_literal(id),
            S::The(name) => Err(Error::at(
                name.pos,
                "an initial value is a literal, such as 0, \"text\", true or an enumeration value",
            )),
            _ => Err(Error::at(Pos::default(), "an initial value is a literal")),
        }
    }

    /// A list attribute named in a scope.
    fn list_attr<'m>(&self, scope: &Scope<'m>, name: &Name) -> Result<&'m Attribute, Error> {
        let n = self.name(name)?;
        let Some(attr) = self.find_attr(scope.model, scope.class, &n) else {
            let owner = match scope.class {
                Some(c) => scope.model.classes[c].name.clone(),
                None => "an operation".to_string(),
            };
            return Err(self.missing_attr(
                scope.model,
                scope.class,
                &n,
                Error::at(
                    name.pos,
                    format!("{owner} has no attribute \"{}\"", name.words.join(" ")),
                )
                .about(
                    name.words.join(" "),
                    self.attr_names(scope.model, scope.class, true),
                ),
            ));
        };
        if attr.multiplicity.upper == Some(1) {
            return Err(Error::at(
                name.pos,
                format!(
                    "the {} is not a list: only a list attribute (\"list of ...\") has elements",
                    name.words.join(" ")
                ),
            ));
        }
        Ok(attr)
    }

    /// `there is a VAR of the LIST such that BODY`, `for each VAR of the LIST,
    /// BODY`: the element is named in the body like a parameter, with the
    /// list's type, range and length.
    /// A query: a finder (`each Order such that …`), its condition read on
    /// each stored object of the class as a rule is; or the elements of a
    /// list of a class (`for a Sampler: each reading of the readings such
    /// that …`), the element read like a parameter.
    fn query(&self, model: &Model, q: &syntax::QueryDecl) -> Option<Query> {
        let name = self.ok(self.name(&q.name))?;
        let id = format!("query.{name}");
        let mut params: Vec<Parameter> = Vec::new();
        for p in &q.params {
            let x = self.ok(self.param(p))?;
            if params.iter().any(|o| o.name == x.name) {
                self.note(Error::at(p.name.pos, "parameter declared twice"));
                return None;
            }
            params.push(x);
        }
        let mut query = Query {
            id,
            name,
            context: None,
            params,
            element: None,
            selects: None,
            list: None,
            condition: None,
            projection: None,
            distinct: q.distinct,
            description: q.description.clone(),
        };
        let class;
        let mut scope_params = query.params.clone();
        match (&q.selects, &q.element, &q.list) {
            (Some(c), _, _) => {
                if let Some(ctx) = &q.context {
                    self.note(Error::at(
                        ctx.pos,
                        "a finder (\"each Order\") selects stored objects: it is not for a class",
                    ));
                    return None;
                }
                class = self.ok(self.class_index(c))?;
                query.selects = Some(c.text.clone());
                if let Some(p) = &q.projection {
                    let n = self.ok(self.name(p))?;
                    match self.find_attr(model, Some(class), &n) {
                        Some(a) if a.multiplicity.upper == Some(1) => {
                            query.projection = Some(a.id.clone());
                        }
                        _ => {
                            let single: Vec<String> = self
                                .attr_names(model, Some(class), false)
                                .into_iter()
                                .filter(|w| !self.attr_names(model, Some(class), true).contains(w))
                                .collect();
                            self.note(
                                self.missing_attr(
                                    model,
                                    Some(class),
                                    &n,
                                    Error::at(
                                        p.pos,
                                        format!(
                                            "{} has no single-valued attribute \"{}\"",
                                            c.text,
                                            p.words.join(" ")
                                        ),
                                    )
                                    .about(p.words.join(" "), single),
                                ),
                            );
                            return None;
                        }
                    }
                }
            }
            (None, Some(element), Some(list)) => {
                let Some(ctx) = &q.context else {
                    self.note(Error::at(
                        list.pos,
                        "a query of a list says whose list it reads: \"Query NAME for a CLASS\"",
                    ));
                    return None;
                };
                class = self.ok(self.class_index(ctx))?;
                if let Some(p) = &q.projection {
                    self.note(Error::at(
                        p.pos,
                        "the elements of a list are values: they have no attributes",
                    ));
                    return None;
                }
                query.context = Some(ctx.text.clone());
                let scope = Scope {
                    model,
                    class: Some(class),
                    params: &query.params,
                    post: false,
                    bound: None,
                };
                let attr = self.ok(self.list_attr(&scope, list))?;
                let v = self.ok(self.name(element))?;
                if query.params.iter().any(|p| p.name == v)
                    || self.find_attr(model, Some(class), &v).is_some()
                {
                    self.note(Error::at(
                        element.pos,
                        format!(
                            "\"{}\" already names an attribute or parameter: give the element another name",
                            element.words.join(" ")
                        ),
                    ));
                    return None;
                }
                scope_params.push(Parameter {
                    name: v.clone(),
                    r#type: attr.r#type.clone(),
                    range: attr.range.clone(),
                    length: attr.length,
                    capacity: None,
                });
                query.list = Some(attr.id.clone());
                query.element = Some(v);
            }
            _ => return None,
        }
        if let Some(c) = &q.condition {
            let scope = Scope {
                model,
                class: Some(class),
                params: &scope_params,
                post: false,
                bound: None,
            };
            query.condition = Some(self.ok(self.expr(&scope, c))?);
        }
        Some(query)
    }

    /// The class of an object read by `the X of …`: an element of a list of
    /// objects in a quantifier, or an attribute of a class type; references
    /// are not followed.
    fn object_class(&self, scope: &Scope<'_>, name: &Name, object: &Expr) -> Result<String, Error> {
        let ty = match object {
            Expr::ParamRef { name } => scope
                .params
                .iter()
                .find(|p| &p.name == name)
                .map(|p| p.r#type.clone()),
            Expr::AttrRef { attr } | Expr::Member { attr, .. } => scope
                .model
                .classes
                .iter()
                .flat_map(|c| &c.attrs)
                .find(|a| &a.id == attr)
                .map(crate::expr::read_type),
            _ => None,
        };
        if let Some(r) = references(object, scope) {
            return Err(Error::at(
                name.pos,
                format!(
                    "\"the {} of …\" follows {r}, a reference: a reference reads as the identifier of the object it names (compare it with \"the id of …\"); following it is navigation through associations, not generated yet",
                    name.words.join(" ")
                ),
            ));
        }
        match ty {
            Some(crate::ir::TypeRef::ClassTypeRef { target }) => Ok(target),
            _ => Err(Error::at(
                name.pos,
                format!(
                    "\"the {} of …\" reads an attribute of an object: what follows \"of\" is not one (only an element of a list of objects, or an attribute whose type is a class, has attributes)",
                    name.words.join(" ")
                ),
            )),
        }
    }

    /// `for each end of the ends of the association, …`: the variable, the
    /// list attribute of the object's class, the object and the condition.
    fn quantified_of(
        &self,
        scope: &Scope<'_>,
        var: &Name,
        list: &Name,
        object: &syntax::Expr,
        body: &syntax::Expr,
    ) -> Result<(String, String, Expr, Expr), Error> {
        let object = self.expr(scope, object)?;
        let target = self.object_class(scope, list, &object)?;
        let class = self.classes.get(&target).copied();
        let n = self.name(list)?;
        let attr = self
            .find_attr(scope.model, class, &n)
            .filter(|a| a.multiplicity.upper != Some(1))
            .ok_or_else(|| {
                Error::at(
                    list.pos,
                    format!("{target} has no list \"{}\"", list.words.join(" ")),
                )
                .about(
                    list.words.join(" "),
                    self.attr_names(scope.model, class, true),
                )
            })?;
        let v = self.name(var)?;
        if scope.params.iter().any(|p| p.name == v)
            || self.find_attr(scope.model, scope.class, &v).is_some()
        {
            return Err(Error::at(
                var.pos,
                format!(
                    "\"{}\" already names an attribute or parameter: give the element another name",
                    var.words.join(" ")
                ),
            ));
        }
        let mut params = scope.params.to_vec();
        params.push(Parameter {
            name: v.clone(),
            r#type: crate::expr::read_type(attr),
            range: attr.range.clone(),
            length: attr.length,
            capacity: None,
        });
        let inner = Scope {
            model: scope.model,
            class: scope.class,
            params: &params,
            post: scope.post,
            bound: Some(var.clone()),
        };
        Ok((v, attr.id.clone(), object, self.expr(&inner, body)?))
    }

    /// The one list of the object whose elements are of the class a
    /// singular names (`every state …`: the list of State, step 29e).
    fn list_of<'m>(&self, scope: &Scope<'m>, var: &Name) -> Result<&'m Attribute, Error> {
        let class: String = var
            .words
            .iter()
            .map(|w| {
                let mut c = w.chars();
                c.next()
                    .map(|f| f.to_ascii_uppercase().to_string() + c.as_str())
                    .unwrap_or_default()
            })
            .collect();
        let mut found = Vec::new();
        let mut cur = scope.class;
        while let Some(i) = cur {
            let c = &scope.model.classes[i];
            found.extend(c.attrs.iter().filter(|a| {
                a.multiplicity.upper != Some(1)
                    && matches!(&a.r#type, TypeRef::ClassTypeRef { target } if *target == class)
            }));
            cur = c
                .superclass
                .as_ref()
                .and_then(|s| self.classes.get(s).copied());
        }
        let singular = var.words.join(" ");
        match found.as_slice() {
            [one] => Ok(one),
            [] => Err(Error::at(
                var.pos,
                format!(
                    "no list here has elements of the class {class}: write \"for each {singular} of the LIST, …\""
                ),
            )),
            many => Err(Error::at(
                var.pos,
                format!(
                    "several lists have elements of the class {class} ({}): write \"for each {singular} of the LIST, …\"",
                    many.iter()
                        .map(|a| format!("the {}", words(&a.name)))
                        .collect::<Vec<_>>()
                        .join(", ")
                ),
            )),
        }
    }

    /// `no two states such that … have the same name`: the elements are
    /// named after their class (`the state`, and `the other state` for the
    /// second one), the keys compared with `is equal to` (31a).
    fn distinct(
        &self,
        scope: &Scope<'_>,
        list: &Name,
        filter: Option<&syntax::Expr>,
        keys: &[Vec<Name>],
    ) -> Result<Expr, Error> {
        let attr = self.list_attr(scope, list)?;
        let TypeRef::ClassTypeRef { target } = &attr.r#type else {
            return Err(Error::at(
                list.pos,
                format!(
                    "\"no two {} have the same …\" compares objects, but the {} are values: write \"for each …\" instead",
                    list.words.join(" "),
                    list.words.join(" ")
                ),
            ));
        };
        let mut element = Vec::new();
        for ch in target.chars() {
            if ch.is_ascii_uppercase() || element.is_empty() {
                element.push(String::new());
            }
            element.last_mut().unwrap().push(ch.to_ascii_lowercase());
        }
        let var = Name {
            words: element.clone(),
            pos: list.pos,
        };
        let other_words: Vec<String> = std::iter::once("other".to_string())
            .chain(element)
            .collect();
        let v = self.name(&var)?;
        let o = camel(&other_words);
        for n in [&v, &o] {
            if scope.params.iter().any(|p| p.name == *n)
                || self.find_attr(scope.model, scope.class, n).is_some()
            {
                return Err(Error::at(
                    list.pos,
                    format!(
                        "\"{n}\" already names an attribute or parameter here, so the elements of the {} cannot be named",
                        list.words.join(" ")
                    ),
                ));
            }
        }
        let param = |name: &str| Parameter {
            name: name.to_string(),
            r#type: crate::expr::read_type(attr),
            range: attr.range.clone(),
            length: attr.length,
            capacity: None,
        };
        let mut params = scope.params.to_vec();
        params.push(param(&v));
        params.push(param(&o));
        let inner = Scope {
            model: scope.model,
            class: scope.class,
            params: &params,
            post: scope.post,
            bound: Some(var.clone()),
        };
        let filter = match filter {
            Some(f) => self.expr(&inner, f)?,
            None => Expr::BoolLit { value: true },
        };
        let mut same: Option<Expr> = None;
        for path in keys {
            let (last, outer) = path.split_last().expect("a key has a name");
            let mut e = syntax::Expr::Its(last.clone());
            for n in outer.iter().rev() {
                e = syntax::Expr::Member(n.clone(), Box::new(e));
            }
            let mine = self.expr(&inner, &e)?;
            let theirs = crate::expr::rename_param(&mine, &v, &o);
            let eq = Expr::Binary {
                op: BinaryOp::Eq,
                lhs: Box::new(mine),
                rhs: Box::new(theirs),
            };
            same = Some(match same {
                None => eq,
                Some(s) => Expr::Binary {
                    op: BinaryOp::And,
                    lhs: Box::new(s),
                    rhs: Box::new(eq),
                },
            });
        }
        Ok(Expr::Distinct {
            var: v,
            other: o,
            list: attr.id.clone(),
            filter: Box::new(filter),
            same: Box::new(same.expect("at least one key")),
        })
    }

    fn quantified(
        &self,
        scope: &Scope<'_>,
        var: &Name,
        list: &Name,
        body: &syntax::Expr,
    ) -> Result<(String, String, Expr), Error> {
        let attr = if list.words.is_empty() {
            self.list_of(scope, var)?
        } else {
            self.list_attr(scope, list)?
        };
        let v = self.name(var)?;
        if scope.params.iter().any(|p| p.name == v)
            || self.find_attr(scope.model, scope.class, &v).is_some()
        {
            return Err(Error::at(
                var.pos,
                format!(
                    "\"{}\" already names an attribute or parameter: give the element another name",
                    var.words.join(" ")
                ),
            ));
        }
        let mut params = scope.params.to_vec();
        params.push(Parameter {
            name: v.clone(),
            r#type: crate::expr::read_type(attr),
            range: attr.range.clone(),
            length: attr.length,
            capacity: None,
        });
        let inner = Scope {
            model: scope.model,
            class: scope.class,
            params: &params,
            post: scope.post,
            bound: Some(var.clone()),
        };
        Ok((v, attr.id.clone(), self.expr(&inner, body)?))
    }

    fn expr(&self, scope: &Scope<'_>, e: &syntax::Expr) -> Result<Expr, Error> {
        use syntax::Expr as S;
        Ok(match e {
            S::Number(n, pos) => number(n, false, *pos)?,
            S::Negative(inner) => match inner.as_ref() {
                S::Number(n, pos) => number(n, true, *pos)?,
                other => Expr::Unary {
                    op: UnaryOp::Neg,
                    operand: Box::new(self.expr(scope, other)?),
                },
            },
            S::Text(s) => Expr::StringLit { value: s.clone() },
            S::Bool(b) => Expr::BoolLit { value: *b },
            S::Upper(id) => self.enum_literal(id)?,
            S::The(name) => {
                let n = self.name(name)?;
                if scope.params.iter().any(|p| p.name == n) {
                    Expr::ParamRef { name: n }
                } else if let Some(attr) = self.find_attr(scope.model, scope.class, &n) {
                    Expr::AttrRef {
                        attr: attr.id.clone(),
                    }
                } else if let Some(d) = self.find_derived(scope.model, scope.class, &n) {
                    Expr::DerivedRef {
                        derived: d.id.clone(),
                    }
                } else if let Some(c) = scope.class {
                    return Err(self.missing_attr(
                        scope.model,
                        scope.class,
                        &n,
                        Error::at(
                            name.pos,
                            format!(
                                "{} has no attribute \"{}\"{}",
                                scope.model.classes[c].name,
                                name.words.join(" "),
                                if scope.params.is_empty() {
                                    ""
                                } else {
                                    " and the event has no such parameter"
                                }
                            ),
                        )
                        .about(
                            name.words.join(" "),
                            self.attr_names(scope.model, scope.class, false)
                                .into_iter()
                                .chain(scope.params.iter().map(|p| words(&p.name))),
                        ),
                    ));
                } else {
                    return Err(Error::at(
                        name.pos,
                        format!(
                            "the operation has no parameter \"{}\": its body sees only its parameters",
                            name.words.join(" ")
                        ),
                    )
                    .about(
                        name.words.join(" "),
                        scope.params.iter().map(|p| words(&p.name)),
                    ));
                }
            }
            S::Before(name) => {
                let n = self.name(name)?;
                if !scope.post {
                    return Err(Error::at(
                        name.pos,
                        format!(
                            "\"the {} before the event\" is read only after \"afterwards\": elsewhere every value is the one before the event",
                            name.words.join(" ")
                        ),
                    ));
                }
                match self.find_attr(scope.model, scope.class, &n) {
                    Some(attr) if attr.multiplicity.upper == Some(1) => Expr::Before {
                        attr: attr.id.clone(),
                    },
                    Some(_) => {
                        return Err(Error::at(
                            name.pos,
                            format!(
                                "\"{}\" is a list: only single attributes are read before the event",
                                name.words.join(" ")
                            ),
                        ));
                    }
                    None => {
                        return Err(Error::at(
                            name.pos,
                            format!(
                                "no attribute \"{}\" to read before the event",
                                name.words.join(" ")
                            ),
                        )
                        .about(
                            name.words.join(" "),
                            self.attr_names(scope.model, scope.class, false),
                        ));
                    }
                }
            }
            S::Not(inner) => Expr::Unary {
                op: UnaryOp::Not,
                operand: Box::new(self.expr(scope, inner)?),
            },
            S::Count(list) => Expr::Count {
                list: self.list_attr(scope, list)?.id.clone(),
            },
            S::Sum(list) => Expr::Sum {
                list: self.list_attr(scope, list)?.id.clone(),
            },
            S::Member(name, object) => {
                let n = self.name(name)?;
                let object = self.expr(scope, object)?;
                let target = self.object_class(scope, name, &object)?;
                let class = self.classes.get(&target).copied();
                let Some(attr) = self.find_attr(scope.model, class, &n) else {
                    return Err(Error::at(
                        name.pos,
                        format!("{} has no attribute \"{}\"", target, name.words.join(" ")),
                    )
                    .about(
                        name.words.join(" "),
                        self.attr_names(scope.model, class, false),
                    ));
                };
                if attr.multiplicity.upper != Some(1) {
                    return Err(Error::at(
                        name.pos,
                        format!(
                            "the {} of {} is a list: lists of another object are not read yet (only its single values)",
                            name.words.join(" "),
                            target
                        ),
                    ));
                }
                Expr::Member {
                    object: Box::new(object),
                    attr: attr.id.clone(),
                }
            }
            S::Extreme(largest, list) => {
                let attr = self.list_attr(scope, list)?;
                let integer = matches!(
                    attr.r#type,
                    crate::ir::TypeRef::PrimTypeRef {
                        prim: crate::ir::PrimType::Int
                    }
                );
                let (Some(r), true) = (&attr.range, integer) else {
                    return Err(Error::at(
                        list.pos,
                        format!(
                            "the {} of a list needs integers with a range (\"list of at most 8 integer from 0 to 100\"): an empty list then has the lowest value of the range as its largest, the highest as its smallest",
                            if *largest { "largest" } else { "smallest" }
                        ),
                    ));
                };
                Expr::Extreme {
                    list: attr.id.clone(),
                    extremum: if *largest {
                        crate::ir::Extremum::Largest
                    } else {
                        crate::ir::Extremum::Smallest
                    },
                    empty: if *largest { r.min } else { r.max },
                }
            }
            S::Length(text) => {
                let inner = self.expr(scope, text)?;
                // `the length of the road`: an object's attribute `length`
                // when the object has one; otherwise the number of
                // characters of a text (what the printer writes back).
                let class = match &inner {
                    Expr::ParamRef { name } => scope
                        .params
                        .iter()
                        .find(|p| p.name == *name)
                        .map(|p| p.r#type.clone()),
                    other => crate::expr::type_of(scope.model, other),
                };
                let has_length = match &class {
                    Some(TypeRef::ClassTypeRef { target }) => self
                        .find_attr(scope.model, self.classes.get(target).copied(), "length")
                        .is_some(),
                    _ => false,
                };
                if has_length {
                    let name = Name {
                        words: vec!["length".to_string()],
                        pos: syntax_pos(text),
                    };
                    self.expr(scope, &S::Member(name, text.clone()))?
                } else {
                    Expr::Length {
                        text: Box::new(inner),
                    }
                }
            }
            S::Reachable(v, origin, edges, source, target) => {
                let (value, origin) = self.both(self.expr(scope, v), self.expr(scope, origin))?;
                let list = self.list_attr(scope, edges)?;
                let element = match (&list.kind, &list.r#type) {
                    (crate::ir::AttrKind::Value, crate::ir::TypeRef::ClassTypeRef { target }) => {
                        target.clone()
                    }
                    _ => {
                        return Err(Error::at(
                            edges.pos,
                            format!(
                                "the {} are not objects: reachability goes through a list of objects, each from one of its attributes to another",
                                edges.words.join(" ")
                            ),
                        ));
                    }
                };
                let class = self.classes.get(&element).copied();
                let end = |n: &Name| -> Result<&Attribute, Error> {
                    let w = self.name(n)?;
                    self.find_attr(scope.model, class, &w)
                        .filter(|a| a.multiplicity.upper == Some(1))
                        .ok_or_else(|| {
                            Error::at(
                                n.pos,
                                format!(
                                    "{element} has no single attribute \"{}\"",
                                    n.words.join(" ")
                                ),
                            )
                            .about(
                                n.words.join(" "),
                                self.attr_names(scope.model, class, false),
                            )
                        })
                };
                let (s, t) = (end(source)?, end(target)?);
                if crate::expr::read_type(s) != crate::expr::read_type(t) {
                    return Err(Error::at(
                        target.pos,
                        format!(
                            "the {} and the {} of {element} have different types: an edge goes from a value to a value of the same type",
                            source.words.join(" "),
                            target.words.join(" ")
                        ),
                    ));
                }
                Expr::Reachable {
                    value: Box::new(value),
                    origin: Box::new(origin),
                    edges: list.id.clone(),
                    source: s.id.clone(),
                    target: t.id.clone(),
                }
            }
            S::TextTest(text, shape) => Expr::TextTest {
                text: Box::new(self.expr(scope, text)?),
                shape: shape.clone(),
            },
            S::Presence(v, present) => {
                let value = self.expr(scope, v)?;
                let optional = match &value {
                    Expr::AttrRef { attr } | Expr::Member { attr, .. } => scope
                        .model
                        .classes
                        .iter()
                        .flat_map(|c| &c.attrs)
                        .find(|a| &a.id == attr)
                        .is_some_and(|a| {
                            a.multiplicity.lower == 0 && a.multiplicity.upper == Some(1)
                        }),
                    _ => false,
                };
                if !optional {
                    return Err(Error::at(
                        syntax_pos(v),
                        format!(
                            "only an optional value can be {}: declare it \"optional\", or remove the condition",
                            if *present { "present" } else { "absent" }
                        ),
                    ));
                }
                Expr::Presence {
                    value: Box::new(value),
                    present: *present,
                }
            }
            S::Contains(text, part) => {
                let (text, part) = self.both(self.expr(scope, text), self.expr(scope, part))?;
                Expr::Contains {
                    text: Box::new(text),
                    part: Box::new(part),
                }
            }
            S::ElementsOf(all, var, list, object, body) => {
                let (var, list, object, body) =
                    self.quantified_of(scope, var, list, object, body)?;
                Expr::ElementsOf {
                    all: *all,
                    var,
                    object: Box::new(object),
                    list,
                    body: Box::new(body),
                }
            }
            S::Distinct(list, filter, keys) => {
                self.distinct(scope, list, filter.as_deref(), keys)?
            }
            S::Empty(value, empty) => {
                // A list attribute: its number of elements; otherwise a text:
                // its length.
                let list = match value.as_ref() {
                    S::The(name) => {
                        let n = self.name(name)?;
                        self.find_attr(scope.model, scope.class, &n)
                            .filter(|a| a.multiplicity.upper != Some(1))
                            .filter(|_| !scope.params.iter().any(|p| p.name == n))
                            .map(|a| a.id.clone())
                    }
                    _ => None,
                };
                let measure = match list {
                    Some(list) => Expr::Count { list },
                    None => Expr::Length {
                        text: Box::new(self.expr(scope, value)?),
                    },
                };
                Expr::Binary {
                    op: if *empty { BinaryOp::Eq } else { BinaryOp::Gt },
                    lhs: Box::new(measure),
                    rhs: Box::new(Expr::IntLit { value: 0 }),
                }
            }
            S::Its(name) => match &scope.bound {
                Some(v) => {
                    self.expr(scope, &S::Member(name.clone(), Box::new(S::The(v.clone()))))?
                }
                None => self.expr(scope, &S::The(name.clone()))?,
            },
            S::Exists(var, list, body) => {
                let (var, list, body) = self.quantified(scope, var, list, body)?;
                Expr::Exists {
                    var,
                    list,
                    body: Box::new(body),
                }
            }
            S::ForAll(var, list, body) => {
                let (var, list, body) = self.quantified(scope, var, list, body)?;
                Expr::ForAll {
                    var,
                    list,
                    body: Box::new(body),
                }
            }
            S::Choice(c, a, b) => {
                // In the order they are written: the chosen value, its
                // condition, the other value.
                let (chosen, condition) = match self.both(self.expr(scope, a), self.expr(scope, c))
                {
                    Ok(p) => (Ok(p.0), p.1),
                    Err(e) => (Err(e), Expr::BoolLit { value: true }),
                };
                let (chosen, other) = self.both(chosen, self.expr(scope, b))?;
                Expr::Choice {
                    condition: Box::new(condition),
                    chosen: Box::new(chosen),
                    other: Box::new(other),
                }
            }
            S::Binary(op, l, r) => {
                let (lhs, rhs) = self.both(self.expr(scope, l), self.expr(scope, r))?;
                Expr::Binary {
                    op: match op {
                        BinOp::Plus => BinaryOp::Add,
                        BinOp::Minus => BinaryOp::Sub,
                        BinOp::Times => BinaryOp::Mul,
                        BinOp::Eq => BinaryOp::Eq,
                        BinOp::Ne => BinaryOp::Ne,
                        BinOp::Gt => BinaryOp::Gt,
                        BinOp::Lt => BinaryOp::Lt,
                        BinOp::Ge => BinaryOp::Ge,
                        BinOp::Le => BinaryOp::Le,
                        BinOp::And => BinaryOp::And,
                        BinOp::Or => BinaryOp::Or,
                    },
                    lhs: Box::new(lhs),
                    rhs: Box::new(rhs),
                }
            }
        })
    }

    /// Both operands, or a problem; when both have one, the first is noted
    /// and the second returned, so neither is lost.
    fn both(&self, a: Result<Expr, Error>, b: Result<Expr, Error>) -> Result<(Expr, Expr), Error> {
        match (a, b) {
            (Ok(a), Ok(b)) => Ok((a, b)),
            (Err(a), Err(b)) => {
                self.note(a);
                Err(b)
            }
            (Err(e), _) | (_, Err(e)) => Err(e),
        }
    }
}

fn number(text: &str, negative: bool, pos: Pos) -> Result<Expr, Error> {
    if text.contains('.') {
        Ok(Expr::DecimalLit {
            value: if negative {
                format!("-{text}")
            } else {
                text.to_string()
            },
        })
    } else {
        let v: i64 = text
            .parse()
            .map_err(|_| Error::at(pos, "number too large"))?;
        Ok(Expr::IntLit {
            value: if negative { -v } else { v },
        })
    }
}

/// The reference an object expression reads, if it is one: an attribute
/// declared `reference to`, or an element of a list of references.
fn references(object: &Expr, scope: &Scope<'_>) -> Option<String> {
    let attr = |id: &str| {
        scope
            .model
            .classes
            .iter()
            .flat_map(|c| &c.attrs)
            .find(|a| a.id == id)
    };
    match object {
        Expr::AttrRef { attr: a } | Expr::Member { attr: a, .. } => attr(a)
            .filter(|a| a.kind == crate::ir::AttrKind::Ref)
            .map(|a| format!("the {}", words(&a.name))),
        _ => None,
    }
}

/// The position of a value that starts with a name (`the upper of …`).
fn syntax_pos(e: &syntax::Expr) -> Pos {
    match e {
        syntax::Expr::The(n) | syntax::Expr::Member(n, _) | syntax::Expr::Its(n) => n.pos,
        _ => Pos::default(),
    }
}
