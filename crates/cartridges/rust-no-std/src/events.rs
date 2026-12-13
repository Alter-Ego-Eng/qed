//! Rules, bindings and events of each class.

use super::*;

impl<'a> Core<'a> {
    pub(super) fn rules_hold(&self, c: &BoundedClass<'_>) -> Result<String, CartridgeError> {
        let mut s = String::from(
            "\n    /// Whether the ranges and rules of the model hold.\n    #[must_use]\n    pub fn rules_hold(&self) -> bool {\n",
        );
        let mut checks: Vec<(String, String)> = Vec::new();
        for v in &c.values {
            let Kind::IntKind { range: r } = &v.kind else {
                continue;
            };
            let (lo, hi) = (storage(r).min, storage(r).max);
            let x = if v.capacity.is_some() {
                "x".to_string()
            } else {
                local(&v.attr.name)
            };
            let check = match (r.min > lo, r.max < hi) {
                (true, true) => format!("({}..={}).contains(&{x})", int(r.min), int(r.max)),
                (true, false) => format!("{x} >= {}", int(r.min)),
                (false, true) => format!("{x} <= {}", int(r.max)),
                (false, false) => continue,
            };
            let check = if v.capacity.is_some() {
                format!("self.{}.all_int(|x| {check})", ident(&snake(&v.attr.name)))
            } else {
                check
            };
            checks.push((
                check,
                format!(
                    "{}: from {} to {}",
                    v.attr.id,
                    words_num(r.min),
                    words_num(r.max)
                ),
            ));
        }
        for inv in &c.class.invariants {
            let (text, t, _) = self.expr(c, None, &inv.id, &lower(&inv.expr), "self")?;
            if t != Ty::Bool {
                return Err(unsupported(&inv.id, "a rule is a true/false condition"));
            }
            checks.push((text, format!("{}: rule \"{}\"", inv.id, words(&inv.name))));
        }
        if checks.is_empty() {
            s.push_str("        true\n    }\n");
            return Ok(s);
        }
        // Integer values read by the checks.
        let mut exprs: Vec<Value> = Vec::new();
        for v in &c.values {
            if let (Kind::IntKind { range: r }, None) = (&v.kind, v.capacity) {
                let (lo, hi) = (storage(r).min, storage(r).max);
                if r.min > lo || r.max < hi {
                    exprs.push(Value::Field {
                        attribute: v.attr.id.clone(),
                    });
                }
            }
        }
        exprs.extend(c.class.invariants.iter().map(|i| lower(&i.expr)));
        let refs: Vec<&Value> = exprs.iter().collect();
        s.push_str(&self.bindings(c, &refs, "self"));
        s.push_str("        let mut holds = true;\n");
        for (check, note) in checks {
            s.push_str(&format!("        // {note}\n"));
            s.push_str(&statement(8, "holds &= ", &check, ";"));
        }
        s.push_str("        holds\n    }\n");
        Ok(s)
    }

    pub(super) fn param_type(&self, k: &Kind) -> String {
        match k {
            Kind::IntKind { .. } => "i32".to_string(),
            other => rust_type(self.model, other),
        }
    }

    pub(super) fn event(
        &self,
        c: &BoundedClass<'_>,
        e: &Event<'_>,
        p: &Procedure,
    ) -> Result<String, CartridgeError> {
        let m = c.machine.unwrap();
        let state = format!("self.{}", ident(&snake(&m.name)));
        let mut text = format!("The event `{}`.", words(&e.name));
        for t in &e.transitions {
            text.push_str(&format!("\n\n- `{}`", t.id));
            if let Some(d) = &t.description {
                text.push(':');
                for line in doc::lines(d) {
                    text.push_str(&format!("\n  {line}"));
                }
            }
        }
        let ranged: Vec<String> = p
            .arguments
            .iter()
            .filter_map(|a| {
                a.range.as_ref().map(|r| {
                    format!(
                        "the {} is from {} to {}",
                        words(&a.name),
                        words_num(r.min),
                        words_num(r.max)
                    )
                })
            })
            .collect();
        text.push_str("\n\n# Errors\n\nThe object is unchanged, and the event refused with:");
        if !ranged.is_empty() {
            text.push_str(&format!(
                "\n- `Refusal::{}` unless {};",
                refusal_name(Outcome::OutOfRange),
                ranged.join("; ")
            ));
        }
        text.push_str(&format!(
            "\n- `Refusal::{}` in a state without a transition on it;",
            refusal_name(Outcome::NotAllowed)
        ));
        let why = match (!p.refused.is_empty(), p.calls_refuse) {
            (true, true) => {
                Some("when none of its conditions holds, or an operation it calls refuses")
            }
            (true, false) => Some("when none of its conditions holds"),
            (false, true) => Some("when an operation it calls refuses"),
            (false, false) => None,
        };
        if let Some(why) = why {
            text.push_str(&format!(
                "\n- `Refusal::{}` {why};",
                refusal_name(Outcome::Refused)
            ));
        }
        text.push_str(&format!(
            "\n- `Refusal::{}` if its result would break a rule.",
            refusal_name(Outcome::RuleBroken)
        ));
        let mut s = String::from("\n");
        s.push_str(&doc::rust(&text, "    "));
        let mut params = vec!["&mut self".to_string()];
        for (a, k) in p.arguments.iter().zip(&e.kinds) {
            let name = local(&a.name);
            let name = if a.read { name } else { format!("_{name}") };
            params.push(format!("{name}: {}", self.param_type(k)));
        }
        let bridge = |op: &str| {
            self.bridges
                .iter()
                .any(|b| b.op.id == op && b.op.cases.is_empty())
        };
        if p.branches
            .iter()
            .any(|b| b.calls.iter().any(|call| bridge(&call.operation)))
        {
            params.push("library: &impl Library".to_string());
        }
        s.push_str(&signature(
            4,
            &format!("pub fn {}", ident(&snake(&e.name))),
            &params,
            " -> Result<(), Refusal>",
        ));
        for a in &p.arguments {
            let Some(r) = &a.range else { continue };
            s.push_str(&format!(
                "        if !({}..={}).contains(&{}) {{\n            return Err(Refusal::{});\n        }}\n",
                int(r.min),
                int(r.max),
                local(&a.name),
                refusal_name(Outcome::OutOfRange)
            ));
        }
        let exprs: Vec<&Value> = p.branches.iter().flat_map(procedure::reads).collect();
        s.push_str(&self.bindings(c, &exprs, "self"));
        s.push_str("        let mut next = *self;\n");
        let mut first = true;
        for b in &p.branches {
            let id = &b.transition;
            let in_source = format!("{state} == {}", self.state_literal(c, &b.source));
            let cond = match (&b.condition, b.guarded) {
                (Some(g), true) => {
                    let (text, gt, prec) = self.expr(c, Some(e), id, g, "self")?;
                    if gt != Ty::Bool {
                        return Err(unsupported(id, "a condition is true or false"));
                    }
                    let g = if prec >= AND {
                        text
                    } else {
                        format!("({text})")
                    };
                    format!("{in_source} && {g}")
                }
                _ => in_source,
            };
            s.push_str(&branch(first, &cond));
            first = false;
            s.push_str(&format!("            // {id}\n"));
            // The state first: the effects after it are then the same in
            // transitions that differ only in their target, and the
            // compiler shares them (effects read `self`, never the state
            // of `next`).
            s.push_str(&format!(
                "            next.{} = {};\n",
                ident(&snake(&m.name)),
                self.state_literal(c, &b.target)
            ));
            for a in &b.writes {
                let v = c
                    .values
                    .iter()
                    .find(|v| v.attr.id == a.attribute)
                    .ok_or_else(|| unsupported(id, format!("{} is not stored", a.attribute)))?;
                let field = ident(&snake(&v.attr.name));
                let value = match (&a.value, &v.kind) {
                    (Value::Constant { value }, Kind::IntKind { .. }) => int(*value),
                    _ => {
                        let (text, vt, _) = self.expr(c, Some(e), id, &a.value, "self")?;
                        if vt != ty(&v.kind) {
                            return Err(unsupported(
                                id,
                                "the value does not have the attribute's type",
                            ));
                        }
                        if vt == Ty::Int {
                            format!("fit({text})?")
                        } else {
                            text
                        }
                    }
                };
                s.push_str(&statement(12, &format!("next.{field} = "), &value, ";"));
            }
            for call in &b.calls {
                s.push_str(&self.call(c, e, id, call)?);
            }
            for u in &b.updates {
                let v = c
                    .values
                    .iter()
                    .find(|v| v.attr.id == u.list && v.capacity.is_some())
                    .ok_or_else(|| unsupported(id, format!("{} is not a list", u.list)))?;
                let field = ident(&snake(&v.attr.name));
                match &u.value {
                    None => s.push_str(&format!("            next.{field}.clear();\n")),
                    Some(x) => {
                        let value = match (x, &v.kind) {
                            (Value::Constant { value }, Kind::IntKind { .. }) => int(*value),
                            _ => {
                                let (text, vt, _) = self.expr(c, Some(e), id, x, "self")?;
                                if vt != ty(&v.kind) {
                                    return Err(unsupported(
                                        id,
                                        "the value does not have the type of the list's elements",
                                    ));
                                }
                                if vt == Ty::Int {
                                    format!("fit({text})?")
                                } else {
                                    text
                                }
                            }
                        };
                        s.push_str(&statement(
                            12,
                            &format!("next.{field}.push("),
                            &value,
                            ")?;",
                        ));
                    }
                }
            }
        }
        for source in &p.refused {
            s.push_str(&branch(
                false,
                &format!("{state} == {}", self.state_literal(c, source)),
            ));
            s.push_str(&format!(
                "            // {} in {}: no condition holds\n            return Err(Refusal::{});\n",
                words(&e.name),
                c.state_name(source),
                refusal_name(Outcome::Refused)
            ));
        }
        s.push_str(&format!(
            "        }} else {{\n            // {}: {} is not allowed in this state\n            return Err(Refusal::{});\n        }}\n        self.commit(&next)\n    }}\n",
            m.id,
            words(&e.name),
            refusal_name(Outcome::NotAllowed)
        ));
        Ok(s)
    }
}
