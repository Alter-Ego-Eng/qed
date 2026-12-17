//! The methods of each class: rules, events and their transitions.

use super::*;

pub(super) fn gen_impl(view: &View<'_>, c: &ClassView<'_>) -> Result<String, CartridgeError> {
    let mut s = format!("\nimpl {} {{\n", c.name);
    // new
    s.push_str(&format!(
        "    /// A new {}{}.\n",
        c.class.name,
        if c.machine.is_some() {
            ", in its initial state"
        } else {
            ""
        }
    ));
    s.push_str(&layout::signature(
        4,
        "pub fn new",
        &[
            "id: Uuid".to_string(),
            format!(
                "{}: {}",
                if c.editable().next().is_none() {
                    "_new"
                } else {
                    "new"
                },
                c.new_name()
            ),
        ],
        " -> Self",
    ));
    let mut inits = Vec::new();
    for f in &c.fields {
        inits.push(match f.role {
            Role::Key => "id".to_string(),
            Role::State => {
                let (m, en) = c.machine.as_ref().unwrap();
                let initial = m
                    .states
                    .iter()
                    .find(|st| st.id == m.initial)
                    .ok_or_else(|| {
                        unsupported(&m.id, "the initial state is not one of the states")
                    })?;
                format!("{}: {en}::{}", f.ident, rust::pascal(&initial.name))
            }
            Role::Plain => match initial_value(view, c, f)? {
                Some((value, false)) => format!("{0}: new.{0}.unwrap_or({value})", f.ident),
                // An empty text is the default (clippy's
                // `unwrap_or_default`).
                Some((value, true)) if value == "\"\".to_string()" => {
                    format!("{0}: new.{0}.unwrap_or_default()", f.ident)
                }
                Some((value, true)) => {
                    format!("{0}: new.{0}.unwrap_or_else(|| {value})", f.ident)
                }
                None => format!("{}: new.{}", f.ident, f.ident),
            },
        });
    }
    s.push_str(&format!(
        "        {}\n    }}\n",
        layout::struct_lit(8, &c.name, &inits)
    ));

    // apply
    let editable: Vec<&Field<'_>> = c.editable().collect();
    s.push_str("\n    /// Apply the changes of an update.\n");
    let changes = if editable.is_empty() {
        "_changes"
    } else {
        "changes"
    };
    s.push_str(&layout::signature(
        4,
        "pub fn apply",
        &[
            "&mut self".to_string(),
            format!("{changes}: {}", c.changes_name()),
        ],
        "",
    ));
    for f in &editable {
        s.push_str(&format!(
            "        if let Some(value) = changes.{} {{\n            self.{} = value;\n        }}\n",
            f.ident, f.ident
        ));
    }
    s.push_str("    }\n");

    // violations
    s.push_str("\n    /// The rules of the model that do not hold for this object.\n");
    s.push_str("    pub fn violations(&self) -> Vec<Violation> {\n");
    let ranged: Vec<(&Field<'_>, &Attribute, &Range)> = c
        .fields
        .iter()
        .filter_map(|f| {
            let a = f.attr?;
            Some((f, a, a.range.as_ref()?))
        })
        .collect();
    // Sizes: the most values of a list, the most characters of a text.
    let sized: Vec<(&Field<'_>, &Attribute)> = c
        .fields
        .iter()
        .filter_map(|f| {
            let a = f.attr?;
            (f.column.max_elements.is_some() || f.column.max_length.is_some()).then_some((f, a))
        })
        .collect();
    let local_rules = c.rules.iter().any(|r| !reads_linked(&r.expr));
    if !local_rules && ranged.is_empty() && sized.is_empty() {
        s.push_str("        Vec::new()\n    }\n");
    } else {
        s.push_str("        let mut violations = Vec::new();\n");
        for (f, a) in &sized {
            let mut checks = Vec::new();
            if let Some(n) = f.column.max_elements {
                checks.push((
                    format!("self.{}.len() > {n}", f.ident),
                    format!("the {} must hold at most {n} values", tuml_words(&a.name)),
                ));
            }
            if let Some(n) = f.column.max_length {
                let cond = match (f.column.max_elements.is_some(), f.column.nullable) {
                    (true, _) => {
                        format!("self.{}.iter().any(|v| v.chars().count() > {n})", f.ident)
                    }
                    (false, true) => {
                        format!(
                            "self.{}.as_ref().is_some_and(|v| v.chars().count() > {n})",
                            f.ident
                        )
                    }
                    (false, false) => format!("self.{}.chars().count() > {n}", f.ident),
                };
                checks.push((
                    cond,
                    format!(
                        "the {} must have at most {n} characters",
                        tuml_words(&a.name)
                    ),
                ));
            }
            for (cond, message) in checks {
                s.push_str(&format!("        if {cond} {{\n"));
                let call = layout::list(
                    12,
                    "violations.push(Violation::rule(",
                    &[rust::string(&a.id), rust::string(&message)],
                    "));",
                    CALL - "Violation::rule()".len(),
                );
                s.push_str(&format!("            {call}\n        }}\n"));
            }
        }
        for (f, a, r) in &ranged {
            let cond = if f.column.max_elements.is_some() {
                format!(
                    "self.{}.iter().any(|v| !{}.contains(v))",
                    f.ident,
                    range_expr(r)
                )
            } else if f.column.nullable {
                format!(
                    "self.{}.is_some_and(|v| !{}.contains(&v))",
                    f.ident,
                    range_expr(r)
                )
            } else {
                format!("!{}.contains(&self.{})", range_expr(r), f.ident)
            };
            s.push_str(&format!("        if {cond} {{\n"));
            let call = layout::list(
                12,
                "violations.push(Violation::rule(",
                &[
                    rust::string(&a.id),
                    rust::string(&range_message(&a.name, r)),
                ],
                "));",
                // The whole `Violation::rule(..)` is the argument of `push`.
                CALL - "Violation::rule()".len(),
            );
            s.push_str(&format!("            {call}\n        }}\n"));
        }
        let scope = ClassScope {
            links: &[],
            view,
            class: c,
            params: &[],
        };
        for r in c.rules.iter().filter(|r| !reads_linked(&r.expr)) {
            push_rule(&mut s, r, &scope)?;
        }
        s.push_str("        violations\n    }\n");
    }

    // Rules that read other objects (step 28d): checked once the handler
    // has loaded them, here and when one of them changes.
    let links = rule_links(view, c)?;
    if !links.is_empty() {
        s.push_str(
            "\n    /// The rules that read other objects and do not hold for this object.\n",
        );
        let mut params = vec!["&self".to_string()];
        params.extend(links.iter().map(Link::param));
        s.push_str(&layout::signature(
            4,
            "pub fn linked_violations",
            &params,
            " -> Vec<Violation>",
        ));
        s.push_str("        let mut violations = Vec::new();\n");
        let scope = ClassScope {
            links: &links,
            view,
            class: c,
            params: &[],
        };
        for r in c.rules.iter().filter(|r| reads_linked(&r.expr)) {
            push_rule(&mut s, r, &scope)?;
        }
        s.push_str("        violations\n    }\n");
    }

    // events
    if let Some((m, en)) = &c.machine {
        let state = c.state_field().map(|f| f.ident.clone()).unwrap_or_default();
        for e in &c.events {
            s.push_str(&gen_event(view, c, m, en, &state, e)?);
        }
    }
    s.push_str("}\n");
    Ok(s)
}

pub(super) fn gen_event(
    view: &View<'_>,
    c: &ClassView<'_>,
    m: &StateMachine,
    en: &str,
    state: &str,
    e: &Event<'_>,
) -> Result<String, CartridgeError> {
    let state_name = |id: &str| {
        m.states
            .iter()
            .find(|st| st.id == id)
            .map(|st| rust::pascal(&st.name))
            .unwrap_or_default()
    };
    let mut params = vec!["&mut self".to_string()];
    for p in e.params {
        let (ty, _) = prim_type(view.model, &p.r#type)
            .ok_or_else(|| unsupported(&m.id, format!("parameter {} has a class type", p.name)))?;
        let used = p.range.is_some()
            || p.length.is_some()
            || e.transitions.iter().any(|t| {
                t.guard.as_ref().is_some_and(|g| uses_param(g, &p.name))
                    || t.effect.iter().any(|a| uses_param(&a.value, &p.name))
                    || t.updates
                        .iter()
                        .any(|u| u.value.as_ref().is_some_and(|v| uses_param(v, &p.name)))
            });
        let name = rust::ident(&rust::snake(&p.name));
        params.push(if used {
            format!("{name}: {ty}")
        } else {
            format!("_{name}: {ty}")
        });
    }
    // The objects reached through associations, loaded by the handler.
    let links = event_links(view, c, e)?;
    for l in &links {
        params.push(l.param());
    }
    let mut s = format!("\n    /// The event `{}`.\n", e.name);
    s.push_str(&layout::signature(
        4,
        &format!("pub fn {}", e.method),
        &params,
        " -> Result<(), Refusal>",
    ));
    // Parameters outside their ranges are refused before anything else.
    for p in e.params {
        let Some(r) = &p.range else { continue };
        let name = rust::ident(&rust::snake(&p.name));
        s.push_str(&format!(
            "        if !{}.contains(&{name}) {{\n",
            range_expr(r)
        ));
        let call = layout::list(
            12,
            "return refuse(",
            &[
                rust::string(&e.transitions[0].id),
                rust::string(&range_message(&p.name, r)),
            ],
            ");",
            CALL,
        );
        s.push_str(&format!("            {call}\n        }}\n"));
    }
    // Texts longer than their length are refused too.
    for p in e.params {
        let Some(n) = p.length else { continue };
        let name = rust::ident(&rust::snake(&p.name));
        s.push_str(&format!("        if {name}.chars().count() > {n} {{\n"));
        let call = layout::list(
            12,
            "return refuse(",
            &[
                rust::string(&e.transitions[0].id),
                rust::string(&format!(
                    "the {} must have at most {n} characters",
                    tuml_words(&p.name)
                )),
            ],
            ");",
            CALL,
        );
        s.push_str(&format!("            {call}\n        }}\n"));
    }
    s.push_str(&format!("        match self.{state} {{\n"));
    let scope = ClassScope {
        links: &links,
        view,
        class: c,
        params: e.params,
    };
    // Sources whose transitions are all guarded: when no guard holds, the
    // event is refused with the conditions it needs.
    let mut guarded_only: Vec<(String, Vec<&Transition>)> = Vec::new();
    let mut handled = BTreeSet::new();
    for t in &e.transitions {
        if let Some(call) = t.calls.first() {
            return Err(unsupported(
                &t.id,
                format!(
                    "the operation {} is a bridge: services do not bind operations to libraries yet (embedded C and no_std Rust do)",
                    tuml_words(&call.operation)
                ),
            ));
        }
        let source = state_name(&t.source);
        let arm = match &t.guard {
            Some(g) => {
                let (cond, _) = rust::expr(&t.id, g, &scope)?;
                format!("{en}::{source} if {cond} => {{")
            }
            None => format!("{en}::{source} => {{"),
        };
        if 12 + arm.len() > layout::WIDTH {
            return Err(unsupported(
                &t.id,
                "the condition is too long for the generated layout; split it into a rule",
            ));
        }
        s.push_str(&format!("            {arm}\n"));
        // Effects see the values from before the event.
        let mut assigns: Vec<(String, String, &str)> = Vec::new();
        for a in &t.effect {
            let f = c
                .fields
                .iter()
                .find(|f| f.attr.is_some_and(|x| x.id == a.target))
                .ok_or_else(|| unsupported(&t.id, format!("{} is not stored", a.target)))?;
            let attr = f.attr.unwrap();
            let (_, target_ty) = prim_type(view.model, &attr.r#type)
                .ok_or_else(|| unsupported(&t.id, "only values can be assigned"))?;
            let (mut value, ty) = rust::expr(&t.id, &a.value, &scope)?;
            // `x = x + y` is `x += y`, as clippy asks (`assign_op_pattern`).
            if let Expr::Binary { op, lhs, rhs } = &a.value
                && matches!(lhs.as_ref(), Expr::AttrRef { attr } if *attr == a.target)
                && let Some(sym) = match op {
                    qed_model::ir::BinaryOp::Add => Some("+="),
                    qed_model::ir::BinaryOp::Sub => Some("-="),
                    qed_model::ir::BinaryOp::Mul => Some("*="),
                    _ => None,
                }
                && !f.column.nullable
                && target_ty == ty
                && matches!(ty, Ty::Int | Ty::Decimal)
            {
                let (r, rt) = rust::expr(&t.id, rhs, &scope)?;
                if rt == ty {
                    assigns.push((format!("self.{} {sym} ", f.ident), r, ";"));
                    continue;
                }
            }
            if target_ty == Ty::Decimal && ty == Ty::Int {
                value = format!("Decimal::from({value})");
            }
            if ty == Ty::Text {
                value = match &a.value {
                    Expr::StringLit { .. } => format!("{value}.to_string()"),
                    _ => format!("{value}.clone()"),
                };
            }
            if f.column.nullable {
                value = format!("Some({value})");
            }
            assigns.push((format!("self.{} = ", f.ident), value, ";"));
        }
        for u in &t.updates {
            let f = c
                .fields
                .iter()
                .find(|f| {
                    f.attr.is_some_and(|x| x.id == u.target) && f.column.max_elements.is_some()
                })
                .ok_or_else(|| unsupported(&t.id, format!("{} is not a stored list", u.target)))?;
            let Some(x) = &u.value else {
                assigns.push((format!("self.{}.clear()", f.ident), String::new(), ";"));
                continue;
            };
            let (_, target_ty) = prim_type(view.model, &f.attr.unwrap().r#type)
                .ok_or_else(|| unsupported(&t.id, "only values can be added to a list"))?;
            let (mut value, ty) = rust::expr(&t.id, x, &scope)?;
            if target_ty == Ty::Decimal && ty == Ty::Int {
                value = format!("Decimal::from({value})");
            }
            if ty == Ty::Text {
                value = match x {
                    Expr::StringLit { .. } => format!("{value}.to_string()"),
                    _ => format!("{value}.clone()"),
                };
            }
            assigns.push((format!("self.{}.push(", f.ident), value, ");"));
        }
        // Effects read the values from before the event: with more than one,
        // every value is computed first.
        if assigns.len() == 1 {
            for (head, value, tail) in &assigns {
                s.push_str(&format!("                {head}{value}{tail}\n"));
            }
        } else {
            let mut names = Vec::new();
            for (i, (_, value, _)) in assigns.iter().enumerate() {
                if value.is_empty() {
                    names.push(String::new());
                } else {
                    s.push_str(&format!("                let value_{i} = {value};\n"));
                    names.push(format!("value_{i}"));
                }
            }
            for ((head, _, tail), name) in assigns.iter().zip(&names) {
                s.push_str(&format!("                {head}{name}{tail}\n"));
            }
        }
        s.push_str(&format!(
            "                self.{state} = {en}::{};\n                Ok(())\n            }}\n",
            state_name(&t.target)
        ));
        if t.guard.is_some() {
            match guarded_only.iter_mut().find(|(src, _)| *src == source) {
                Some((_, ts)) => ts.push(t),
                None => guarded_only.push((source.clone(), vec![t])),
            }
        } else {
            handled.insert(source.clone());
        }
    }
    for (source, ts) in &guarded_only {
        if handled.contains(source) {
            continue;
        }
        let mut conditions = Vec::new();
        for t in ts {
            if let Some(text) =
                qed_model::tuml::guard_condition(t).map_err(|x| unsupported(&t.id, x.message))?
            {
                conditions.push(text);
            }
        }
        let message = format!(
            "{} needs this condition, which does not hold: {}",
            e.name,
            conditions.join(" or ")
        );
        s.push_str(&layout::arm(
            12,
            &format!("{en}::{source}"),
            "refuse",
            &[rust::string(&ts[0].id), rust::string(&message)],
        ));
        handled.insert(source.clone());
    }
    if m.states.len() > handled.len() {
        s.push_str(&layout::arm(
            12,
            "state",
            "not_allowed",
            &[
                rust::string(&m.id),
                rust::string(&e.name),
                "state.as_str()".to_string(),
            ],
        ));
    }
    s.push_str("        }\n    }\n");
    Ok(s)
}

/// One rule of `violations`: `let holds = …; if !holds { … }`.
fn push_rule(
    s: &mut String,
    r: &Invariant,
    scope: &ClassScope<'_, '_>,
) -> Result<(), CartridgeError> {
    let (cond, _) = rust::expr(&r.id, &r.expr, scope)?;
    let text = qed_model::tuml::rule_condition(r).map_err(|e| unsupported(&r.id, e.message))?;
    let message = format!("rule \"{}\": {}", tuml_words(&r.name), text);
    let holds = format!("let holds = {cond};");
    let parts = top_level(&cond);
    // A quantifier over a list the handler loaded (step 28d): a method chain,
    // which rustfmt keeps on one line up to 60 characters, otherwise one
    // call per line.
    let chain = cond.split_once(".iter().").filter(|(root, rest)| {
        parts.len() == 1
            && !root.is_empty()
            && root.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
            && (rest.starts_with("all(") || rest.starts_with("any("))
    });
    if let Some((root, rest)) = chain.filter(|_| cond.len() > layout::CALL) {
        s.push_str(&format!(
            "        let holds = {root}\n            .iter()\n            .{rest};\n"
        ));
    } else if 8 + holds.len() <= layout::WIDTH {
        s.push_str(&format!("        {holds}\n"));
    } else if parts.len() > 1
        && 20 + parts[0].1.len() <= layout::WIDTH
        && parts[1..]
            .iter()
            .all(|(op, p)| 12 + op.len() + 1 + p.len() < layout::WIDTH)
    {
        // As rustfmt does: one operand of the `||` or `&&` per line.
        s.push_str(&format!("        let holds = {}\n", parts[0].1));
        let last = parts.len() - 1;
        for (i, (op, p)) in parts[1..].iter().enumerate() {
            let end = if i + 1 == last { ";" } else { "" };
            s.push_str(&format!("            {op} {p}{end}\n"));
        }
    } else {
        s.push_str(&format!("        let holds =\n            {cond};\n"));
    }
    s.push_str("        if !holds {\n");
    let call = layout::list(
        12,
        "violations.push(Violation::rule(",
        &[rust::string(&r.id), rust::string(&message)],
        "));",
        // The whole `Violation::rule(..)` is the argument of `push`.
        CALL - "Violation::rule()".len(),
    );
    s.push_str(&format!("            {call}\n        }}\n"));
    Ok(())
}
