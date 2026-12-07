//! Name resolution: syntax tree -> IR. Assigns qualified-name ids, resolves
//! types, attribute and parameter references, and enumeration values.
//! Deterministic: declaration order is preserved; lookups use ordered maps.
//!
//! Only what is needed to build a well-typed IR value is checked here; model
//! well-formedness (reachability, typing of rules, …) is the Lean gate's job.

use std::collections::{BTreeMap, BTreeSet};

use super::Error;
use super::lexer::Pos;
use super::names::{camel, is_valid_word};
use super::syntax::{
    self, AttrDecl, BinOp, Decl, Document, Ident, LiteralDecl, Mult, Name, ParamDecl, TypeSpec,
};
use crate::IR_VERSION;
use crate::ir::{
    Assignment, Association, AssociationEnd, AttrKind, Attribute, BinaryOp, Call, Case, Class,
    Enum, EnumLiteral, Event, Expr, Invariant, ListOp, ListUpdate, Model, Multiplicity, Operation,
    Parameter, PrimType, Range, State, StateMachine, Transition, TypeRef, UnaryOp,
};

pub fn resolve(doc: &Document) -> Result<Model, Error> {
    let mut r = Resolver::default();
    r.declare_types(doc)?;
    let mut model = Model {
        ir_version: IR_VERSION,
        name: doc.name.text.clone(),
        version: doc.version,
        description: doc.description.clone(),
        enums: Vec::new(),
        classes: Vec::new(),
        associations: Vec::new(),
        operations: Vec::new(),
    };
    // Enumerations and classes first, so rules and state machines can refer to them.
    for decl in &doc.decls {
        match decl {
            Decl::Enum {
                name,
                literals,
                description,
            } => {
                let mut e = r.enumeration(name, literals)?;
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
                let mut c = r.class(name, *is_abstract, superclass.as_ref(), attrs)?;
                c.description = description.clone();
                model.classes.push(c);
            }
            _ => {}
        }
    }
    r.check_inheritance(&model)?;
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
            let id = r.name(name)?;
            if model.operations.iter().any(|o| o.id == id) {
                return Err(Error::at(
                    name.pos,
                    format!("operation \"{}\" is already declared", name.words.join(" ")),
                ));
            }
            let mut ps: Vec<Parameter> = Vec::new();
            for p in params {
                let q = r.param(p)?;
                if ps.iter().any(|o| o.name == q.name) {
                    return Err(Error::at(p.name.pos, "parameter declared twice"));
                }
                ps.push(q);
            }
            // A body sees the operation's parameters only.
            let scope = Scope {
                model: &model,
                class: None,
                params: &ps,
            };
            let mut body = Vec::new();
            for c in cases {
                body.push(Case {
                    condition: c
                        .condition
                        .as_ref()
                        .map(|g| r.expr(&scope, g))
                        .transpose()?,
                    result: c.result.as_ref().map(|v| r.expr(&scope, v)).transpose()?,
                });
            }
            model.operations.push(Operation {
                id: id.clone(),
                name: id,
                params: ps,
                result: r.param(result)?,
                refuses: *refuses,
                description: description.clone(),
                cases: body,
            });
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
                let idx = r.class_index(context)?;
                let words: Vec<String> = name.split(' ').map(str::to_string).collect();
                let rule_name = camel(&words);
                let id = format!("{}.{}", context.text, rule_name);
                if model.classes[idx].invariants.iter().any(|i| i.id == id) {
                    return Err(Error::at(
                        *name_pos,
                        format!("rule \"{name}\" is already declared for {}", context.text),
                    ));
                }
                let scope = Scope {
                    model: &model,
                    class: Some(idx),
                    params: &[],
                };
                let expr = r.expr(&scope, condition)?;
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
                let idx = r.class_index(context)?;
                if model.classes[idx].statemachine.is_some() {
                    return Err(Error::at(
                        name.pos,
                        format!("{} already has a state machine", context.text),
                    ));
                }
                let mut sm = r.statemachine(&model, idx, name, states, transitions)?;
                sm.description = description.clone();
                model.classes[idx].statemachine = Some(sm);
            }
            Decl::Association {
                name,
                ends,
                description,
            } => {
                r.declare_unique(&name.text, name.pos)?;
                let mut out = Vec::new();
                let mut seen = BTreeSet::new();
                for end in ends {
                    let end_name = r.name(&end.name)?;
                    if !seen.insert(end_name.clone()) {
                        return Err(Error::at(end.name.pos, "association end declared twice"));
                    }
                    let participant = r
                        .classes
                        .get(&end.participant.text)
                        .map(|_| end.participant.text.clone());
                    let Some(participant) = participant else {
                        return Err(Error::at(
                            end.participant.pos,
                            format!("unknown class {}", end.participant.text),
                        ));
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
            Decl::Enum { .. } | Decl::Class { .. } | Decl::Operation { .. } => {}
        }
    }
    Ok(model)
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
}

struct Scope<'m> {
    model: &'m Model,
    /// None: the body of an operation, which sees only its parameters.
    class: Option<usize>,
    params: &'m [Parameter],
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
    fn declare_unique(&mut self, name: &str, pos: Pos) -> Result<(), Error> {
        if self.names.insert(name.to_string()) {
            Ok(())
        } else {
            Err(Error::at(pos, format!("{name} is already declared")))
        }
    }

    fn declare_types(&mut self, doc: &Document) -> Result<(), Error> {
        let mut class_count = 0;
        for decl in &doc.decls {
            match decl {
                Decl::Enum { name, literals, .. } => {
                    self.declare_unique(&name.text, name.pos)?;
                    self.enums.insert(
                        name.text.clone(),
                        literals.iter().map(|l| l.name.text.clone()).collect(),
                    );
                }
                Decl::Class {
                    name, superclass, ..
                } => {
                    self.declare_unique(&name.text, name.pos)?;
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
        Ok(())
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

    fn class_index(&self, id: &Ident) -> Result<usize, Error> {
        self.classes
            .get(&id.text)
            .copied()
            .ok_or_else(|| Error::at(id.pos, format!("unknown class {}", id.text)))
    }

    fn enumeration(&self, name: &Ident, literals: &[LiteralDecl]) -> Result<Enum, Error> {
        let mut seen = BTreeSet::new();
        let mut out = Vec::new();
        for LiteralDecl {
            name: l,
            description,
        } in literals
        {
            if !seen.insert(&l.text) {
                return Err(Error::at(l.pos, format!("{} is listed twice", l.text)));
            }
            out.push(EnumLiteral {
                id: format!("{}.{}", name.text, l.text),
                name: l.text.clone(),
                description: description.clone(),
            });
        }
        Ok(Enum {
            id: name.text.clone(),
            name: name.text.clone(),
            literals: out,
            description: None,
        })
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
            Err(Error::at(ty.pos, format!("unknown type {}", ty.text)))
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
    ) -> Result<Class, Error> {
        if let Some(s) = superclass
            && !self.classes.contains_key(&s.text)
        {
            return Err(Error::at(s.pos, format!("unknown class {}", s.text)));
        }
        let mut out: Vec<Attribute> = Vec::new();
        for a in attrs {
            let attr = self.attribute(&name.text, a)?;
            if out.iter().any(|b| b.name == attr.name) {
                return Err(Error::at(a.name.pos, "attribute declared twice"));
            }
            out.push(attr);
        }
        Ok(Class {
            id: name.text.clone(),
            name: name.text.clone(),
            r#abstract: is_abstract,
            superclass: superclass.map(|s| s.text.clone()),
            attrs: out,
            invariants: Vec::new(),
            statemachine: None,
            description: None,
        })
    }

    fn check_inheritance(&self, model: &Model) -> Result<(), Error> {
        for class in &model.classes {
            let mut seen = BTreeSet::from([class.name.clone()]);
            let mut cur = class.superclass.clone();
            while let Some(s) = cur {
                if !seen.insert(s.clone()) {
                    return Err(Error::at(
                        Pos::default(),
                        format!("{} inherits from itself", class.name),
                    ));
                }
                cur = self.supers.get(&s).cloned().flatten();
            }
        }
        Ok(())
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

    fn statemachine(
        &self,
        model: &Model,
        class: usize,
        name: &Ident,
        states: &[syntax::StateDecl],
        transitions: &[syntax::TransitionDecl],
    ) -> Result<StateMachine, Error> {
        let class_name = &model.classes[class].name;
        let sm_id = format!("{class_name}.{}", name.text);
        let mut out_states = Vec::new();
        let mut initial = None;
        for s in states {
            if out_states.iter().any(|o: &State| o.name == s.name.text) {
                return Err(Error::at(
                    s.name.pos,
                    format!("state {} is listed twice", s.name.text),
                ));
            }
            let id = format!("{sm_id}.{}", s.name.text);
            if s.initial {
                if initial.is_some() {
                    return Err(Error::at(s.name.pos, "only one state can be initial"));
                }
                initial = Some(id.clone());
            }
            out_states.push(State {
                id,
                name: s.name.text.clone(),
                r#final: s.is_final,
                description: s.description.clone(),
            });
        }
        let Some(initial) = initial else {
            return Err(Error::at(name.pos, "mark one state as (initial)"));
        };
        let state_id = |s: &Ident| -> Result<String, Error> {
            if out_states.iter().any(|o| o.name == s.text) {
                Ok(format!("{sm_id}.{}", s.text))
            } else {
                Err(Error::at(s.pos, format!("unknown state {}", s.text)))
            }
        };
        let mut out_transitions: Vec<Transition> = Vec::new();
        for t in transitions {
            let event = self.name(&t.event)?;
            let mut params = Vec::new();
            for decl in &t.params {
                let p = &decl.name;
                let pname = self.name(p)?;
                if params.iter().any(|q: &Parameter| q.name == pname) {
                    return Err(Error::at(p.pos, "parameter declared twice"));
                }
                if self.find_attr(model, Some(class), &pname).is_some() {
                    return Err(Error::at(
                        p.pos,
                        format!(
                            "parameter \"{}\" has the same name as an attribute",
                            p.words.join(" ")
                        ),
                    ));
                }
                params.push(self.param(decl)?);
            }
            let id = format!("{sm_id}[{}->{} on {event}]", t.source.text, t.target.text);
            if out_transitions.iter().any(|o| o.id == id) {
                return Err(Error::at(t.pos, "this transition is declared twice"));
            }
            let scope = Scope {
                model,
                class: Some(class),
                params: &params,
            };
            let guard = t.guard.as_ref().map(|g| self.expr(&scope, g)).transpose()?;
            let mut effect = Vec::new();
            for (target, value) in &t.effects {
                let tname = self.name(target)?;
                let Some(attr) = self.find_attr(model, Some(class), &tname) else {
                    return Err(Error::at(
                        target.pos,
                        format!(
                            "{class_name} has no attribute \"{}\"",
                            target.words.join(" ")
                        ),
                    ));
                };
                effect.push(Assignment {
                    target: attr.id.clone(),
                    value: self.expr(&scope, value)?,
                });
            }
            let mut updates = Vec::new();
            for (target, value) in &t.updates {
                let attr = self.list_attr(&scope, target)?;
                updates.push(ListUpdate {
                    target: attr.id.clone(),
                    op: if value.is_some() {
                        ListOp::Append
                    } else {
                        ListOp::Clear
                    },
                    value: value.as_ref().map(|v| self.expr(&scope, v)).transpose()?,
                });
            }
            let mut calls = Vec::new();
            for c in &t.calls {
                let tname = self.name(&c.target)?;
                let Some(attr) = self.find_attr(model, Some(class), &tname) else {
                    return Err(Error::at(
                        c.target.pos,
                        format!(
                            "{class_name} has no attribute \"{}\"",
                            c.target.words.join(" ")
                        ),
                    ));
                };
                let oname = self.name(&c.operation)?;
                let Some(op) = model.operations.iter().find(|o| o.id == oname) else {
                    return Err(Error::at(
                        c.operation.pos,
                        format!("there is no operation \"{}\"", c.operation.words.join(" ")),
                    ));
                };
                calls.push(Call {
                    target: attr.id.clone(),
                    operation: op.id.clone(),
                    args: c
                        .args
                        .iter()
                        .map(|a| self.expr(&scope, a))
                        .collect::<Result<_, _>>()?,
                    refuse: c.refuse,
                });
            }
            out_transitions.push(Transition {
                id,
                source: state_id(&t.source)?,
                target: state_id(&t.target)?,
                event: Event {
                    name: event,
                    params: params.clone(),
                },
                guard,
                effect,
                updates,
                calls,
                description: t.description.clone(),
            });
        }
        Ok(StateMachine {
            id: sm_id,
            name: name.text.clone(),
            initial,
            states: out_states,
            transitions: out_transitions,
            description: None,
        })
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
            )),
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
            return Err(Error::at(
                name.pos,
                format!("{owner} has no attribute \"{}\"", name.words.join(" ")),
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
    fn quantified(
        &self,
        scope: &Scope<'_>,
        var: &Name,
        list: &Name,
        body: &syntax::Expr,
    ) -> Result<(String, String, Expr), Error> {
        let attr = self.list_attr(scope, list)?;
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
            r#type: attr.r#type.clone(),
            range: attr.range.clone(),
            length: attr.length,
            capacity: None,
        });
        let inner = Scope {
            model: scope.model,
            class: scope.class,
            params: &params,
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
                } else if let Some(c) = scope.class {
                    return Err(Error::at(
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
                    ));
                } else {
                    return Err(Error::at(
                        name.pos,
                        format!(
                            "the operation has no parameter \"{}\": its body sees only its parameters",
                            name.words.join(" ")
                        ),
                    ));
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
            S::Length(text) => Expr::Length {
                text: Box::new(self.expr(scope, text)?),
            },
            S::Contains(text, part) => Expr::Contains {
                text: Box::new(self.expr(scope, text)?),
                part: Box::new(self.expr(scope, part)?),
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
            S::Binary(op, l, r) => Expr::Binary {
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
                lhs: Box::new(self.expr(scope, l)?),
                rhs: Box::new(self.expr(scope, r)?),
            },
        })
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
