//! The source file's functions: rules, initialisation, postconditions and events.

use super::*;

impl<'a> Gen<'a> {
    pub(super) fn rules_hold(&self, c: &ClassGen<'_>) -> Result<String, CartridgeError> {
        // The predicate's conjuncts, in ACSL, as the checks are written.
        let mut acc: Vec<String> = Vec::new();
        let mut left_out: Vec<String> = Vec::new();
        let mut s = format!(
            "\nbool {}_rules_hold(const {}_t *self)\n{{\n    bool holds = false;\n    if (self != NULL) {{\n        holds = true;\n",
            c.prefix, c.prefix
        );
        for f in &c.fields {
            if let Some((n, _)) = f.capacity {
                s.push_str(&format!(
                    "        /* {}: at most {n} values */\n        holds = holds && (self->{} <= {n}U);\n",
                    f.attr.id,
                    f.count()
                ));
                acc.push(format!("self->{} <= {n}", f.count()));
            }
            let Some(r) = &f.range else { continue };
            let (_, lo, hi) = storage(r);
            let element = match f.capacity {
                Some(_) => format!("{}[position]", f.ident),
                None => f.ident.clone(),
            };
            let mut checks = Vec::new();
            if r.min > lo {
                checks.push(format!(
                    "((int32_t)self->{element} >= {})",
                    int_lit(r.min).0
                ));
            }
            if r.max < hi {
                checks.push(format!(
                    "((int32_t)self->{element} <= {})",
                    int_lit(r.max).0
                ));
            }
            if checks.is_empty() {
                continue;
            }
            if let Some((n, count_type)) = f.capacity {
                let each: Vec<String> = checks
                    .iter()
                    .map(|c| c.replace("[position]", "[i]"))
                    .collect();
                // In parentheses: a quantifier reaches as far right as it can.
                let all = format!(
                    "(\\forall integer i; 0 <= i < self->{} ==> ({}))",
                    f.count(),
                    each.join(" && ")
                );
                let before = acsl_and(&acc);
                s.push_str(&format!(
                    "        /* {}: each from {} to {} */\n        /*@ loop invariant 0 <= position <= {n};\n            loop invariant holds <==> ({before} && (\\forall integer i; 0 <= i < position ==> ({})));\n            loop invariant position <= self->{};\n            loop assigns position, holds;\n            loop variant {n} - position; */\n        for ({count_type} position = 0U; (position < self->{}) && (position < {n}U); position++) {{\n",
                    f.attr.id,
                    words_num(r.min),
                    words_num(r.max),
                    each.join(" && "),
                    f.count(),
                    f.count()
                ));
                acc.push(all);
                for check in checks {
                    s.push_str(&format!("            holds = holds && {check};\n"));
                }
                s.push_str("        }\n");
                continue;
            }
            s.push_str(&format!(
                "        /* {}: from {} to {} */\n",
                f.attr.id,
                words_num(r.min),
                words_num(r.max)
            ));
            for check in checks {
                s.push_str(&format!("        holds = holds && {check};\n"));
                acc.push(check);
            }
        }
        for inv in &c.class.invariants {
            let v = rewrite::value(self.model, targets::c(), &lower(&inv.expr));
            let (text, ty, _) = self.expr(c, &[], &inv.id, &v, "self->")?;
            if ty != CTy::Bool {
                return Err(unsupported(&inv.id, "a rule is a true/false condition"));
            }
            s.push_str(&format!(
                "        /* {}: rule \"{}\" */\n        holds = holds && ({text});\n",
                inv.id,
                tuml_words(&inv.name)
            ));
            if calls_function(&text) {
                left_out.push(inv.id.clone());
            } else {
                acc.push(format!("({text})"));
            }
        }
        s.push_str("    }\n    return holds;\n}\n");
        self.complete.set(left_out.is_empty());
        let name = format!("{}_valid", c.prefix);
        let mut head = String::new();
        if !left_out.is_empty() {
            head.push_str(&format!(
                "\n/* ACSL: {name} leaves out {}, which call a function; {}_rules_hold checks them. */",
                left_out.join(", "),
                c.prefix
            ));
        }
        let body = if acc.is_empty() {
            "\\true".to_string()
        } else {
            acc.join("\n      && ")
        };
        head.push_str(&format!(
            "\n/*@ predicate {name}({}_t *self) =\n      {body}; */\n",
            c.prefix
        ));
        let exact = if self.complete.get() {
            format!("\n    ensures (self != \\null && {name}(self)) ==> \\result;")
        } else {
            String::new()
        };
        head.push_str(&format!(
            "\n/*@ requires self == \\null || \\valid_read(self);\n    assigns \\nothing;\n    ensures \\result ==> (self != \\null && {name}(self));{exact} */"
        ));
        Ok(format!("{head}{s}"))
    }

    pub(super) fn init(&self, c: &ClassGen<'_>) -> Result<String, CartridgeError> {
        let always = if self.complete.get() {
            format!(
                "\n    ensures self != \\null ==> \\result == {};",
                self.status(Outcome::Ok)
            )
        } else {
            String::new()
        };
        let mut s = format!(
            "\n/*@ requires self == \\null || \\valid(self);\n    assigns *self;\n    ensures self == \\null ==> \\result == {};\n    ensures \\result == {} ==> {}_valid(self);{always} */",
            self.status(Outcome::InvalidArgument),
            self.status(Outcome::Ok),
            c.prefix
        );
        s.push_str(&format!(
            "\n{} {}_init({}_t *self)\n{{\n    {} status = {};\n    if (self == NULL) {{\n        status = {};\n    }} else {{\n",
            self.status_type(),
            c.prefix,
            c.prefix,
            self.status_type(),
            self.status(Outcome::Ok),
            self.status(Outcome::InvalidArgument),
        ));
        for f in &c.fields {
            if let Some((n, count_type)) = f.capacity {
                // A list starts empty; its elements hold a value of the type.
                let fill = match &f.ty {
                    CTy::Int => literal(f, 0),
                    CTy::Bool => "false".to_string(),
                    CTy::Enum(e) => self
                        .model
                        .enums
                        .iter()
                        .find(|x| x.id == *e)
                        .and_then(|x| x.literals.first())
                        .and_then(|l| self.enum_literal(&l.id))
                        .ok_or_else(|| unsupported(&f.attr.id, "an enumeration without values"))?,
                };
                s.push_str(&format!(
                    "        /*@ loop invariant 0 <= position <= {n};\n            loop assigns position, self->{}[0 .. {n} - 1];\n            loop variant {n} - position; */\n        for ({count_type} position = 0U; position < {n}U; position++) {{\n            self->{}[position] = {fill};\n        }}\n        self->{} = 0U;\n",
                    f.ident,
                    f.ident,
                    f.count()
                ));
                continue;
            }
            let e = f.attr.initial.as_ref().unwrap();
            let value = match (e, &f.ty) {
                (Expr::IntLit { value }, CTy::Int) => literal(f, *value),
                (Expr::BoolLit { value }, CTy::Bool) => value.to_string(),
                (Expr::EnumLit { literal }, CTy::Enum(_)) => {
                    self.enum_literal(literal).ok_or_else(|| {
                        unsupported(&f.attr.id, "the initial value is not a known literal")
                    })?
                }
                _ => {
                    return Err(unsupported(
                        &f.attr.id,
                        "the initial value does not match the type",
                    ));
                }
            };
            s.push_str(&format!("        self->{} = {value};\n", f.ident));
        }
        if let Some(m) = c.machine {
            s.push_str(&format!(
                "        self->{} = {};\n",
                c.state_field,
                c.state_literal(&m.initial)
            ));
        }
        s.push_str(&format!(
            "        if (!{}_rules_hold(self)) {{\n            status = {};\n        }} else {{\n            /* The initial values keep the rules. */\n        }}\n    }}\n    return status;\n}}\n",
            c.prefix,
            self.status(Outcome::RuleBroken)
        ));
        Ok(s)
    }

    /// The postconditions (`afterwards …`) of an event's transitions, as
    /// `ensures` clauses: when the event succeeds from the transition's
    /// source, with its condition true and no earlier branch's, the
    /// postcondition holds, reading `\old` values before the event. The gate
    /// proved them from the model; Frama-C proves them of this code.
    /// Conditions on lists call helper functions, which ACSL cannot: those
    /// postconditions are left to the derived tests, and said so in a C
    /// comment before the contract (returned second; MISRA C rule 3.1
    /// forbids `//` inside the contract's block comment).
    pub(super) fn postconditions(
        &self,
        c: &ClassGen<'_>,
        e: &EventView<'_>,
        p: &Procedure,
    ) -> Result<(String, String), CartridgeError> {
        let mut out = String::new();
        let mut notes = String::new();
        let old = |x: &str| format!("\\old({x})");
        for (k, b) in p.branches.iter().enumerate() {
            let Some(post) = &b.afterwards else { continue };
            let id = &b.transition;
            let reads_lists = |x: &Value| procedure::reads_lists(x);
            let earlier: Vec<&procedure::Branch> = p.branches[..k]
                .iter()
                .filter(|o| o.source == b.source)
                .collect();
            if reads_lists(post)
                || b.condition.as_ref().is_some_and(reads_lists)
                || earlier
                    .iter()
                    .any(|o| o.condition.as_ref().is_some_and(reads_lists))
            {
                notes.push_str(&format!(
                    "\n/* {id}: its postcondition reads a list; the derived tests check it. */"
                ));
                continue;
            }
            let mut cond = vec![
                "self != \\null".to_string(),
                format!("\\result == {}", self.status(Outcome::Ok)),
                old(&format!(
                    "self->{} == {}",
                    c.state_field,
                    c.state_literal(&b.source)
                )),
            ];
            if let Some(g) = &b.condition {
                cond.push(old(&self.expr(c, e.params, id, g, "self->")?.0));
            }
            for o in earlier {
                if let Some(g) = &o.condition {
                    cond.push(format!(
                        "!{}",
                        old(&self.expr(c, e.params, id, g, "self->")?.0)
                    ));
                }
            }
            out.push_str(&format!(
                "\n    ensures ({}) ==> ({});",
                cond.join(" && "),
                self.expr(c, e.params, id, post, "self->")?.0
            ));
        }
        Ok((out, notes))
    }

    pub(super) fn event(
        &self,
        c: &ClassGen<'_>,
        e: &EventView<'_>,
        p: &Procedure,
    ) -> Result<String, CartridgeError> {
        let never_broken = if self.complete.get() {
            format!(
                "\n    ensures \\result != {};",
                self.status(Outcome::RuleBroken)
            )
        } else {
            String::new()
        };
        let (posts, notes) = self.postconditions(c, e, p)?;
        let mut s = format!(
            "{notes}\n/*@ requires self == \\null || (\\valid(self) && {p}_valid(self));\n    assigns *self;\n    ensures self == \\null ==> \\result == {};\n    ensures self != \\null ==> {p}_valid(self);\n    ensures (self != \\null && \\result != {}) ==> ({});{never_broken}{posts} */",
            self.status(Outcome::InvalidArgument),
            self.status(Outcome::Ok),
            unchanged(c).join("\n        && "),
            p = c.prefix
        );
        s.push_str(&format!("\n{}\n{{\n", self.event_signature(c, e)));
        s.push_str(&format!(
            "    {} status = {};\n",
            self.status_type(),
            self.status(Outcome::NotAllowed)
        ));
        // Parameters that no condition or effect reads.
        for (param, a) in e.params.iter().zip(&p.arguments) {
            if !a.read {
                s.push_str(&format!("    (void){};\n", self.param_ident(param)));
            }
        }
        s.push_str(&format!(
            "    if (self == NULL) {{\n        status = {};\n",
            self.status(Outcome::InvalidArgument)
        ));
        let mut range_checks = Vec::new();
        for (param, a) in e.params.iter().zip(&p.arguments) {
            let Some(r) = &a.range else { continue };
            let name = self.param_ident(param);
            if r.min > INT32_MIN {
                range_checks.push(format!("({name} < {})", int_lit(r.min).0));
            }
            if r.max < INT32_MAX {
                range_checks.push(format!("({name} > {})", int_lit(r.max).0));
            }
        }
        if !range_checks.is_empty() {
            s.push_str(&format!(
                "    }} else if ({}) {{\n        status = {};\n",
                range_checks.join(" || "),
                self.status(Outcome::OutOfRange)
            ));
        }
        let m = c.machine.unwrap();
        // With arrays, assigned rather than initialised: cppcheck takes the
        // initialiser for a partial array initialisation (rule 9.3).
        let copy = if c.fields.iter().any(|f| f.capacity.is_some()) {
            format!("{}_t next;\n        next = *self;", c.prefix)
        } else {
            format!("{}_t next = *self;", c.prefix)
        };
        s.push_str(&format!("    }} else {{\n        {copy}\n"));
        let mut first = true;
        for b in &p.branches {
            let id = &b.transition;
            let in_source = format!(
                "(self->{} == {})",
                c.state_field,
                c.state_literal(&b.source)
            );
            let cond = match (&b.condition, b.guarded) {
                (Some(g), true) => {
                    let (text, ty, _) = self.expr(c, e.params, id, g, "self->")?;
                    if ty != CTy::Bool {
                        return Err(unsupported(id, "a condition is true or false"));
                    }
                    format!("{in_source} && ({text})")
                }
                _ => in_source,
            };
            let open = format!("        {}if (", if first { "" } else { "} else " });
            if open.len() + cond.len() + 3 <= WIDTH {
                s.push_str(&format!("{open}{cond}) {{\n"));
            } else {
                // The condition of the transition on its own line.
                let (state, guard) = cond.split_once(" && ").unwrap_or((&cond, ""));
                s.push_str(&format!("{open}{state}\n            && {guard}) {{\n"));
            }
            first = false;
            s.push_str(&format!("            /* {id} */\n"));
            for a in &b.writes {
                let f = c
                    .fields
                    .iter()
                    .find(|f| f.attr.id == a.attribute)
                    .ok_or_else(|| unsupported(id, format!("{} is not stored", a.attribute)))?;
                let (text, ty, atomic) = self.expr(c, e.params, id, &a.value, "self->")?;
                if ty != f.ty {
                    return Err(unsupported(
                        id,
                        "the value does not have the attribute's type",
                    ));
                }
                let value = if let Value::Constant { value } = a.value {
                    literal(f, value)
                } else if ty == CTy::Int && !atomic {
                    // MISRA C:2012 rule 10.8: a calculation is not cast to
                    // another type directly; it is named first. The gate
                    // proved the value fits the attribute's range.
                    let local = format!("{}_value", f.ident);
                    s.push_str(&format!("            const int32_t {local} = {text};\n"));
                    format!("({}){local}", f.c_type)
                } else if ty == CTy::Int {
                    format!("({}){text}", f.c_type)
                } else {
                    text
                };
                s.push_str(&format!("            next.{} = {value};\n", f.ident));
            }
            s.push_str(&format!(
                "            next.{} = {};\n            status = {};\n",
                c.state_field,
                c.state_literal(&b.target),
                self.status(Outcome::Ok)
            ));
            for u in &b.updates {
                let f = c
                    .fields
                    .iter()
                    .find(|f| f.attr.id == u.list && f.capacity.is_some())
                    .ok_or_else(|| unsupported(id, format!("{} is not a list", u.list)))?;
                let (n, _) = f.capacity.unwrap();
                let Some(x) = &u.value else {
                    s.push_str(&format!("            next.{} = 0U;\n", f.count()));
                    continue;
                };
                // The gate proved there is room (rule R.ListFull); the check
                // keeps every write inside the array regardless.
                s.push_str(&format!("            if (next.{} < {n}U) {{\n", f.count()));
                let (text, ty, atomic) = self.expr(c, e.params, id, x, "self->")?;
                if ty != f.ty {
                    return Err(unsupported(
                        id,
                        "the value does not have the type of the list's elements",
                    ));
                }
                let value = if let Value::Constant { value } = x {
                    literal(f, *value)
                } else if ty == CTy::Int && !atomic {
                    let local = format!("{}_value", f.ident);
                    s.push_str(&format!(
                        "                const int32_t {local} = {text};\n"
                    ));
                    format!("({}){local}", f.c_type)
                } else if ty == CTy::Int {
                    format!("({}){text}", f.c_type)
                } else {
                    text
                };
                s.push_str(&format!(
                    "                next.{}[next.{}] = {value};\n                next.{}++;\n            }} else {{\n                /* Unreachable: the gate proved there is room. */\n                status = {};\n            }}\n",
                    f.ident,
                    f.count(),
                    f.count(),
                    self.status(Outcome::RuleBroken)
                ));
            }
            for call in &b.calls {
                s.push_str(&self.call(c, e, id, call)?);
            }
        }
        for source in &p.refused {
            s.push_str(&format!(
                "        }} else if (self->{} == {}) {{\n            /* {} in {}: no condition holds */\n            status = {};\n",
                c.state_field,
                c.state_literal(source),
                tuml_words(&e.name),
                c.state_name(source),
                self.status(Outcome::Refused)
            ));
        }
        s.push_str(&format!(
            "        }} else {{\n            /* {}: {} is not allowed in this state */\n            status = {};\n        }}\n",
            m.id,
            tuml_words(&e.name),
            self.status(Outcome::NotAllowed)
        ));
        s.push_str(&format!(
            "        if (status == {}) {{\n            if ({}_rules_hold(&next)) {{\n                *self = next;\n            }} else {{\n                status = {};\n            }}\n        }} else {{\n            /* The object is unchanged. */\n        }}\n    }}\n    return status;\n}}\n",
            self.status(Outcome::Ok),
            c.prefix,
            self.status(Outcome::RuleBroken)
        ));
        Ok(s)
    }
}
