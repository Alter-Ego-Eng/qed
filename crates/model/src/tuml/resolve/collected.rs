//! Lists collected through objects (step 28c): `the ids of the literals of
//! the enums followed by … are distinct`, and `V is one of the ids of the
//! classes of the source followed by …`.

use super::*;

impl Resolver {
    /// `VALUE are distinct` (step 28c): the value is parts joined by
    /// `followed by`, each a chain `the K of the L2 of the L1` read from the
    /// object: lists and single objects walked (collected and flattened, as
    /// OCL's `collect`), then the key read from each element reached, or a
    /// list of values as the last name. Every part has one type.
    pub(super) fn all_distinct(
        &self,
        scope: &Scope<'_>,
        value: &syntax::Expr,
    ) -> Result<Expr, Error> {
        use syntax::Expr as S;
        fn joined<'e>(e: &'e S, out: &mut Vec<&'e S>) {
            match e {
                S::Concat(a, b) => {
                    joined(a, out);
                    joined(b, out);
                }
                _ => out.push(e),
            }
        }
        let mut written = Vec::new();
        joined(value, &mut written);
        let mut parts = Vec::new();
        let mut ty: Option<crate::ir::TypeRef> = None;
        for w in written {
            let (part, t, pos) = self.collected(scope, w)?;
            match &ty {
                Some(first) if *first != t => {
                    return Err(Error::at(
                        pos,
                        "the parts of \"are distinct\" have one type: these values are not of the type of the first part",
                    ));
                }
                _ => ty = Some(t),
            }
            parts.push(part);
        }
        Ok(Expr::AllDistinct { parts })
    }

    /// One part of `are distinct`, with the type of its values.
    /// `VALUE is one of THE …` (step 28c): equal to that value when it is
    /// one; otherwise one of the values collected from an object, each part
    /// a chain `the K of the L of the O` ending at the same object `O`.
    pub(super) fn is_one_of(
        &self,
        scope: &Scope<'_>,
        lhs: &syntax::Expr,
        value: &syntax::Expr,
        negated: bool,
    ) -> Result<Expr, Error> {
        use syntax::Expr as S;
        let op = if negated {
            syntax::BinOp::Ne
        } else {
            syntax::BinOp::Eq
        };
        let mark = self.errors.borrow().len();
        let single = self.expr(
            scope,
            &S::Binary(op, Box::new(lhs.clone()), Box::new(value.clone())),
        );
        let Err(single) = single else {
            return single;
        };
        self.errors.borrow_mut().truncate(mark);
        match self.one_of_parts(scope, lhs, value) {
            Ok(e) if negated => Ok(Expr::Unary {
                op: crate::ir::UnaryOp::Not,
                operand: Box::new(e),
            }),
            Ok(e) => Ok(e),
            Err(parts) => {
                self.errors.borrow_mut().truncate(mark);
                // Lists joined by `followed by` are parts: their problem is
                // the one to report.
                Err(if matches!(value, S::Concat(..)) {
                    parts
                } else {
                    single
                })
            }
        }
    }

    fn one_of_parts(
        &self,
        scope: &Scope<'_>,
        lhs: &syntax::Expr,
        value: &syntax::Expr,
    ) -> Result<Expr, Error> {
        use syntax::Expr as S;
        /// The chain without its innermost name, and that name.
        fn split(e: &S) -> Option<(S, &Name)> {
            match e {
                S::Member(n, o) => match o.as_ref() {
                    S::The(inner) => Some((S::The(n.clone()), inner)),
                    _ => {
                        let (rest, inner) = split(o)?;
                        Some((S::Member(n.clone(), Box::new(rest)), inner))
                    }
                },
                _ => None,
            }
        }
        fn joined<'e>(e: &'e S, out: &mut Vec<&'e S>) {
            match e {
                S::Concat(a, b) => {
                    joined(a, out);
                    joined(b, out);
                }
                _ => out.push(e),
            }
        }
        let mut written = Vec::new();
        joined(value, &mut written);
        let mut object: Option<(Expr, usize)> = None;
        let mut parts = Vec::new();
        let mut ty: Option<crate::ir::TypeRef> = None;
        for w in written {
            let Some((chain, inner)) = split(w) else {
                return Err(Error::at(
                    Pos::default(),
                    "each part of \"is one of\" is a list read from an object: \"the ids of the classes of the source\"",
                ));
            };
            let o = self.expr(scope, &S::The(inner.clone()))?;
            let class = self.object_class(scope, inner, &o)?;
            let Some(&idx) = self.classes.get(&class) else {
                return Err(Error::at(
                    inner.pos,
                    format!(
                        "{class} is not a class of this model: its attributes are not read here"
                    ),
                ));
            };
            match &object {
                Some((first, _)) if *first != o => {
                    return Err(Error::at(
                        inner.pos,
                        "the parts of \"is one of\" are read from one object",
                    ));
                }
                Some(_) => {}
                None => object = Some((o, idx)),
            }
            let from = Scope {
                model: scope.model,
                class: Some(idx),
                params: scope.params,
                post: scope.post,
                bound: scope.bound.clone(),
            };
            let (part, t, pos) = self.collected(&from, &chain)?;
            match &ty {
                Some(first) if *first != t => {
                    return Err(Error::at(
                        pos,
                        "the parts of \"is one of\" have one type: these values are not of the type of the first part",
                    ));
                }
                _ => ty = Some(t),
            }
            parts.push(part);
        }
        let Some((object, _)) = object else {
            return Err(Error::at(Pos::default(), "\"is one of\" names the values"));
        };
        let value = self.expr(scope, lhs)?;
        // Texts and identifiers compare: every target stores an identifier
        // as a text.
        let texty = |t: &crate::ir::TypeRef| {
            matches!(
                t,
                crate::ir::TypeRef::PrimTypeRef {
                    prim: crate::ir::PrimType::String | crate::ir::PrimType::Id
                }
            )
        };
        if let Some(t) = &ty
            && crate::expr::type_of(scope.model, &value)
                .is_some_and(|v| v != *t && !(texty(&v) && texty(t)))
        {
            return Err(Error::at(
                Pos::default(),
                "the value is not of the type of the values it is one of",
            ));
        }
        Ok(Expr::OneOf {
            value: Box::new(value),
            object: Box::new(object),
            parts,
        })
    }

    fn collected(
        &self,
        scope: &Scope<'_>,
        e: &syntax::Expr,
    ) -> Result<(crate::ir::Collected, crate::ir::TypeRef, Pos), Error> {
        use syntax::Expr as S;
        let shape = "each part of \"are distinct\" is a list read from the object: \"the ids of the literals of the enums\", \"the reserved\"";
        let mut names = Vec::new();
        let mut cur = e;
        loop {
            match cur {
                S::Member(n, o) => {
                    names.push(n);
                    cur = o;
                }
                S::The(n) => {
                    names.push(n);
                    break;
                }
                _ => return Err(Error::at(Pos::default(), shape)),
            }
        }
        names.reverse();
        let pos = names[0].pos;
        let mut class = scope.class;
        let mut path = Vec::new();
        let mut key = None;
        let mut walked = false;
        let mut ty = None;
        for (i, name) in names.iter().enumerate() {
            let last = i + 1 == names.len();
            let n = self.name(name)?;
            // The key is written in the plural: `the ids of …`.
            let attr = self.find_attr(scope.model, class, &n).or_else(|| {
                let c = class?;
                (last && i > 0)
                    .then(|| {
                        scope.model.classes[c].attrs.iter().find(|a| {
                            let w = words(&a.name);
                            let (head, tail) = match w.rsplit_once(' ') {
                                Some((h, t)) => (format!("{h} "), t.to_string()),
                                None => (String::new(), w.clone()),
                            };
                            format!("{head}{}", crate::naming::plural(&tail))
                                == name.words.join(" ")
                        })
                    })
                    .flatten()
            });
            let Some(attr) = attr else {
                let owner = class.map_or("the object".to_string(), |c| {
                    scope.model.classes[c].name.clone()
                });
                return Err(self.missing_attr(
                    scope.model,
                    class,
                    &n,
                    Error::at(
                        name.pos,
                        format!("{owner} has no attribute \"{}\"", name.words.join(" ")),
                    )
                    .about(
                        name.words.join(" "),
                        self.attr_names(scope.model, class, false),
                    ),
                ));
            };
            let many = attr.multiplicity.upper != Some(1);
            let object = match &attr.r#type {
                crate::ir::TypeRef::ClassTypeRef { target }
                    if attr.kind != crate::ir::AttrKind::Ref =>
                {
                    Some(target.clone())
                }
                _ => None,
            };
            match object {
                Some(target) => {
                    if last {
                        return Err(Error::at(
                            name.pos,
                            format!(
                                "\"are distinct\" compares values: name the attribute read from each {} (\"the ids of the {}\")",
                                target,
                                name.words.join(" ")
                            ),
                        ));
                    }
                    path.push(attr.id.clone());
                    walked |= many;
                    class = self.classes.get(&target).copied();
                    if class.is_none() {
                        return Err(Error::at(
                            name.pos,
                            format!(
                                "{target} is not a class of this model: its attributes are not read here"
                            ),
                        ));
                    }
                }
                None => {
                    if !last {
                        return Err(Error::at(
                            name.pos,
                            format!(
                                "the {} is a value: it has no attributes",
                                name.words.join(" ")
                            ),
                        ));
                    }
                    if many {
                        path.push(attr.id.clone());
                        walked = true;
                    } else if i == 0 {
                        return Err(Error::at(name.pos, shape));
                    } else {
                        key = Some(attr.id.clone());
                    }
                    ty = Some(crate::expr::read_type(attr));
                }
            }
        }
        if !walked {
            return Err(Error::at(pos, shape));
        }
        let ty = ty.expect("the last name is a value");
        Ok((crate::ir::Collected { path, key }, ty, pos))
    }
}
