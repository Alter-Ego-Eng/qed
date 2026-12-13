//! Library functions and calls to bridges and library operations.

use super::*;

impl<'a> Gen<'a> {
    /// A library operation: a static function whose body the gate proved to
    /// meet the contract (L.Meets).
    pub(super) fn library_function(
        &self,
        b: &bounded::Bridge<'_>,
    ) -> Result<String, CartridgeError> {
        let class = bounded::body_class(b.op);
        let scope = ClassGen {
            class: &class,
            prefix: self.prefix.clone(),
            fields: Vec::new(),
            machine: None,
            state_field: String::new(),
            state_type: String::new(),
            events: Vec::new(),
        };
        let element = b.op.id.as_str();
        let params = &b.op.params;
        let mut text =
            b.op.description
                .clone()
                .unwrap_or_else(|| format!("The operation `{}`.", tuml_words(&b.op.name)));
        text.push_str(&format!(
            "\n\nModel element `{}`, a library operation: the gate proved that its\nbody meets the contract, so its results are not checked again.",
            b.op.id
        ));
        let rty = self.bridge_c_type(&b.result);
        let mut sig: Vec<String> = Vec::new();
        for (p, k) in params.iter().zip(&b.kinds) {
            sig.push(format!("{} {}", self.bridge_c_type(k), self.param_ident(p)));
        }
        let (ret, out) = if b.op.refuses {
            sig.push(format!("{rty} *result"));
            ("bool".to_string(), "*result")
        } else {
            (rty.clone(), "result")
        };
        if sig.is_empty() {
            sig.push("void".to_string());
        }
        let mut s = format!(
            "\n{}{}static {ret} {}({})\n{{\n",
            comment(&text, ""),
            self.bridge_acsl(b, true),
            self.bridge_function(b),
            sig.join(", ")
        );
        for p in params {
            let used = b.op.cases.iter().any(|c| {
                c.condition.as_ref().is_some_and(|g| uses_param(g, &p.name))
                    || c.result.as_ref().is_some_and(|v| uses_param(v, &p.name))
            });
            if !used {
                s.push_str(&format!("    (void){};\n", self.param_ident(p)));
            }
        }
        if b.op.refuses {
            s.push_str("    bool gives = true;\n");
        } else {
            let zero = match &b.result {
                Kind::IntKind { .. } => "0".to_string(),
                Kind::BoolKind => "false".to_string(),
                Kind::EnumKind { enumeration } => self
                    .model
                    .enums
                    .iter()
                    .find(|x| &x.id == enumeration)
                    .and_then(|x| x.literals.first())
                    .and_then(|l| self.enum_literal(&l.id))
                    .unwrap_or_default(),
            };
            s.push_str(&format!("    {rty} result = {zero};\n"));
        }
        let last = b.op.cases.len() - 1;
        for (i, case) in b.op.cases.iter().enumerate() {
            let stmt = match &case.result {
                None => "gives = false;".to_string(),
                Some(v) => {
                    let v = self.rewritten(params, &[], &lower(v));
                    let (t, ty, _) = self.expr(&scope, params, element, &v, "")?;
                    if ty != cty(&b.result) {
                        return Err(unsupported(element, "a case gives a value of another type"));
                    }
                    format!("{out} = {t};")
                }
            };
            match &case.condition {
                Some(g) => {
                    let g = self.rewritten(params, &[], &lower(g));
                    let (gt, _, _) = self.expr(&scope, params, element, &g, "")?;
                    let open = if i == 0 { "if" } else { "} else if" };
                    s.push_str(&format!("    {open} ({gt}) {{\n        {stmt}\n"));
                }
                None if i == 0 => s.push_str(&format!("    {stmt}\n")),
                None => s.push_str(&format!("    }} else {{\n        {stmt}\n    }}\n")),
            }
            if i == last && case.condition.is_some() {
                s.push_str("    }\n");
            }
        }
        let gives = if b.op.refuses { "gives" } else { "result" };
        s.push_str(&format!("    return {gives};\n}}\n"));
        Ok(s)
    }

    /// A call of an operation's function, after the transition's other
    /// effects: a refusal refuses the event, and a result outside the
    /// contract breaks a rule (the target cannot trust the library).
    pub(super) fn call(
        &self,
        c: &ClassGen<'_>,
        e: &EventView<'_>,
        element: &str,
        call: &Invocation,
    ) -> Result<String, CartridgeError> {
        let b = self
            .bridges
            .iter()
            .find(|b| b.op.id == call.operation)
            .ok_or_else(|| unsupported(element, format!("no operation {}", call.operation)))?;
        let target = c
            .fields
            .iter()
            .find(|f| f.attr.id == call.attribute && f.capacity.is_none())
            .ok_or_else(|| unsupported(element, format!("{} is not stored", call.attribute)))?;
        let op = c_ident(&snake(&b.op.name));
        let mut s = String::new();
        let mut args = Vec::new();
        for ((p, k), a) in b.op.params.iter().zip(&b.kinds).zip(&call.arguments) {
            let name = c_ident(&snake(&p.name));
            if let Some(n) = p.capacity {
                let Value::Field { attribute: attr } = a else {
                    return Err(unsupported(element, "a list is passed as `the L`"));
                };
                let f = list_field(c, element, attr)?;
                // The values, in the parameter's type; the rest is zero.
                let local = format!("{op}_{name}");
                let ty = self.bridge_c_type(k);
                let value = if matches!(k, Kind::IntKind { .. }) {
                    format!("({ty})self->{}[position]", f.ident)
                } else {
                    format!("self->{}[position]", f.ident)
                };
                let (cap, _) = f.capacity.expect("a list field");
                let zero = if matches!(k, Kind::IntKind { .. }) {
                    "0"
                } else {
                    "false"
                };
                if !matches!(k, Kind::IntKind { .. } | Kind::BoolKind) {
                    return Err(unsupported(
                        element,
                        "lists of enumeration values are not passed to operations yet",
                    ));
                }
                // Within the list's array too, when it is smaller.
                let within = if cap < n {
                    format!(
                        "(position < (uint32_t)self->{}) && (position < {cap}U)",
                        f.count()
                    )
                } else {
                    format!("position < (uint32_t)self->{}", f.count())
                };
                s.push_str(&format!(
                    "            {ty} {local}[{n}];\n            /*@ loop invariant 0 <= position <= {n};\n                loop assigns position, {local}[0 .. {n} - 1];\n                loop variant {n} - position; */\n            for (uint32_t position = 0U; position < {n}U; position++) {{\n                {local}[position] = ({within}) ? {value} : {zero};\n            }}\n"
                ));
                args.push(local);
                args.push(format!("(uint32_t)self->{}", f.count()));
            } else {
                let (text, ty, _) = self.expr(c, e.params, element, a, "self->")?;
                if ty != cty(k) {
                    return Err(unsupported(
                        element,
                        "the value does not have the parameter's type",
                    ));
                }
                args.push(text);
            }
        }
        let function = self.bridge_function(b);
        let result = format!("{op}_result");
        let rty = self.bridge_c_type(&b.result);
        // A library operation is proved: only a bridge's result is checked.
        let contract = match (&b.result, &b.op.result.range) {
            _ if !b.op.cases.is_empty() => None,
            (Kind::IntKind { .. }, Some(r)) => {
                let mut checks = Vec::new();
                if r.min > INT32_MIN {
                    checks.push(format!("({result} < {})", int_lit(r.min).0));
                }
                if r.max < INT32_MAX {
                    checks.push(format!("({result} > {})", int_lit(r.max).0));
                }
                (!checks.is_empty()).then(|| checks.join(" || "))
            }
            _ => None,
        };
        let store = if target.ty == CTy::Int {
            format!("({}){result}", target.c_type)
        } else {
            result.clone()
        };
        let zero = match &b.result {
            Kind::IntKind { .. } => "0".to_string(),
            Kind::BoolKind => "false".to_string(),
            Kind::EnumKind { enumeration } => self
                .model
                .enums
                .iter()
                .find(|x| &x.id == enumeration)
                .and_then(|x| x.literals.first())
                .and_then(|l| self.enum_literal(&l.id))
                .unwrap_or_default(),
        };
        let mut branches = Vec::new();
        if b.op.refuses {
            args.push(format!("&{result}"));
            s.push_str(&format!("            {rty} {result} = {zero};\n"));
            branches.push((
                format!("!{function}({})", args.join(", ")),
                format!(
                    "/* {} refuses: so does the event. */\n                status = {};",
                    tuml_words(&b.op.name),
                    self.status(Outcome::Refused)
                ),
            ));
        } else {
            s.push_str(&format!(
                "            const {rty} {result} = {function}({});\n",
                args.join(", ")
            ));
        }
        if let Some(check) = contract {
            branches.push((
                check,
                format!(
                    "/* The library broke the contract of {}. */\n                status = {};",
                    tuml_words(&b.op.name),
                    self.status(Outcome::RuleBroken)
                ),
            ));
        }
        let assign = format!("next.{} = {store};", target.ident);
        if branches.is_empty() {
            s.push_str(&format!("            {assign}\n"));
        } else {
            for (i, (cond, body)) in branches.iter().enumerate() {
                let open = if i == 0 { "if" } else { "} else if" };
                s.push_str(&format!(
                    "            {open} ({cond}) {{\n                {body}\n"
                ));
            }
            s.push_str(&format!(
                "            }} else {{\n                {assign}\n            }}\n"
            ));
        }
        Ok(s)
    }
}
