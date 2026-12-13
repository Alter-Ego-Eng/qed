//! One module per class: registers, formal properties, queries and events.

use super::*;

impl<'a> Gen<'a> {
    pub(super) fn module(&self, c: &ClassGen<'_>) -> Result<String, CartridgeError> {
        let cls = c.b.class;
        let mut s = self.header_comment();
        s.push_str("//\n");
        s.push_str(&comment(
            &format!(
                "{}\nModel element `{}`.",
                cls.description
                    .clone()
                    .unwrap_or_else(|| format!("A {}.", cls.name)),
                cls.id
            ),
            "",
        ));

        // Ports
        let mut ports: Vec<(String, Option<String>)> = vec![
            ("input  logic clk".into(), None),
            (
                "input  logic rst".into(),
                Some("synchronous, active high: every value to its initial value".into()),
            ),
        ];
        if c.state.is_some() {
            ports.push((
                format!("input  {} ev", self.q(c.event_type.clone())),
                Some("the event of this cycle".into()),
            ));
            for e in &c.b.events {
                for p in e.params {
                    let range = p.range.as_ref().map_or(String::new(), |r| {
                        format!(", from {} to {}", words_num(r.min), words_num(r.max))
                    });
                    ports.push((
                        format!("input  {} {}", self.param_decl(p), c.param_port(e, p)),
                        Some(format!("{} of `{}`{range}", words(&p.name), words(&e.name))),
                    ));
                }
            }
        }
        for q in self.class_queries(c) {
            for p in &q.query.params {
                let range = p.range.as_ref().map_or(String::new(), |r| {
                    format!(", from {} to {}", words_num(r.min), words_num(r.max))
                });
                ports.push((
                    format!("input  {} {}", self.param_decl(p), query_port(q, &p.name)),
                    Some(format!(
                        "{} of the query `{}`{range}",
                        words(&p.name),
                        words(&q.query.name)
                    )),
                ));
            }
        }
        for r in &c.regs {
            let mut note = match &r.role {
                Role::Value => r
                    .attr
                    .description
                    .as_deref()
                    .map(|d| doc::lines(d).next().unwrap_or_default().to_string()),
                Role::Count { .. } => Some(format!("the number of the {}", words(&r.attr.name))),
                Role::Slot { position, .. } => Some(format!(
                    "position {position} of the {}, held when the count is above {position}",
                    words(&r.attr.name)
                )),
            };
            if let Kind::IntKind { range } = &r.kind {
                let text = format!("from {} to {}", words_num(range.min), words_num(range.max));
                note = Some(match note {
                    Some(n) if !n.is_empty() => format!("{n} ({text})"),
                    _ => text,
                });
            }
            ports.push((format!("output {} {}", r.decl, r.name), note));
        }
        if let Some((name, t)) = &c.state {
            ports.push((format!("output {} {name}", self.q(t.clone())), None));
        }
        for q in self.class_queries(c) {
            let n = capacity(c, q.list);
            ports.push((
                format!("output logic [{}:0] {}", n - 1, query_name(q)),
                Some(format!(
                    "query `{}`: bit i is set when position i of the {} is selected",
                    words(&q.query.name),
                    words(
                        c.b.values
                            .iter()
                            .find(|v| v.attr.id == q.list)
                            .map_or(q.list, |v| v.attr.name.as_str())
                    )
                )),
            ));
            if q.query.params.iter().any(|p| p.range.is_some()) {
                ports.push((
                    format!("output logic {}_out_of_range", query_name(q)),
                    Some(
                        "a parameter of the query is outside its range: nothing is selected".into(),
                    ),
                ));
            }
        }
        ports.push((
            format!("output {} status", self.q(self.status_type())),
            Some("the result of the last event".into()),
        ));
        s.push_str(&format!("module {} (\n", c.prefix));
        for (i, (decl, note)) in ports.iter().enumerate() {
            let sep = if i + 1 < ports.len() { "," } else { "" };
            match note {
                Some(n) => s.push_str(&format!("    {decl}{sep} // {n}\n")),
                None => s.push_str(&format!("    {decl}{sep}\n")),
            }
        }
        s.push_str(");\n");

        // Next values
        s.push_str("\n    // Next values: the result of this cycle's event.\n");
        for r in &c.regs {
            s.push_str(&format!("    {} {}_d;\n", r.decl, r.name));
        }
        if let Some((name, t)) = &c.state {
            s.push_str(&format!("    {} {name}_d;\n", self.q(t.clone())));
        }
        s.push_str(&format!(
            "    {} status_d;\n    logic accepted;\n    logic rules_ok;\n",
            self.q(self.status_type())
        ));
        if c.state.is_some() {
            s.push_str(&format!(
                "`ifdef FORMAL\n    // The transition taken in this cycle (0: none), for the covers.\n    logic [{}:0] f_transition;\n`endif\n",
                c.transition_bits() - 1
            ));
        }

        s.push_str("\n    always_comb begin\n");
        for r in &c.regs {
            s.push_str(&format!("        {0}_d = {0};\n", r.name));
        }
        if let Some((name, _)) = &c.state {
            s.push_str(&format!("        {name}_d = {name};\n"));
        }
        s.push_str("        status_d = status;\n        accepted = 1'b0;\n");
        if c.state.is_some() {
            s.push_str(&format!(
                "`ifdef FORMAL\n        f_transition = {}'d0;\n`endif\n",
                c.transition_bits()
            ));
            s.push_str(&self.events(c)?);
        }

        // Rules on the result
        s.push_str("        // The ranges and rules of the model must hold on the result.\n");
        s.push_str("        rules_ok = 1'b1;\n");
        for (check, _, note) in self.range_checks(c, "_d") {
            s.push_str(&format!(
                "        // {note}\n        rules_ok = rules_ok && {check};\n"
            ));
        }
        for (check, note) in self.rule_checks(c, "_d")? {
            s.push_str(&format!(
                "        // {note}\n        rules_ok = rules_ok && ({check});\n"
            ));
        }
        s.push_str("        if (accepted && !rules_ok) begin\n");
        for r in &c.regs {
            s.push_str(&format!("            {0}_d = {0};\n", r.name));
        }
        if let Some((name, _)) = &c.state {
            s.push_str(&format!("            {name}_d = {name};\n"));
        }
        s.push_str(&format!(
            "            status_d = {};\n        end\n    end\n",
            self.qs(Outcome::RuleBroken)
        ));

        s.push_str(&self.query_logic(c)?);

        // Registers
        s.push_str("\n    always_ff @(posedge clk) begin\n        if (rst) begin\n");
        for r in &c.regs {
            s.push_str(&format!(
                "            {} <= {};\n",
                r.name,
                self.initial(c, r)?
            ));
        }
        if let Some((name, _)) = &c.state {
            let m = c.b.machine.unwrap();
            s.push_str(&format!(
                "            {name} <= {};\n",
                self.qsl(c, &m.initial)
            ));
        }
        s.push_str(&format!(
            "            status <= {};\n        end else begin\n",
            self.qs(Outcome::Ok)
        ));
        for r in &c.regs {
            s.push_str(&format!("            {0} <= {0}_d;\n", r.name));
        }
        if let Some((name, _)) = &c.state {
            s.push_str(&format!("            {name} <= {name}_d;\n"));
        }
        s.push_str("            status <= status_d;\n        end\n    end\n");

        // Assertions
        let ranges = self.range_checks(c, "");
        let rules = self.rule_checks(c, "")?;
        s.push_str(&self.formal(c, &ranges, &rules)?);
        if !ranges.is_empty() || !rules.is_empty() {
            s.push_str(
                "`else\n`ifndef SYNTHESIS\n    // The ranges and rules hold in every cycle after reset (the gate proves\n    // it for the model; these check the design in simulation).\n",
            );
            for (check, name, note) in &ranges {
                s.push_str(&format!(
                    "    // {note}\n    {name}_in_range: assert property (@(posedge clk) disable iff (rst) {check});\n"
                ));
            }
            for ((check, note), inv) in rules.iter().zip(&cls.invariants) {
                s.push_str(&format!(
                    "    // {note}\n    rule_{}: assert property (@(posedge clk) disable iff (rst) ({check}));\n",
                    snake(&inv.name)
                ));
            }
            s.push_str("`endif\n");
        }
        s.push_str("`endif\n");
        s.push_str(&format!("\nendmodule : {}\n", c.prefix));
        Ok(s)
    }

    /// The formal section (`ifdef FORMAL`, read by Yosys for
    /// `scripts/check-formal.sh`): from reset, for every input sequence,
    /// the ranges, the rules and the encodings of enumerated registers hold
    /// (proved by k-induction), and every transition can happen and is kept.
    /// The casts that narrow a value to its register are checked where they
    /// are made, in the events.
    pub(super) fn formal(
        &self,
        c: &ClassGen<'_>,
        ranges: &[(String, String, String)],
        rules: &[(String, String)],
    ) -> Result<String, CartridgeError> {
        let mut s = String::from(
            "\n`ifdef FORMAL\n    // Formal verification (scripts/check-formal.sh): every run starts in\n    // reset, then any input may come in any cycle.\n    initial assume (rst);\n",
        );
        // Enumerated inputs hold one of their values (their ports are typed).
        let mut assumes = Vec::new();
        for e in &c.b.events {
            for p in e.params {
                if let qed_model::ir::TypeRef::EnumTypeRef { target } = &p.r#type {
                    if let Some(last) = self.last_literal(target) {
                        assumes.push(format!("{} <= {last}", c.param_port(e, p)));
                    }
                }
            }
        }
        let mut valid = Vec::new();
        for r in &c.regs {
            if let Kind::EnumKind { enumeration } = &r.kind {
                if let Some(last) = self.last_literal(enumeration) {
                    valid.push((format!("{} <= {last}", r.name), r.attr.id.clone()));
                }
            }
        }
        if let (Some((name, _)), Some(m)) = (&c.state, c.b.machine) {
            if !m.states.len().is_power_of_two() {
                let last = m.states.last().expect("a state machine has states");
                valid.push((format!("{name} <= {}", self.qsl(c, &last.id)), m.id.clone()));
            }
        }
        let statuses = &targets::systemverilog().statuses;
        if !statuses.len().is_power_of_two() {
            let last = statuses.last().expect("the target has statuses");
            valid.push((
                format!("status <= {}", self.q(self.status_named(&last.name))),
                "the status".to_string(),
            ));
        }
        s.push_str("    always_comb begin\n");
        for a in &assumes {
            s.push_str(&format!("        assume ({a});\n"));
        }
        s.push_str("        if (!rst) begin\n");
        for (check, _, note) in ranges {
            s.push_str(&format!("            assert ({check}); // {note}\n"));
        }
        for (check, note) in rules {
            s.push_str(&format!("            assert ({check}); // {note}\n"));
        }
        for (check, note) in &valid {
            s.push_str(&format!(
                "            assert ({check}); // {note}: a declared value\n"
            ));
        }
        s.push_str("        end\n    end\n");
        if c.state.is_some() {
            s.push_str(
                "    // Every transition can happen, and is kept (no rule undoes it).\n    always_comb begin\n        if (!rst && accepted && rules_ok) begin\n",
            );
            let bits = c.transition_bits();
            let mut k = 0;
            for e in &c.b.events {
                for t in &e.transitions {
                    k += 1;
                    s.push_str(&format!(
                        "            cover (f_transition == {bits}'d{k}); // {}\n",
                        t.id
                    ));
                }
            }
            s.push_str("        end\n    end\n");
            // Postconditions: when a transition is taken, the next values
            // (`_d`) and the registers (the values before the event) meet
            // its `afterwards …`. The gate proved it of the model.
            let mut posts = Vec::new();
            let mut k = 0;
            let procedures = self
                .machines
                .iter()
                .find(|m| m.class == c.b.class.id)
                .map_or(&[][..], |m| &m.procedures[..]);
            for (e, p) in c.b.events.iter().zip(procedures) {
                for b in &p.branches {
                    k += 1;
                    if let Some(post) = &b.afterwards {
                        let (text, _, _) = self.expr(c, Some(e), &b.transition, post, "_d")?;
                        posts.push(format!(
                            "            if (f_transition == {bits}'d{k}) assert ({text}); // {}: afterwards\n",
                            b.transition
                        ));
                    }
                }
            }
            if !posts.is_empty() {
                s.push_str(
                    "    // Postconditions of transitions, on the values they leave.\n    always_comb begin\n        if (!rst && accepted && rules_ok) begin\n",
                );
                s.push_str(&posts.concat());
                s.push_str("        end\n    end\n");
            }
        }
        Ok(s)
    }

    /// The last value of an enumeration, qualified, when the type's width
    /// also holds undeclared values.
    pub(super) fn last_literal(&self, enumeration: &str) -> Option<String> {
        let e = self.model.enums.iter().find(|e| e.id == enumeration)?;
        if e.literals.len().is_power_of_two() {
            return None;
        }
        let last = e.literals.last()?;
        Some(self.q(self.enum_literal(&last.id)?))
    }

    pub(super) fn initial(&self, c: &ClassGen<'_>, r: &Reg<'_>) -> Result<String, CartridgeError> {
        let id = &r.attr.id;
        let _ = c;
        // A list starts empty; its positions hold nothing until added.
        if r.role != Role::Value {
            return Ok(match &r.kind {
                Kind::IntKind { .. } => lit_w(0, r.width, r.signed),
                Kind::BoolKind => "1'b0".to_string(),
                Kind::EnumKind { enumeration } => self
                    .model
                    .enums
                    .iter()
                    .find(|e| e.id == *enumeration)
                    .and_then(|e| e.literals.first())
                    .and_then(|l| self.enum_literal(&l.id))
                    .map(|l| self.q(l))
                    .ok_or_else(|| unsupported(id, "an enumeration without values"))?,
            });
        }
        let Some(initial) = r.initial else {
            return Err(unsupported(&r.attr.id, "a value without an initial value"));
        };
        Ok(match (initial, &r.kind) {
            (Expr::IntLit { value }, Kind::IntKind { .. }) => lit_w(*value, r.width, r.signed),
            (Expr::BoolLit { value }, Kind::BoolKind) => {
                if *value { "1'b1" } else { "1'b0" }.to_string()
            }
            (Expr::EnumLit { literal }, Kind::EnumKind { .. }) => self
                .enum_literal(literal)
                .map(|l| self.q(l))
                .ok_or_else(|| unsupported(id, "the initial value is not a known literal"))?,
            _ => return Err(unsupported(id, "the initial value does not match the type")),
        })
    }

    /// The declaration of a parameter's input port.
    pub(super) fn param_decl(&self, p: &Parameter) -> String {
        match &p.r#type {
            qed_model::ir::TypeRef::EnumTypeRef { target } => self.q(self.enum_type(target)),
            qed_model::ir::TypeRef::PrimTypeRef {
                prim: qed_model::ir::PrimType::Bool,
            } => "logic".to_string(),
            _ => "logic signed [31:0]".to_string(),
        }
    }

    /// The queries of a class's lists.
    pub(super) fn class_queries<'q>(
        &'q self,
        c: &ClassGen<'_>,
    ) -> impl Iterator<Item = &'q BoundedQuery<'a>> {
        let id = c.b.class.id.clone();
        self.queries.iter().filter(move |q| q.class == id)
    }

    /// Queries, answered from the registers in the same cycle: for each
    /// position of the list, whether it is held and meets the condition
    /// (`model/targets/systemverilog.tuml` unrolls lists).
    pub(super) fn query_logic(&self, c: &ClassGen<'_>) -> Result<String, CartridgeError> {
        let mut s = String::new();
        let caps = rewrite::capacities(self.model);
        for q in self.class_queries(c) {
            let name = query_name(q);
            s.push_str(&format!(
                "\n    // Query `{}` ({}).\n    always_comb begin\n",
                words(&q.query.name),
                q.query.id
            ));
            *self.names.borrow_mut() = q
                .query
                .params
                .iter()
                .zip(&q.kinds)
                .map(|(p, k)| (p.name.clone(), query_port(q, &p.name), ty(k)))
                .collect();
            let mut checks = Vec::new();
            for p in &q.query.params {
                let Some(r) = &p.range else { continue };
                let port = query_port(q, &p.name);
                if r.min > INT32_MIN {
                    checks.push(format!("({port} < {})", lit32(r.min).0));
                }
                if r.max < INT32_MAX {
                    checks.push(format!("({port} > {})", lit32(r.max).0));
                }
            }
            let guard = if checks.is_empty() {
                String::new()
            } else {
                s.push_str(&format!(
                    "        {name}_out_of_range = {};\n",
                    checks.join(" || ")
                ));
                format!("!{name}_out_of_range && ")
            };
            let condition = q.query.condition.as_ref().map(lower);
            let selected = rewrite::selection(
                &caps,
                q.list,
                q.query.element.as_deref().unwrap_or_default(),
                condition.as_ref(),
            );
            for (i, v) in selected.iter().enumerate() {
                let printed = self.expr(c, None, &q.query.id, v, "");
                let (text, t, _) = match printed {
                    Ok(x) => x,
                    Err(e) => {
                        self.names.borrow_mut().clear();
                        return Err(e);
                    }
                };
                if t != Ty::Bool {
                    self.names.borrow_mut().clear();
                    return Err(unsupported(&q.query.id, "a condition is true or false"));
                }
                s.push_str(&format!("        {name}[{i}] = {guard}({text});\n"));
            }
            self.names.borrow_mut().clear();
            s.push_str("    end\n");
        }
        Ok(s)
    }

    /// `<register>_d = <value>;`, with, for an integer narrowed to its
    /// register, the formal check that the cast loses nothing (the gate
    /// proved the value fits).
    pub(super) fn assign(
        &self,
        c: &ClassGen<'_>,
        e: &Event<'_>,
        id: &str,
        r: &Reg<'_>,
        v: &Value,
        indent: &str,
    ) -> Result<String, CartridgeError> {
        if let (Value::Constant { value }, Kind::IntKind { .. }) = (v, &r.kind) {
            return Ok(format!(
                "{indent}{}_d = {};\n",
                r.name,
                lit_w(*value, r.width, r.signed)
            ));
        }
        let (text, vt, _) = self.expr(c, Some(e), id, v, "")?;
        if vt != ty(&r.kind) {
            return Err(unsupported(
                id,
                "the value does not have the attribute's type",
            ));
        }
        if vt != Ty::Int {
            return Ok(format!("{indent}{}_d = {text};\n", r.name));
        }
        Ok(format!(
            "{indent}{}_d = {}'({text});\n`ifdef FORMAL\n{indent}if (!rst) assert ({} == ({text})); // the value fits {}\n`endif\n",
            r.name,
            r.width,
            read_reg(r, "_d").0,
            r.name
        ))
    }

    /// The `case` over the events of this cycle.
    pub(super) fn events(&self, c: &ClassGen<'_>) -> Result<String, CartridgeError> {
        let m = c.b.machine.unwrap();
        let state = &c.state.as_ref().unwrap().0;
        let mut s = String::from("        case (ev)\n");
        let bits = c.transition_bits();
        let mut k = 0;
        let procedures = self
            .machines
            .iter()
            .find(|m| m.class == c.b.class.id)
            .map_or(&[][..], |m| &m.procedures[..]);
        for (e, p) in c.b.events.iter().zip(procedures) {
            s.push_str(&format!("            {}: begin\n", self.qel(c, Some(e))));
            let mut first = true;
            let mut open = |s: &mut String, cond: &str| {
                s.push_str(&format!(
                    "                {}if ({cond}) begin\n",
                    if first { "" } else { "end else " }
                ));
                first = false;
            };
            let mut range_checks = Vec::new();
            for (param, a) in e.params.iter().zip(&p.arguments) {
                let Some(r) = &a.range else { continue };
                let port = c.param_port(e, param);
                if r.min > INT32_MIN {
                    range_checks.push(format!("({port} < {})", lit32(r.min).0));
                }
                if r.max < INT32_MAX {
                    range_checks.push(format!("({port} > {})", lit32(r.max).0));
                }
            }
            if !range_checks.is_empty() {
                open(&mut s, &range_checks.join(" || "));
                s.push_str(&format!(
                    "                    status_d = {};\n",
                    self.qs(Outcome::OutOfRange)
                ));
            }
            for b in &p.branches {
                let id = &b.transition;
                if !b.updates.is_empty() {
                    return Err(unsupported(
                        id,
                        "a list changed without being unrolled (`model/targets/systemverilog.tuml` unrolls lists)",
                    ));
                }
                if !b.calls.is_empty() {
                    return Err(unsupported(
                        id,
                        "operations are not supported on hardware targets yet",
                    ));
                }
                let in_source = format!("({state} == {})", self.qsl(c, &b.source));
                let cond = match (&b.condition, b.guarded) {
                    (Some(g), true) => {
                        let (text, gt, _) = self.expr(c, Some(e), id, g, "")?;
                        if gt != Ty::Bool {
                            return Err(unsupported(id, "a condition is true or false"));
                        }
                        format!("{in_source} && ({text})")
                    }
                    _ => in_source,
                };
                open(&mut s, &cond);
                s.push_str(&format!("                    // {id}\n"));
                for a in &b.writes {
                    let r = c.reg(&Role::Value, &a.attribute, id)?;
                    s.push_str(&self.assign(c, e, id, r, &a.value, "                    ")?);
                }
                // Lists, unrolled: positions, then the count.
                for st in &b.stores {
                    let role = match st.position {
                        Some(position) => Role::Slot {
                            list: st.list.clone(),
                            position,
                        },
                        None => Role::Count {
                            list: st.list.clone(),
                        },
                    };
                    let r = c.reg(&role, &st.list, id)?;
                    match &st.when {
                        None => s.push_str(&self.assign(
                            c,
                            e,
                            id,
                            r,
                            &st.value,
                            "                    ",
                        )?),
                        Some(w) => {
                            let (text, wt, _) = self.expr(c, Some(e), id, w, "")?;
                            if wt != Ty::Bool {
                                return Err(unsupported(id, "a condition is true or false"));
                            }
                            s.push_str(&format!("                    if ({text}) begin\n"));
                            s.push_str(&self.assign(
                                c,
                                e,
                                id,
                                r,
                                &st.value,
                                "                        ",
                            )?);
                            s.push_str("                    end\n");
                        }
                    }
                }
                k += 1;
                s.push_str(&format!(
                    "                    {state}_d = {};\n                    status_d = {};\n                    accepted = 1'b1;\n`ifdef FORMAL\n                    f_transition = {bits}'d{k};\n`endif\n",
                    self.qsl(c, &b.target),
                    self.qs(Outcome::Ok)
                ));
            }
            for source in &p.refused {
                open(&mut s, &format!("{state} == {}", self.qsl(c, source)));
                s.push_str(&format!(
                    "                    // {} in {}: no condition holds\n                    status_d = {};\n",
                    words(&e.name),
                    c.b.state_name(source),
                    self.qs(Outcome::Refused)
                ));
            }
            s.push_str(&format!(
                "                end else begin\n                    // {}: {} is not allowed in this state\n                    status_d = {};\n                end\n            end\n",
                m.id,
                words(&e.name),
                self.qs(Outcome::NotAllowed)
            ));
        }
        s.push_str("            default: begin\n                // No event: nothing changes.\n            end\n        endcase\n");
        Ok(s)
    }
}
