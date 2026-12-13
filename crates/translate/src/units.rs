//! Lifting the units of a C or Python file: the typing of its names and the
//! walk over its functions that yields classes, states and transitions.

use super::*;

/// A kind, and the evidence for it (and for its range) when it is an
/// assumption.
pub(super) type Typed = (Kind, Option<String>);

/// What a front end knows of its language: its name, and the kind of each
/// field and parameter with the evidence for its range.
pub(super) struct Typing<'a> {
    pub(super) language: &'static str,
    pub(super) step: &'static str,
    pub(super) field: &'a dyn Fn(&str, &c::Field) -> Result<Typed>,
    pub(super) param: &'a dyn Fn(&str, &Func, &c::Param) -> Result<Typed>,
}

/// The back end shared by the front ends: the object, its state machine,
/// the paths of each event, the split of reused fields, and the model.
pub(super) fn lift_units(
    units: &[(String, Unit)],
    source: String,
    header: String,
    ty: &Typing<'_>,
) -> Result<Lifted> {
    let lang = ty.language;
    let enums: Vec<(&str, &c::Enum)> = units
        .iter()
        .flat_map(|(f, u)| u.enums.iter().map(move |e| (f.as_str(), e)))
        .collect();
    let enum_of = |ty: &str| enums.iter().find(|(_, e)| e.names.iter().any(|n| n == ty));
    // The object: a structure with a field of an enumeration type, the
    // state; first one that a function switches on, else the first.
    let candidates: Vec<(&str, &c::Struct, c::Field)> = units
        .iter()
        .flat_map(|(f, u)| u.structs.iter().map(move |s| (f.as_str(), s)))
        .flat_map(|(f, s)| {
            s.fields
                .iter()
                .filter(|x| enum_of(&x.ty).is_some())
                .map(move |x| (f, s, x.clone()))
        })
        .collect();
    let switched = |s: &c::Struct, field: &str| {
        units.iter().flat_map(|(_, u)| &u.funcs).any(|f| {
            f.params
                .first()
                .is_some_and(|p| p.pointer && s.names.contains(&p.ty))
                && f.body
                    .iter()
                    .any(|st| matches!(st, St::Switch(Ex::Field(x), ..) if x == field))
        })
    };
    let (sfile, st, state_field) = candidates
        .iter()
        .find(|(_, s, x)| switched(s, &x.name))
        .or(candidates.first())
        .cloned()
        .ok_or_else(|| Refusal {
            file: source.clone(),
            line: 1,
            message: "no structure has a field of an enumeration type: the switch-on-state idiom needs one, the state".into(),
        })?;
    let (_, state_enum) = enum_of(&state_field.ty).expect("found above");
    let structure = st
        .names
        .iter()
        .find(|n| !n.starts_with("struct "))
        .or(st.names.first())
        .cloned()
        .unwrap_or_default();
    let class_words = words(
        structure
            .trim_start_matches("struct ")
            .trim_end_matches("_t")
            .trim_end_matches("_s"),
    );
    let class = upper(&class_words);
    if class.is_empty() {
        return Err(Refusal {
            file: sfile.into(),
            line: st.line,
            message: "the structure has no name a model can use".into(),
        });
    }
    let refuse_at = |file: &str, line: u32, m: String| Refusal {
        file: file.into(),
        line,
        message: m,
    };
    let mut fields: Vec<(String, Vec<String>, _)> = Vec::new();
    // Names that leave out words reserved in models, as choices.
    let mut renames: Vec<String> = Vec::new();
    let mut evidence: Vec<Option<String>> = Vec::new();
    let mut unlifted: Vec<(String, String)> = Vec::new();
    for f in &st.fields {
        if f.name == state_field.name {
            continue;
        }
        // A field whose type is not lifted stays outside the model; an
        // event that uses it is refused with the reason.
        let (kind, why) = match (ty.field)(sfile, f) {
            Ok(x) => x,
            Err(e) => {
                unlifted.push((f.name.clone(), e.message));
                continue;
            }
        };
        let w = name_words(&f.name).map_err(|m| refuse_at(sfile, f.line, m))?;
        if let Some(note) = renamed("the field", &f.name, &w) {
            if let Some(other) = fields.iter().find(|x| x.1 == w) {
                return Err(refuse_at(
                    sfile,
                    f.line,
                    format!(
                        "{note}, the name of the field {}: rename one in the source",
                        other.0
                    ),
                ));
            }
            renames.push(note);
        }
        fields.push((f.name.clone(), w, kind));
        evidence.push(why);
    }
    let constants: Vec<&str> = state_enum.constants.iter().map(String::as_str).collect();
    let prefix = common_prefix(&constants);
    let mut states = Vec::new();
    for k in &constants {
        let name = upper(&words(&k[prefix.len()..]));
        if name.is_empty() || name.starts_with(|c: char| c.is_ascii_digit()) {
            return Err(refuse_at(
                sfile,
                state_enum.line,
                format!("the constant {k} gives no state name"),
            ));
        }
        states.push(((*k).to_string(), name));
    }
    // The functions of the object.
    let pointer_to = |p: &c::Param| p.pointer && st.names.contains(&p.ty);
    let funcs: Vec<(&str, &Func)> = units
        .iter()
        .flat_map(|(f, u)| u.funcs.iter().map(move |x| (f.as_str(), x)))
        .filter(|(_, f)| f.params.first().is_some_and(pointer_to))
        .collect();
    // A function of the object that is not read refuses the lift; the
    // others, and the fields that are not plain values, stay outside.
    // The starting function must be read: the model starts where it does.
    if let Some((file, f)) = funcs
        .iter()
        .find(|(_, f)| f.error.is_some() && (f.name.ends_with("init") || f.name == "__init__"))
    {
        let e = f.error.as_ref().expect("found");
        return Err(refuse_at(
            file,
            e.line,
            format!("{}: {}", f.name, e.message),
        ));
    }
    let unread: Vec<(String, Refusal)> = funcs
        .iter()
        .filter_map(|(file, f)| {
            f.error
                .as_ref()
                .map(|e| (f.name.clone(), refuse_at(file, e.line, e.message.clone())))
        })
        .collect();
    let funcs: Vec<(&str, &Func)> = funcs
        .into_iter()
        .filter(|(_, f)| f.error.is_none())
        .collect();
    let mut outside: Vec<String> = st
        .skipped
        .iter()
        .map(|x| {
            format!(
                "the field {} of {} (not a plain value: an array, a pointer, a bit field or a nested type)",
                x.name, structure
            )
        })
        .collect();
    for (name, why) in &unlifted {
        outside.push(format!("the field {name} ({why})"));
    }
    for (_, u) in units {
        for f in &u.funcs {
            if !f.params.first().is_some_and(pointer_to) {
                outside.push(format!("the function {}", f.name));
            }
        }
    }
    let names: Vec<&str> = funcs.iter().map(|(_, f)| f.name.as_str()).collect();
    let fprefix = common_prefix(&names);
    // The starting function; without one the object starts zeroed, as
    // static storage does, in the state whose constant is 0.
    let zero = Func {
        ret: "void".into(),
        name: String::new(),
        params: Vec::new(),
        body: state_enum
            .constants
            .iter()
            .zip(&state_enum.values)
            .find(|(_, v)| **v == Some(0))
            .map(|(k, _)| {
                vec![St::Assign(
                    state_field.name.clone(),
                    Ex::Name(k.clone()),
                    st.line,
                )]
            })
            .unwrap_or_default(),
        line: st.line,
        error: None,
        calls: Vec::new(),
    };
    let (ifile, init) = match funcs
        .iter()
        .find(|(_, f)| f.name.ends_with("init") || f.name == "__init__")
        .copied()
    {
        Some(x) => x,
        None if !zero.body.is_empty() => (sfile, &zero),
        None => {
            return Err(Refusal {
                file: source.clone(),
                line: 1,
                message: format!(
                    "no function starts an object (one taking a {structure} * whose name ends in init), and no state constant is 0 for an object that starts zeroed"
                ),
            });
        }
    };
    let zeroed = init.name.is_empty();
    let started_by = if zeroed {
        "no function of the C starts the object".to_string()
    } else {
        format!("{} does not set it", init.name)
    };
    // Initial values.
    let mut initial_state = None;
    let mut initial: Vec<(String, Ex)> = Vec::new();
    for s in &init.body {
        match s {
            St::Assign(f, e, line) if *f == state_field.name => match e {
                Ex::Name(c) if states.iter().any(|x| &x.0 == c) => initial_state = Some(c.clone()),
                _ => return Err(refuse_at(ifile, *line, "the starting function sets the state to something other than one of its constants".into())),
            },
            // Fields outside the model start as the code says.
            St::Assign(f, _, _) if !fields.iter().any(|x| &x.0 == f) => {}
            St::Assign(f, e @ (Ex::Num(_) | Ex::Bool(_)), _) => {
                initial.retain(|(g, _)| g != f);
                initial.push((f.clone(), e.clone()));
            }
            St::Assign(_, _, line) => {
                return Err(refuse_at(ifile, *line, "the starting function sets a field to something other than a constant".into()));
            }
            St::If(.., line)
            | St::Return(_, line)
            | St::Break(line)
            | St::Raise(line)
            | St::Switch(.., line) => {
                return Err(refuse_at(ifile, *line, "the starting function does more than set fields to constants".into()));
            }
        }
    }
    let initial_state = initial_state.ok_or_else(|| {
        refuse_at(
            ifile,
            init.line,
            format!("{} does not set the state", init.name),
        )
    })?;
    let mut assumptions = Vec::new();
    if zeroed {
        let k = states
            .iter()
            .find(|s| s.0 == initial_state)
            .map_or("", |s| s.1.as_str());
        assumptions.push(Assumption {
            element: class.clone(),
            says: format!("starts in {k}"),
            evidence: format!(
                "no function of the C starts the object: it starts zeroed (as static storage does), and {initial_state} is the state constant of value 0"
            ),
        });
    }
    let mut text = format!(
        "Model {class}, version 1.\n> Lifted from {source} by `qed translate` (step {}). Ranges and initial\n> values the {lang} leaves open are assumptions, marked as such below.\n\nA {class} has{}\n",
        ty.step,
        // Known by its states alone when no other field is lifted.
        if fields.is_empty() {
            " no attributes."
        } else {
            ":"
        }
    );
    // What each field is: its type, initial value, and the evidence for
    // them. Written after the split (below), once per meaning.
    let mut facts: Vec<FieldFacts> = Vec::new();
    for (i, (cname, _, kind)) in fields.iter().enumerate() {
        let set = initial
            .iter()
            .find(|(g, _)| g == cname)
            .map(|(_, e)| e.clone());
        let (ty, init_text, range) = match kind {
            Kind::Bool => {
                let v = match &set {
                    Some(Ex::Bool(b)) => *b,
                    Some(Ex::Num(n)) => *n != 0,
                    _ => false,
                };
                ("boolean".to_string(), v.to_string(), evidence[i].clone())
            }
            Kind::Int(a, b) => {
                let v = match &set {
                    Some(Ex::Num(n)) => *n,
                    _ => 0,
                };
                (
                    format!("integer from {} to {b}", number(*a)),
                    number(v),
                    evidence[i].clone(),
                )
            }
        };
        facts.push(FieldFacts {
            ty,
            init_text,
            range,
            unset: set.is_none(),
        });
    }
    // What event functions return, as most of them do (bool on a tie):
    // the others are set aside, as one binding shows every outcome alike.
    let mut results: Option<Results> = {
        let (mut truth, mut nothing) = (0, 0);
        for (file, f) in &funcs {
            match results_of(f, file) {
                Ok(Results::Truth) if f.name != init.name => truth += 1,
                Ok(Results::Nothing) if f.name != init.name => nothing += 1,
                _ => {}
            }
        }
        match (truth, nothing) {
            (0, 0) => None,
            (t, n) if t >= n => Some(Results::Truth),
            _ => Some(Results::Nothing),
        }
    };
    let mut events: Vec<EventBinding> = Vec::new();
    // Per event: its context (parameters), words, and `with ...` text.
    let mut evs: Vec<(Ctx, Vec<String>, String)> = Vec::new();
    let mut moves: Vec<Move> = Vec::new();
    let mut choices: Vec<String> = renames;
    // Event functions set aside, with why.
    let mut set_aside: Vec<(String, Refusal)> = unread;
    for (file, f) in &funcs {
        if f.name == init.name {
            continue;
        }
        // An event the lift cannot read stays outside the model, with
        // why; what it began to add is taken back.
        let marks = (
            results.clone(),
            events.len(),
            evs.len(),
            moves.len(),
            choices.len(),
            assumptions.len(),
        );
        let attempt = (|| -> Result<()> {
            let r = results_of(f, file)?;
            if results.as_ref().is_some_and(|x| *x != r) {
                return Err(refuse_at(
                    file,
                    f.line,
                    format!(
                        "it returns {}, and most event functions {}: one binding shows the outcome of every event alike",
                        if r == Results::Truth {
                            "bool"
                        } else {
                            "nothing"
                        },
                        if r == Results::Truth {
                            "return nothing"
                        } else {
                            "return bool"
                        }
                    ),
                ));
            }
            results = Some(r.clone());
            let ev_words =
                name_words(&f.name[fprefix.len()..]).map_err(|m| refuse_at(file, f.line, m))?;
            if let Some(note) = renamed("the event function", &f.name[fprefix.len()..], &ev_words) {
                if let Some(other) = evs.iter().position(|e| e.1 == ev_words) {
                    return Err(refuse_at(
                        file,
                        f.line,
                        format!(
                            "{note}, the name of the event of {}: rename one in the source",
                            events[other].function
                        ),
                    ));
                }
                choices.push(note);
            }
            let mut params = Vec::new();
            let mut whys = Vec::new();
            for p in &f.params[1..] {
                let (kind, why) = (ty.param)(file, f, p)?;
                whys.push(why);
                let mut w = name_words(&p.name).map_err(|m| refuse_at(file, f.line, m))?;
                if let Some(note) = renamed(&format!("the parameter of {}", f.name), &p.name, &w) {
                    choices.push(note);
                }
                if fields.iter().any(|x| x.1 == w) {
                    // `self.level = level`: the model names the parameter
                    // `new level`, and the report says so.
                    let mut n = vec!["new".to_string()];
                    n.extend(w.iter().cloned());
                    if fields.iter().any(|x| x.1 == n) {
                        return Err(refuse_at(
                            file,
                            f.line,
                            format!("the parameter {} has the name of a field", p.name),
                        ));
                    }
                    choices.push(format!(
                        "the parameter `{}` of `{}` is named `{}` in the model: a field has its name",
                        p.name,
                        f.name,
                        n.join(" ")
                    ));
                    w = n;
                }
                params.push((p.name.clone(), w, kind));
            }
            let ctx = Ctx {
                file: (*file).to_string(),
                fields: fields.clone(),
                state_field: state_field.name.clone(),
                states: states.clone(),
                params: params.clone(),
                unlifted: unlifted.clone(),
            };
            let with = if params.is_empty() {
                String::new()
            } else {
                let mut ps = Vec::new();
                for ((_, w, k), why) in params.iter().zip(&whys) {
                    let ty = match k {
                        Kind::Bool => {
                            if let Some(why) = why {
                                assumptions.push(Assumption {
                                    element: format!("{class}.{}.{}", camel(&ev_words), camel(w)),
                                    says: "boolean".into(),
                                    evidence: why.clone(),
                                });
                            }
                            "boolean".to_string()
                        }
                        Kind::Int(a, b) => {
                            if let Some(why) = why {
                                assumptions.push(Assumption {
                                    element: format!("{class}.{}.{}", camel(&ev_words), camel(w)),
                                    says: format!("from {a} to {b}"),
                                    evidence: why.clone(),
                                });
                            }
                            format!("integer from {} to {b}", number(*a))
                        }
                    };
                    ps.push(format!("{} ({ty})", w.join(" ")));
                }
                format!(" with {}", ps.join(" and "))
            };
            // The body: a switch on the state, then what a `break` returns.
            let (groups, tail) = match f.body.split_first() {
                Some((St::Switch(Ex::Field(s), groups, _), tail)) if *s == state_field.name => {
                    (groups, tail)
                }
                _ => {
                    return ctx.refuse(
                        f.line,
                        format!(
                            "{} is not a switch on the state: only that idiom is lifted yet",
                            f.name
                        ),
                    );
                }
            };
            let after = match tail {
                [] => None,
                [St::Return(e, _)] => e.clone(),
                [s, ..] => {
                    let line = match s {
                        St::Assign(_, _, l)
                        | St::If(.., l)
                        | St::Return(_, l)
                        | St::Break(l)
                        | St::Raise(l)
                        | St::Switch(.., l) => *l,
                    };
                    return ctx.refuse(line, "statements after the switch other than one return");
                }
            };
            let listed: BTreeSet<&str> = groups
                .iter()
                .flat_map(|(ls, _)| ls.iter().flatten().map(String::as_str))
                .collect();
            let ev = evs.len();
            for (gi, (labels, body)) in groups.iter().enumerate() {
                let mut sources = Vec::new();
                for l in labels {
                    match l {
                        Some(c) => match states.iter().find(|s| &s.0 == c) {
                            Some(s) => sources.push(s.clone()),
                            None => return ctx.refuse(f.line, format!("case {c} is not a state")),
                        },
                        None => sources.extend(
                            states
                                .iter()
                                .filter(|s| !listed.contains(s.0.as_str()))
                                .cloned(),
                        ),
                    }
                }
                let mut paths = Vec::new();
                run(
                    &ctx,
                    &[body.as_slice()],
                    Path {
                        line: f.line,
                        ..Path::default()
                    },
                    &mut paths,
                )?;
                for p in paths {
                    let raised = matches!(p.end, Some(End::Raise));
                    let end = match p.end.clone().expect("ended") {
                        End::Raise => None,
                        End::Return(e) => e,
                        End::Break => after.clone(),
                        End::FellOff if gi + 1 == groups.len() => after.clone(),
                        End::FellOff => {
                            return ctx.refuse(
                                p.line,
                                "a case falls through to the next one: not lifted yet",
                            );
                        }
                    };
                    let took = !raised && taken(&ctx, &end, &r, p.line)?;
                    let changes = !p.effects.is_empty() || p.target.is_some();
                    if !took {
                        if changes && raised {
                            return ctx.refuse(p.line, "a path changes the object, then raises: the model keeps an event's changes exactly when it is taken");
                        }
                        if changes {
                            return ctx.refuse(p.line, "a path changes the object and returns false: the model keeps an event's changes exactly when it is taken");
                        }
                        continue;
                    }
                    if r == Results::Nothing && !changes {
                        continue;
                    }
                    for (sc, sn) in &sources {
                        let target = p.target.as_ref().unwrap_or(sc);
                        let tn = states
                            .iter()
                            .find(|s| &s.0 == target)
                            .expect("a state")
                            .1
                            .clone();
                        // A transition is known by its source, target and event:
                        // paths between the same states are one transition,
                        // taken when any of their conditions holds, if they do
                        // the same.
                        let same = |a: &[(String, Ex, u32)], b: &[(String, Ex, u32)]| {
                            a.len() == b.len()
                                && a.iter().zip(b).all(|(x, y)| x.0 == y.0 && x.1 == y.1)
                        };
                        match moves
                            .iter_mut()
                            .find(|m| m.event == ev && m.source == *sn && m.target == tn)
                        {
                            Some(m) if same(&m.effects, &p.effects) => {
                                m.guards.push(p.conds.clone())
                            }
                            Some(m) => {
                                // Where the two paths part: the first condition
                                // one meets and the other does not.
                                let parts = m.guards[0]
                                    .iter()
                                    .zip(&p.conds)
                                    .find(|(a, b)| a.2 != b.2 || a.1 != b.1)
                                    .map_or(p.line, |(a, _)| a.2);
                                return ctx.refuse(parts, format!(
                                    "the paths from {sn} to {tn} that part here do different things: a transition's effects cannot depend on a condition in a model yet; give each path its own target state"
                                ));
                            }
                            None => moves.push(Move {
                                event: ev,
                                source: sn.clone(),
                                target: tn,
                                guards: vec![p.conds.clone()],
                                effects: p.effects.clone(),
                            }),
                        }
                    }
                }
            }
            for (callee, line) in &f.calls {
                assumptions.push(Assumption {
                    element: format!("{class}.{}", camel(&ev_words)),
                    says: format!("calling {callee} does not change the {class}"),
                    evidence: format!(
                        "{source}:{line}: a call whose value is not used, on something other than self and not given self"
                    ),
                });
            }
            evs.push((ctx, ev_words.clone(), with));
            events.push(EventBinding {
                event: camel(&ev_words),
                function: f.name.clone(),
                parameters: f.params[1..].iter().map(|p| p.ty.clone()).collect(),
            });
            Ok(())
        })();
        if let Err(e) = attempt {
            results = marks.0;
            events.truncate(marks.1);
            evs.truncate(marks.2);
            moves.truncate(marks.3);
            choices.truncate(marks.4);
            assumptions.truncate(marks.5);
            set_aside.push((f.name.clone(), e));
        }
    }
    if moves.is_empty() {
        // Without transitions, why each event was set aside is the
        // refusal, the first one first.
        let named = |(name, e): &(String, Refusal)| {
            if e.message.contains(name.as_str()) {
                e.message.clone()
            } else {
                format!("{name}: {}", e.message)
            }
        };
        let others: Vec<String> = set_aside
            .iter()
            .skip(1)
            .map(|x| format!("{} (line {})", named(x), x.1.line))
            .collect();
        return Err(match set_aside.first() {
            Some(first) => Refusal {
                message: if others.is_empty() {
                    named(first)
                } else {
                    format!("{} (also set aside: {})", named(first), others.join("; "))
                },
                ..first.1.clone()
            },
            None if evs.is_empty() => Refusal {
                file: source.clone(),
                line: 1,
                message: if ty.language == "Python" {
                    format!(
                        "no event: {structure} has no public method besides __init__ (methods whose names start with _ and decorated ones stay outside)"
                    )
                } else {
                    format!(
                        "no event function: no function other than the starting one takes a {structure} * first and switches on its {}",
                        state_field.name
                    )
                },
            },
            None => Refusal {
                file: source.clone(),
                line: 1,
                message: "no transition was found".into(),
            },
        });
    }
    // States no transition read reaches from the initial one stay outside
    // the model: the tests drive the events read from the start, so the
    // code is never in them there (their transitions go too).
    {
        let initial_name = &states
            .iter()
            .find(|s| s.0 == initial_state)
            .expect("a state")
            .1;
        let mut reached: Vec<String> = vec![initial_name.clone()];
        loop {
            let more: Vec<String> = moves
                .iter()
                .filter(|m| reached.contains(&m.source) && !reached.contains(&m.target))
                .map(|m| m.target.clone())
                .collect();
            if more.is_empty() {
                break;
            }
            for t in more {
                if !reached.contains(&t) {
                    reached.push(t);
                }
            }
        }
        let why = if set_aside.is_empty() {
            "no transition reaches it".to_string()
        } else {
            "no transition read reaches it (an event set aside may)".to_string()
        };
        for (c, n) in states.iter().filter(|s| !reached.contains(&s.1)) {
            outside.push(format!("the state {n} ({c}): {why}"));
        }
        states.retain(|s| reached.contains(&s.1));
        moves.retain(|m| reached.contains(&m.source));
    }
    let states_line = states
        .iter()
        .map(|(c, n)| {
            if *c == initial_state {
                format!("{n} (initial)")
            } else {
                n.clone()
            }
        })
        .collect::<Vec<_>>()
        .join(", ");
    // Fields the C reuses for unrelated meanings become one attribute per
    // meaning (step 20c).
    let state_names: Vec<String> = states.iter().map(|s| s.1.clone()).collect();
    let initial_name = states
        .iter()
        .find(|s| s.0 == initial_state)
        .expect("a state")
        .1
        .clone();
    let field_names: Vec<String> = fields.iter().map(|f| f.0.clone()).collect();
    // The starting values: set by the starting function, or zero.
    let starts: Vec<Ex> = fields
        .iter()
        .map(|(c, _, k)| {
            initial
                .iter()
                .find(|(g, _)| g == c)
                .map(|(_, e)| e.clone())
                .unwrap_or(match k {
                    Kind::Bool => Ex::Bool(false),
                    Kind::Int(..) => Ex::Num(0),
                })
        })
        .collect();
    let split = split_fields(&field_names, &starts, &state_names, &initial_name, &moves);
    // Names: unsplit fields keep theirs; each meaning of a split field is
    // named after the first state it is held in (`fault code`).
    let mut names: Vec<Vec<Vec<String>>> = Vec::new();
    for (i, (cname, w, _)) in fields.iter().enumerate() {
        let webs = &split.webs[i];
        if webs.len() == 1 {
            names.push(vec![w.clone()]);
            continue;
        }
        let mut ns = Vec::new();
        for web in webs {
            let Some(first) = web.held.first() else {
                return Err(refuse_at(
                    sfile,
                    st.line,
                    format!("the field {cname} has a meaning held in no state: not lifted yet"),
                ));
            };
            let k = states.iter().position(|s| s.1 == *first).expect("a state");
            let state = &states[k].0[prefix.len()..];
            let mut n = name_words(state).map_err(|m| {
                refuse_at(
                    sfile,
                    st.line,
                    format!("the field {cname} is reused, and its meaning in {first} is named after the state: {m}"),
                )
            })?;
            n.extend(w.iter().cloned());
            ns.push(n);
        }
        names.push(ns);
    }
    {
        let mut all: Vec<&Vec<String>> = names.iter().flatten().collect();
        let n = all.len();
        all.sort();
        all.dedup();
        if all.len() != n {
            return Err(refuse_at(
                sfile,
                st.line,
                "two meanings of reused fields get the same name: not lifted yet".into(),
            ));
        }
    }
    // Attributes.
    let mut attributes = Vec::new();
    for (i, (cname, _, _)) in fields.iter().enumerate() {
        let ff = &facts[i];
        let webs = &split.webs[i];
        for (j, web) in webs.iter().enumerate() {
            let w = &names[i][j];
            let _ = std::fmt::Write::write_fmt(
                &mut text,
                format_args!(
                    "  - {}: {}, initially {}\n",
                    w.join(" "),
                    ff.ty,
                    ff.init_text
                ),
            );
            let mut notes = Vec::new();
            if webs.len() > 1 {
                notes.push(format!(
                    "Split from the {lang} field {cname}, which the {lang} reuses: this is its value in {}.",
                    and_list(&web.held)
                ));
            }
            if let Some(s) = &ff.range {
                notes.push(format!("Assumed: {s}."));
                assumptions.push(Assumption {
                    element: format!("{class}.{}", camel(w)),
                    says: ff.ty.clone(),
                    evidence: s.clone(),
                });
            }
            if web.initial && ff.unset {
                notes.push(format!(
                    "Assumed: initially {}, as {started_by} and the object starts zeroed.",
                    ff.init_text
                ));
                assumptions.push(Assumption {
                    element: format!("{class}.{}", camel(w)),
                    says: format!("initially {}", ff.init_text),
                    evidence: if zeroed {
                        format!("no function of the C starts the object, so {cname} starts zeroed")
                    } else {
                        format!(
                            "{} does not set {}; the object starts zeroed",
                            init.name, cname
                        )
                    },
                });
            } else if !web.initial {
                notes.push(format!(
                    "Its initial value is never read: the {lang} sets {cname} before reading it in {}.",
                    and_list(&web.held)
                ));
            }
            if !notes.is_empty() {
                let _ = std::fmt::Write::write_fmt(
                    &mut text,
                    format_args!("    > {}\n", notes.join(" ")),
                );
            }
            attributes.push(FieldBinding {
                attribute: camel(w),
                field: cname.clone(),
                states: if webs.len() > 1 {
                    web.held.clone()
                } else {
                    Vec::new()
                },
            });
        }
    }
    let _ = std::fmt::Write::write_fmt(
        &mut text,
        format_args!(
            "\nState machine Behaviour for {} {class}:\n  - states: {states_line}\n",
            article(&class)
        ),
    );
    // Transitions, event by event: reads name the meaning that reaches the
    // source state, assignments their own.
    for (ev, (ctx, ev_words, with)) in evs.iter().enumerate() {
        for (k, m) in moves.iter().enumerate().filter(|(_, m)| m.event == ev) {
            let mut c = ctx.clone();
            for (i, fld) in c.fields.iter_mut().enumerate() {
                fld.1 = names[i][split.read[k][i]].clone();
            }
            let always = m.guards.iter().any(Vec::is_empty);
            let guard = if always {
                String::new()
            } else {
                let mut any = Vec::new();
                for g in &m.guards {
                    let mut all = Vec::new();
                    for (e, pos, line) in g {
                        all.push(c.cond(e, *pos, *line)?);
                    }
                    any.push(Cond::And(all));
                }
                match Cond::Or(any).simplify() {
                    Cond::Const(true) => String::new(),
                    // Never taken within the ranges.
                    Cond::Const(false) => continue,
                    g => format!(" if {}", g.flatten().text()),
                }
            };
            let mut effects = Vec::new();
            for (fname, e, line) in &m.effects {
                let i = fields.iter().position(|x| &x.0 == fname).expect("checked");
                effects.push(format!(
                    "set the {} to {}",
                    names[i][split.write[k][i]].join(" "),
                    c.value(e, *line)?
                ));
            }
            let then = if effects.is_empty() {
                String::new()
            } else {
                format!(", then {}", effects.join(" and "))
            };
            let _ = std::fmt::Write::write_fmt(
                &mut text,
                format_args!(
                    "  - on {}{with}, {} becomes {}{guard}{then}\n",
                    ev_words.join(" "),
                    m.source,
                    m.target
                ),
            );
        }
    }
    let model = qed_model::tuml::parse(&text).map_err(|e| Refusal {
        file: source.clone(),
        line: 1,
        message: format!(
            "the lifted model does not read ({e}); this is a defect of the lifter:\n{text}"
        ),
    })?;
    let model_text = qed_model::tuml::print(&model).map_err(|e| Refusal {
        file: source.clone(),
        line: 1,
        message: format!("the lifted model does not print: {e}"),
    })?;
    Ok(Lifted {
        model: model_text,
        binding: Binding {
            model: class.clone(),
            class: class.clone(),
            header,
            source,
            structure,
            init: init.name.clone(),
            state: state_field.name.clone(),
            results: results.unwrap_or(Results::Truth),
            states: states
                .iter()
                .map(|(c, n)| StateBinding {
                    state: n.clone(),
                    constant: c.clone(),
                })
                .collect(),
            events,
            attributes,
            assumptions,
        },
        outside: {
            outside.extend(set_aside.into_iter().map(|(name, e)| {
                format!(
                    "the event function {name}, not read ({}:{}: {})",
                    e.file, e.line, e.message
                )
            }));
            outside
        },
        choices,
    })
}
