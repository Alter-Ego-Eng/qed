//! C expressions from model values, with the target's rewrites.

use super::*;

impl<'a> Gen<'a> {
    /// Add a static function, once: `text` writes its name as `{NAME}`. A
    /// function identical to one already written is not written again; the
    /// name to call is returned.
    /// A value of the model with the C target's rewrites applied
    /// (`model/targets/c.tuml`), read where `params` and `scope` are names.
    pub(super) fn rewritten(&self, params: &[Parameter], scope: &[String], v: &Value) -> Value {
        let names: Vec<String> = params.iter().map(|p| p.name.clone()).collect();
        rewrite::value_in(self.model, targets::c(), v, &names, scope)
    }

    pub(super) fn helper(&self, name: &str, text: String) -> String {
        let mut helpers = self.helpers.borrow_mut();
        if let Some((n, _)) = helpers
            .iter()
            .find(|(n, t)| *n == name || *t == text.replace("{NAME}", n))
        {
            return n.clone();
        }
        helpers.push((name.to_string(), text.replace("{NAME}", name)));
        name.to_string()
    }

    /// The C type of a value of this type in a calculation.
    pub(super) fn scalar_c_type(&self, t: &CTy) -> String {
        match t {
            CTy::Int => "int32_t".to_string(),
            CTy::Bool => "bool".to_string(),
            CTy::Enum(e) => self.enum_type(e),
        }
    }

    /// An expression: its text, its type, and whether it is a single operand
    /// (a name, a literal or a cast) that needs no parentheses.
    pub(super) fn expr(
        &self,
        c: &ClassGen<'_>,
        params: &[Parameter],
        element: &str,
        e: &Value,
        obj: &str,
    ) -> Result<(String, CTy, bool), CartridgeError> {
        let operand = |x: (String, CTy, bool)| {
            if x.2 { x.0 } else { format!("({})", x.0) }
        };
        Ok(match e {
            Value::Constant { value } => {
                let (t, atomic) = int_lit(*value);
                (t, CTy::Int, atomic)
            }
            Value::Truth { value } => (value.to_string(), CTy::Bool, true),
            Value::Literal { literal } => {
                let l = self
                    .enum_literal(literal)
                    .ok_or_else(|| unsupported(element, format!("unknown value {literal}")))?;
                let owner = literal.rsplit_once('.').map_or("", |x| x.0).to_string();
                (l, CTy::Enum(owner), true)
            }
            Value::Field { attribute: attr } => {
                let f = c
                    .fields
                    .iter()
                    .find(|f| f.attr.id == *attr)
                    .ok_or_else(|| unsupported(element, format!("{attr} is not stored")))?;
                match f.ty {
                    CTy::Int => (format!("(int32_t){obj}{}", f.ident), CTy::Int, true),
                    _ => (format!("{obj}{}", f.ident), f.ty.clone(), true),
                }
            }
            // Only in postconditions, which appear in ACSL contracts only.
            Value::Earlier { attribute } => {
                let (now, ty, _) = self.expr(
                    c,
                    params,
                    element,
                    &Value::Field {
                        attribute: attribute.clone(),
                    },
                    obj,
                )?;
                (format!("\\old({now})"), ty, true)
            }
            Value::Name { name } if self.scope.borrow().iter().any(|(v, _, _)| v == name) => {
                let scope = self.scope.borrow();
                let (_, local, ty) = scope.iter().rev().find(|(v, _, _)| v == name).unwrap();
                (local.clone(), ty.clone(), true)
            }
            Value::Name { name } => {
                let p = params
                    .iter()
                    .find(|p| p.name == *name)
                    .ok_or_else(|| unsupported(element, format!("unknown parameter {name}")))?;
                let ty = match &p.r#type {
                    TypeRef::PrimTypeRef {
                        prim: PrimType::Int,
                    } => CTy::Int,
                    TypeRef::PrimTypeRef {
                        prim: PrimType::Bool,
                    } => CTy::Bool,
                    TypeRef::EnumTypeRef { target } => CTy::Enum(target.clone()),
                    _ => return Err(unsupported(element, "unsupported parameter type")),
                };
                (self.param_ident(p), ty, true)
            }
            Value::Unary {
                operator: op,
                operand: x,
            } => {
                let inner = self.expr(c, params, element, x, obj)?;
                let ty = inner.1.clone();
                match op {
                    Operator::Not => (format!("!{}", operand(inner)), CTy::Bool, false),
                    Operator::Neg => (format!("-{}", operand(inner)), ty, false),
                    _ => return Err(unsupported(element, format!("{op:?} on one value"))),
                }
            }
            Value::Binary {
                operator: op,
                left: lhs,
                right: rhs,
            } => {
                let l = self.expr(c, params, element, lhs, obj)?;
                let r = self.expr(c, params, element, rhs, obj)?;
                let (sym, ty) = match op {
                    Operator::Add => ("+", CTy::Int),
                    Operator::Sub => ("-", CTy::Int),
                    Operator::Mul => ("*", CTy::Int),
                    Operator::Eq => ("==", CTy::Bool),
                    Operator::Ne => ("!=", CTy::Bool),
                    Operator::Lt => ("<", CTy::Bool),
                    Operator::Le => ("<=", CTy::Bool),
                    Operator::Gt => (">", CTy::Bool),
                    Operator::Ge => (">=", CTy::Bool),
                    Operator::And => ("&&", CTy::Bool),
                    Operator::Or => ("||", CTy::Bool),
                    Operator::Not | Operator::Neg => {
                        return Err(unsupported(element, format!("{op:?} on two values")));
                    }
                };
                (format!("{} {sym} {}", operand(l), operand(r)), ty, false)
            }
            Value::Count { list } => {
                let f = list_field(c, element, list)?;
                (format!("(int32_t){obj}{}", f.count()), CTy::Int, true)
            }
            // `bounded::recursion` refuses operations that call themselves
            // before anything is lowered.
            Value::Repeat { .. } => {
                return Err(unsupported(
                    element,
                    "a value computed in rounds, which C targets refuse",
                ));
            }
            Value::Apply { operation, .. } => {
                return Err(unsupported(
                    element,
                    format!("{operation} calls itself, which C targets refuse"),
                ));
            }
            Value::Total { .. }
            | Value::Pick { .. }
            | Value::Exists { .. }
            | Value::ForAll { .. } => {
                return Err(unsupported(
                    element,
                    "a list read without a loop (`model/targets/c.tuml` writes quantifiers as loops)",
                ));
            }
            Value::Loop {
                fold: Fold::Sum,
                list,
                ..
            } => {
                let f = list_field(c, element, list)?;
                let (n, count_type) = f.capacity.unwrap();
                let name = format!("{}_{}_sum", c.prefix, f.ident);
                let name = self.helper(
                    &name,
                    format!(
                        "\n/* {}: the sum of its values, which the gate proved fits (rule R.Aggregate). */\n/*@ requires \\valid_read(self);\n    assigns \\nothing;\n    ensures ({inside}) ==> self->{count} * {min} <= \\result <= self->{count} * {max}; */\nstatic int32_t {{NAME}}(const {}_t *self)\n{{\n    int32_t sum = 0;\n    /*@ loop invariant 0 <= position <= {n};\n        loop invariant position <= self->{count};\n        loop invariant position * {lo} <= sum <= position * {hi};\n        loop invariant ({inside}) ==> position * {min} <= sum <= position * {max};\n        loop assigns position, sum;\n        loop variant {n} - position; */\n    for ({count_type} position = 0U; (position < self->{}) && (position < {n}U); position++) {{\n        sum += (int32_t)self->{}[position];\n    }}\n    return sum;\n}}\n",
                        f.attr.id,
                        c.prefix,
                        f.count(),
                        f.ident,
                        lo = f.range.as_ref().map_or(0, |r| storage(r).1),
                        hi = f.range.as_ref().map_or(0, |r| storage(r).2),
                        min = f.range.as_ref().map_or(0, |r| r.min),
                        max = f.range.as_ref().map_or(0, |r| r.max),
                        count = f.count(),
                        inside = format!(
                            "self->{c} <= {n} && \\forall integer i; 0 <= i < self->{c} ==> {} <= self->{}[i] <= {}",
                            f.range.as_ref().map_or(0, |r| r.min),
                            f.ident,
                            f.range.as_ref().map_or(0, |r| r.max),
                            c = f.count()
                        ),
                    ),
                );
                (format!("{name}({})", pointer(obj)), CTy::Int, true)
            }
            Value::Loop {
                fold: fold @ (Fold::Largest | Fold::Smallest),
                list,
                start,
                ..
            } => {
                let f = list_field(c, element, list)?;
                let (n, count_type) = f.capacity.unwrap();
                let largest = *fold == Fold::Largest;
                let op = if largest { "largest" } else { "smallest" };
                let empty =
                    start.ok_or_else(|| unsupported(element, "a loop without its start"))?;
                let name = format!("{}_{}_{op}", c.prefix, f.ident);
                let (min, max) = f.range.as_ref().map_or((0, 0), |r| (r.min, r.max));
                let (lo, hi) = f
                    .range
                    .as_ref()
                    .map_or((0, 0), |r| (storage(r).1, storage(r).2));
                let name = self.helper(
                    &name,
                    format!(
                        "\n/* {}: the {op} of its values, {empty} when it has none. */\n/*@ requires \\valid_read(self);\n    assigns \\nothing;\n    ensures ({inside}) ==> {min} <= \\result <= {max}; */\nstatic int32_t {{NAME}}(const {}_t *self)\n{{\n    int32_t best = {empty};\n    /*@ loop invariant 0 <= position <= {n};\n        loop invariant position <= self->{count};\n        loop invariant {least} <= best <= {most};\n        loop invariant ({inside}) ==> {min} <= best <= {max};\n        loop assigns position, best;\n        loop variant {n} - position; */\n    for ({count_type} position = 0U; (position < self->{count}) && (position < {n}U); position++) {{\n        int32_t value = (int32_t)self->{}[position];\n        if (value {keep} best) {{\n            best = value;\n        }}\n    }}\n    return best;\n}}\n",
                        f.attr.id,
                        c.prefix,
                        f.ident,
                        keep = if largest { ">" } else { "<" },
                        least = lo.min(empty),
                        most = hi.max(empty),
                        count = f.count(),
                        inside = format!(
                            "self->{c} <= {n} && \\forall integer i; 0 <= i < self->{c} ==> {min} <= self->{}[i] <= {max}",
                            f.ident,
                            c = f.count()
                        ),
                    ),
                );
                (format!("{name}({})", pointer(obj)), CTy::Int, true)
            }
            Value::Choice {
                condition,
                chosen,
                other,
            } => {
                let k = self.expr(c, params, element, condition, obj)?;
                let a = self.expr(c, params, element, chosen, obj)?;
                let b = self.expr(c, params, element, other, obj)?;
                if a.1 != b.1 {
                    return Err(unsupported(element, "a choice between values of two types"));
                }
                let ty = a.1.clone();
                (
                    format!("({} ? {} : {})", operand(k), operand(a), operand(b)),
                    ty,
                    true,
                )
            }
            Value::Element { .. } => {
                return Err(unsupported(element, "lists are not unrolled on C targets"));
            }
            Value::Loop {
                fold,
                variable,
                list,
                condition,
                captured,
                ..
            } => {
                let (Some(var), Some(body)) = (variable, condition) else {
                    return Err(unsupported(element, "a loop without its condition"));
                };
                let exists = *fold == Fold::Any;
                let f = list_field(c, element, list)?;
                let (n, count_type) = f.capacity.unwrap();
                let name = format!(
                    "{}_{}_{}",
                    c.prefix,
                    if exists { "exists" } else { "for_each" },
                    self.helpers
                        .borrow()
                        .iter()
                        .filter(|(n, _)| n.contains("_exists_") || n.contains("_for_each_"))
                        .count()
                        + 1
                );
                // What the condition reads besides the object, as the
                // rewrite states it: event parameters, then the elements of
                // enclosing loops.
                let mut args = Vec::new();
                let mut decls = vec![format!("const {}_t *self", c.prefix)];
                for n in captured {
                    let scope = self.scope.borrow();
                    if let Some((_, local, ty)) = scope.iter().rev().find(|(v, _, _)| v == n) {
                        args.push(local.clone());
                        decls.push(format!("{} {local}", self.scalar_c_type(ty)));
                    } else {
                        let p = params.iter().find(|p| p.name == *n).ok_or_else(|| {
                            unsupported(element, format!("unknown parameter {n}"))
                        })?;
                        args.push(self.param_ident(p));
                        decls.push(format!("{} {}", self.param_c_type(p), self.param_ident(p)));
                    }
                }
                let mut local = c_ident(&snake(var));
                if LOCALS.contains(&local.as_str()) {
                    local.push_str("_value");
                }
                let (elem, elem_ty) = match &f.ty {
                    CTy::Int => (
                        format!("(int32_t)self->{}[position]", f.ident),
                        "int32_t".to_string(),
                    ),
                    other => (
                        format!("self->{}[position]", f.ident),
                        self.scalar_c_type(other),
                    ),
                };
                self.scope
                    .borrow_mut()
                    .push((var.clone(), local.clone(), f.ty.clone()));
                let b = self.expr(c, params, element, body, "self->");
                self.scope.borrow_mut().pop();
                let (b, bt, atomic) = b?;
                let b = if atomic { b } else { format!("({b})") };
                if bt != CTy::Bool {
                    return Err(unsupported(element, "a condition is true or false"));
                }
                let (flag, start, cond) = if exists {
                    ("found", "false", "!found")
                } else {
                    // Not `all`: cppcheck reads `al` as a literal with an
                    // `l` suffix (MISRA C:2012 rule 7.3).
                    ("every", "true", "every")
                };
                let what = if exists {
                    format!("whether some value of {} meets the condition", f.attr.id)
                } else {
                    format!("whether every value of {} meets the condition", f.attr.id)
                };
                let name = self.helper(
                    &name,
                    format!(
                        "\n/* {what}. */\n/*@ requires \\valid_read(self);\n    assigns \\nothing; */\nstatic bool {{NAME}}({})\n{{\n    bool {flag} = {start};\n    /*@ loop invariant 0 <= position <= {n};\n        loop assigns position, {flag};\n        loop variant {n} - position; */\n    for ({count_type} position = 0U; (position < self->{}) && (position < {n}U) && {cond}; position++) {{\n        const {elem_ty} {local} = {elem};\n        {flag} = {b};\n    }}\n    return {flag};\n}}\n",
                        decls.join(", "),
                        f.count(),
                    ),
                );
                let mut call = vec![pointer(obj)];
                call.extend(args);
                (format!("{name}({})", call.join(", ")), CTy::Bool, true)
            }
            Value::Length { .. } | Value::Contains { .. } => {
                return Err(unsupported(
                    element,
                    "text is not supported on embedded targets",
                ));
            }
            Value::Fraction { .. } => {
                return Err(unsupported(
                    element,
                    "decimals are not supported on embedded targets",
                ));
            }
            Value::Text { .. } => {
                return Err(unsupported(
                    element,
                    "text is not supported on embedded targets",
                ));
            }
        })
    }
}
