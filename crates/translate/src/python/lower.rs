//! Lowering a parsed Python module to the lifted form, and the evidence a
//! lifted model rests on.

use super::*;

/// What the lowering found: the object, as the C lifter reads one, and
/// what stays outside the model.
pub struct Lowered {
    pub unit: Unit,
    pub class: String,
    pub state_enum: String,
    pub state_field: String,
    /// `self.x: T` annotations of `__init__`.
    pub annotations: Vec<(String, String)>,
    /// The events as written (before the dispatch), for the evidence.
    pub methods: Vec<Method>,
    pub init: Method,
    pub outside: Vec<String>,
}

/// The object of a module as the C lifter reads one: a structure, an
/// enumeration of states, `__init__` and one function per event, each a
/// `switch` on the state.
pub fn lower(m: &Module, constants: bool) -> R<Lowered> {
    let enums: Vec<&Class> = m.classes.iter().filter(|c| c.is_enum()).collect();
    let mut outside: Vec<String> = m.outside.iter().map(|(n, _)| n.clone()).collect();
    // The object: the first class whose __init__ sets a field to a member
    // of an enumeration.
    let mut found = None;
    for c in m.classes.iter().filter(|c| !c.is_enum()) {
        let Some(init) = c.methods.iter().find(|x| x.name == "__init__") else {
            outside.push(format!("the class {}", c.name));
            continue;
        };
        let hit = init.body.iter().find_map(|s| match s {
            St::Assign(f, Ex::Name(n), _) => n.split_once('.').and_then(|(e, mbr)| {
                enums
                    .iter()
                    .find(|x| x.name == e && x.members.iter().any(|y| y == mbr))
                    .map(|x| (f.clone(), (*x).clone()))
            }),
            _ => None,
        });
        if let Some((field, en)) = hit {
            if found.is_none() {
                found = Some((c, init, field, en));
                continue;
            }
        }
        outside.push(format!("the class {}", c.name));
    }
    let Some((c, init, state_field, en)) = found else {
        // An object whose __init__ is not read cannot be found: say so.
        if let Some(e) = m
            .classes
            .iter()
            .filter(|c| !c.is_enum())
            .flat_map(|c| c.methods.iter().filter(|x| x.name == "__init__"))
            .find_map(|x| x.error.clone())
        {
            return Err(e);
        }
        return err(
            1,
            "no class sets a field to a member of an Enum in __init__: the state idiom needs one, the state",
        );
    };
    if let Some(e) = &init.error {
        return Err(e.clone());
    }
    if let Some(e) = &c.error {
        return Err(e.clone());
    }
    if c.decorated {
        return err(c.line, "a decorated class (a dataclass?): not lifted yet");
    }
    for x in m
        .classes
        .iter()
        .filter(|x| x.is_enum() && x.name != en.name)
    {
        outside.push(format!("the enumeration {}", x.name));
    }
    let mut defines: Vec<Define> = Vec::new();
    if constants {
        defines.extend(m.constants.iter().cloned());
        defines.extend(c.constants.iter().cloned());
    }
    // Fields: what __init__ sets, in order (narrowed below to those it
    // sets to constants).
    let mut fields: Vec<Field> = Vec::new();
    for s in &init.body {
        if let St::Assign(f, _, line) = s
            && !fields.iter().any(|x| &x.name == f)
        {
            let ty = if *f == state_field {
                en.name.clone()
            } else {
                init.annotations
                    .iter()
                    .find(|(g, _)| g == f)
                    .map(|(_, t)| t.clone())
                    .unwrap_or_default()
            };
            fields.push(Field {
                ty,
                name: f.clone(),
                line: *line,
            });
        }
    }
    let all_fields: BTreeSet<String> = fields.iter().map(|f| f.name.clone()).collect();
    // Fields outside the model: set to what cannot be read, or from a
    // parameter of __init__, or only under a condition.
    let mut opaque: Vec<(String, String, u32)> = init.opaque.clone();
    opaque.extend(
        c.attributes
            .iter()
            .filter(|(n, _, _)| !all_fields.contains(n))
            .cloned(),
    );
    let member = |n: &str| {
        n.strip_prefix(&format!("{}.", en.name))
            .filter(|m| en.members.iter().any(|x| x == m))
            .map(str::to_string)
    };
    let class_name = c.name.clone();
    let prepare = |body: &[St],
                   params: &[(String, Option<String>)],
                   field_names: &BTreeSet<String>,
                   opaque: &[(String, String, u32)]|
     -> R<Vec<St>> {
        let outside_why = |f: &str| {
            opaque
                .iter()
                .find(|(g, _, _)| g == f)
                .map(|(_, why, line)| format!("self.{f} is outside the model (line {line}: {why}): an event that uses it is not lifted yet"))
        };
        let mut b = body.to_vec();
        let mut bad: Option<(u32, String)> = None;
        let mut fix = |e: &mut Ex| {
            walk_ex(e, &mut |x: &mut Ex| {
                let named = |n: &str| defines.iter().find(|d| d.name == n).map(|d| d.value);
                match x {
                    Ex::Name(n) if params.iter().any(|(p, _)| p == n) => {}
                    Ex::Name(n) => {
                        if let Some(mbr) = member(n) {
                            *x = Ex::Name(mbr);
                        } else if let Some(v) = named(n)
                            .or_else(|| n.strip_prefix(&format!("{class_name}.")).and_then(named))
                        {
                            *x = Ex::Num(v);
                        }
                    }
                    Ex::Field(f) if !field_names.contains(f.as_str()) => {
                        if let Some(v) = c
                            .constants
                            .iter()
                            .find(|d| d.name == *f)
                            .filter(|_| constants)
                        {
                            *x = Ex::Num(v.value);
                        } else if bad.is_none() {
                            bad = Some((0, f.clone()));
                        }
                    }
                    _ => {}
                }
            });
        };
        map_ex(&mut b, &mut fix);
        // Assignments to fields __init__ does not set to a constant.
        fn check(
            b: &[St],
            fields: &BTreeSet<String>,
            why: &dyn Fn(&str) -> Option<String>,
        ) -> R<()> {
            for s in b {
                match s {
                    St::Assign(f, _, line) if !fields.contains(f.as_str()) => {
                        return err(
                            *line,
                            why(f).unwrap_or_else(|| {
                                format!(
                                    "self.{f} is set outside __init__: every field must start there"
                                )
                            }),
                        );
                    }
                    St::If(_, a, x, _) => {
                        check(a, fields, why)?;
                        if let Some(x) = x {
                            check(x, fields, why)?;
                        }
                    }
                    _ => {}
                }
            }
            Ok(())
        }
        check(&b, field_names, &outside_why)?;
        if let Some((_, f)) = bad {
            return err(
                body.first().map_or(1, line_of),
                outside_why(&f)
                    .unwrap_or_else(|| format!("self.{f} is read but never set in __init__")),
            );
        }
        Ok(b)
    };
    // __init__, read: an assignment of a constant starts a field; anything
    // else leaves the field outside the model, and so does a condition.
    let read = prepare(&init.body, &init.params, &all_fields, &[])?;
    let mut kept: Vec<St> = Vec::new();
    let mut aside: Vec<(String, u32)> = init.aside.clone();
    fn assigned(b: &[St], out: &mut Vec<(String, u32)>) {
        for s in b {
            match s {
                St::Assign(f, _, l) => out.push((f.clone(), *l)),
                St::If(_, a, x, _) => {
                    assigned(a, out);
                    if let Some(x) = x {
                        assigned(x, out);
                    }
                }
                _ => {}
            }
        }
    }
    for st in &read {
        match st {
            St::Assign(f, e, line) => {
                let constant = match e {
                    Ex::Num(_) | Ex::Bool(_) => true,
                    Ex::Un('-', x) => matches!(**x, Ex::Num(_)),
                    Ex::Name(n) => *f == state_field && en.members.contains(n),
                    _ => false,
                };
                if constant {
                    kept.push(st.clone());
                } else {
                    let why = match e {
                        Ex::Name(n) if init.params.iter().any(|(p, _)| p == n) => {
                            format!("set from the parameter {n} of __init__")
                        }
                        _ => "set to a value that is not a constant".to_string(),
                    };
                    opaque.push((f.clone(), why, *line));
                }
            }
            St::If(_, _, _, line) => {
                let mut fs = Vec::new();
                assigned(std::slice::from_ref(st), &mut fs);
                for (f, l) in fs {
                    opaque.push((f, "set under a condition in __init__".into(), l));
                }
                aside.push(("a condition in __init__".into(), *line));
            }
            other => aside.push((
                "a statement of __init__ other than an assignment".into(),
                line_of(other),
            )),
        }
    }
    let field_names: BTreeSet<String> = all_fields
        .iter()
        .filter(|f| !opaque.iter().any(|(g, _, _)| g == *f))
        .cloned()
        .collect();
    if !field_names.contains(&state_field) {
        let (_, why, line) = opaque
            .iter()
            .find(|(g, _, _)| *g == state_field)
            .cloned()
            .unwrap_or_default();
        return err(
            line,
            format!("the state self.{state_field} is {why}: it must start at one member"),
        );
    }
    fields.retain(|f| field_names.contains(&f.name));
    kept.retain(|s| matches!(s, St::Assign(f, _, _) if field_names.contains(f)));
    for (f, why, line) in &opaque {
        if !opaque
            .iter()
            .take_while(|(g, _, l)| !(g == f && l == line))
            .any(|(g, _, _)| g == f)
        {
            outside.push(format!("the field {f} (line {line}: {why})"));
        }
    }
    for (why, line) in &aside {
        outside.push(format!("line {line} of __init__ ({why})"));
    }
    let self_param = Param {
        ty: c.name.clone(),
        name: "self".into(),
        pointer: true,
    };
    let mut funcs = vec![Func {
        ret: "void".into(),
        name: "__init__".into(),
        params: vec![self_param.clone()],
        body: kept,
        line: init.line,
        error: None,
        calls: Vec::new(),
    }];
    let mut methods = Vec::new();
    for x in &c.methods {
        if x.name == "__init__" {
            continue;
        }
        if x.decorated || x.name.starts_with('_') {
            outside.push(format!("the method {}", x.name));
            continue;
        }
        // A method the lift cannot read is kept with why: the shared lift
        // sets it aside.
        let read = x.error.clone().map_or_else(
            || {
                let body = prepare(&x.body, &x.params, &field_names, &opaque)?;
                for s in &en.members {
                    specialise(&body, &state_field, s, &mut false, &mut Vec::new())?;
                }
                Ok(body)
            },
            Err,
        );
        let body = match read {
            Ok(b) => b,
            Err(e) => {
                funcs.push(Func {
                    ret: "void".into(),
                    name: x.name.clone(),
                    params: vec![self_param.clone()],
                    body: Vec::new(),
                    line: x.line,
                    error: Some(crate::c::Error {
                        line: e.line,
                        message: e.message,
                    }),
                    calls: Vec::new(),
                });
                continue;
            }
        };
        let truth = returns_bool(&body) || x.ret.as_deref() == Some("bool");
        // Falling off the end returns None: not taken, or nothing.
        let end = if truth {
            St::Return(Some(Ex::Bool(false)), x.line)
        } else {
            St::Return(None, x.line)
        };
        let mut groups: Vec<(Vec<Option<String>>, Vec<St>)> = Vec::new();
        let mut keys: Vec<String> = Vec::new();
        for s in &en.members {
            let mut out = Vec::new();
            let mut assigned = false;
            specialise(&body, &state_field, s, &mut assigned, &mut out)?;
            out.push(end.clone());
            let key = format!("{out:?}");
            match keys.iter().position(|k| *k == key) {
                Some(i) => groups[i].0.push(Some(s.clone())),
                None => {
                    keys.push(key);
                    groups.push((vec![Some(s.clone())], out));
                }
            }
        }
        let mut params = vec![self_param.clone()];
        for (n, a) in &x.params {
            params.push(Param {
                ty: a.clone().unwrap_or_default(),
                name: n.clone(),
                pointer: false,
            });
        }
        funcs.push(Func {
            ret: if truth { "bool" } else { "void" }.into(),
            name: x.name.clone(),
            params,
            body: vec![St::Switch(Ex::Field(state_field.clone()), groups, x.line)],
            line: x.line,
            error: None,
            calls: x.calls.clone(),
        });
        methods.push(Method { body, ..x.clone() });
    }
    let init_lowered = Method {
        body: funcs[0].body.clone(),
        ..init.clone()
    };
    Ok(Lowered {
        unit: Unit {
            enums: vec![Enum {
                names: vec![en.name.clone()],
                constants: en.members.clone(),
                values: (0..).take(en.members.len()).map(Some).collect(),
                line: en.line,
            }],
            structs: vec![Struct {
                names: vec![c.name.clone()],
                fields,
                skipped: Vec::new(),
                line: c.line,
            }],
            funcs,
        },
        class: c.name.clone(),
        state_enum: en.name.clone(),
        state_field,
        annotations: init.annotations.clone(),
        methods,
        init: init_lowered,
        outside,
    })
}

pub(super) fn line_of(s: &St) -> u32 {
    match s {
        St::Assign(_, _, l)
        | St::If(.., l)
        | St::Return(_, l)
        | St::Break(l)
        | St::Raise(l)
        | St::Switch(.., l) => *l,
    }
}

/// What the code says of a field or a parameter: the values it is given
/// or compared with, and how it is used.
#[derive(Debug, Clone, Default)]
pub struct Evidence {
    pub values: BTreeSet<i64>,
    pub integer: Vec<String>,
    pub boolean: Vec<String>,
    /// Fields it is stored in, or parameters stored in it.
    pub links: BTreeSet<String>,
}

/// The evidence for every field (`x`) and parameter (`method.p`).
pub fn evidence(l: &Lowered) -> BTreeMap<String, Evidence> {
    let mut ev: BTreeMap<String, Evidence> = BTreeMap::new();
    fn key(e: &Ex, params: &[(String, Option<String>)], method: &str) -> Option<String> {
        match e {
            Ex::Field(f) => Some(f.clone()),
            Ex::Name(n) if params.iter().any(|(p, _)| p == n) => Some(format!("{method}.{n}")),
            _ => None,
        }
    }
    /// The fields (and, when it is alone, the parameter) a comparison
    /// with a constant bounds: those added, not subtracted.
    fn bounded(e: &Ex, params: &[(String, Option<String>)], method: &str, out: &mut Vec<String>) {
        if let Some(k) = key(e, params, method) {
            out.push(k);
            return;
        }
        fn fields(e: &Ex, out: &mut Vec<String>) {
            match e {
                Ex::Field(f) => out.push(f.clone()),
                Ex::Bin(op, l, r) if op == "+" => {
                    fields(l, out);
                    fields(r, out);
                }
                Ex::Bin(op, l, _) if op == "-" => fields(l, out),
                _ => {}
            }
        }
        fields(e, out);
    }
    fn reads(e: &Ex, params: &[(String, Option<String>)], method: &str, out: &mut Vec<String>) {
        if let Some(k) = key(e, params, method) {
            out.push(k);
        }
        match e {
            Ex::Un(_, x) => reads(x, params, method, out),
            Ex::Bin(_, l, r) => {
                reads(l, params, method, out);
                reads(r, params, method, out);
            }
            _ => {}
        }
    }
    fn number(e: &Ex) -> Option<i64> {
        match e {
            Ex::Num(n) => Some(*n),
            _ => None,
        }
    }
    fn cond(
        e: &Ex,
        params: &[(String, Option<String>)],
        method: &str,
        ev: &mut BTreeMap<String, Evidence>,
    ) {
        match e {
            Ex::Bin(op, l, r) if op == "&&" || op == "||" => {
                cond(l, params, method, ev);
                cond(r, params, method, ev);
            }
            Ex::Un('!', x) => cond(x, params, method, ev),
            Ex::Bin(op, l, r) if matches!(op.as_str(), "==" | "!=" | "<" | "<=" | ">" | ">=") => {
                for (a, b) in [(l, r), (r, l)] {
                    if let Some(k) = number(b) {
                        let mut ks = Vec::new();
                        bounded(a, params, method, &mut ks);
                        for x in ks {
                            let v = ev.entry(x).or_default();
                            v.values.insert(k);
                            v.integer.push(format!("compared with {k} in {method}"));
                        }
                    }
                    if let Ex::Bool(t) = &**b
                        && let Some(x) = key(a, params, method)
                    {
                        ev.entry(x).or_default().boolean.push(format!(
                            "compared with {} in {method}",
                            if *t { "True" } else { "False" }
                        ));
                    }
                }
                if let (Some(a), Some(b)) = (key(l, params, method), key(r, params, method)) {
                    ev.entry(a.clone()).or_default().links.insert(b.clone());
                    ev.entry(b).or_default().links.insert(a);
                }
                if matches!(op.as_str(), "<" | "<=" | ">" | ">=") {
                    let mut rs = Vec::new();
                    reads(l, params, method, &mut rs);
                    reads(r, params, method, &mut rs);
                    for x in rs {
                        ev.entry(x)
                            .or_default()
                            .integer
                            .push(format!("ordered in {method}"));
                    }
                }
            }
            _ => {
                if let Some(x) = key(e, params, method) {
                    ev.entry(x)
                        .or_default()
                        .boolean
                        .push(format!("tested as a condition in {method}"));
                } else {
                    let mut rs = Vec::new();
                    reads(e, params, method, &mut rs);
                    for x in rs {
                        ev.entry(x)
                            .or_default()
                            .integer
                            .push(format!("calculated with in {method}"));
                    }
                }
            }
        }
    }
    fn walk(
        body: &[St],
        params: &[(String, Option<String>)],
        method: &str,
        ev: &mut BTreeMap<String, Evidence>,
    ) {
        for s in body {
            match s {
                St::Assign(f, e, _) => {
                    let v = ev.entry(f.clone()).or_default();
                    match e {
                        Ex::Num(k) => {
                            v.values.insert(*k);
                            v.integer.push(format!("given {k} in {method}"));
                        }
                        Ex::Bool(t) => v.boolean.push(format!(
                            "given {} in {method}",
                            if *t { "True" } else { "False" }
                        )),
                        _ => {
                            if let Some(k) = key(e, params, method) {
                                v.links.insert(k.clone());
                                ev.entry(k).or_default().links.insert(f.clone());
                            } else if let Ex::Un('!', _) = e {
                                v.boolean.push(format!("given a negation in {method}"));
                            } else if !matches!(e, Ex::Name(_)) {
                                v.integer.push(format!("given a calculation in {method}"));
                                let mut rs = Vec::new();
                                reads(e, params, method, &mut rs);
                                for x in rs {
                                    ev.entry(x)
                                        .or_default()
                                        .integer
                                        .push(format!("calculated with in {method}"));
                                }
                            }
                        }
                    }
                }
                St::If(c, a, b, _) => {
                    cond(c, params, method, ev);
                    walk(a, params, method, ev);
                    if let Some(b) = b {
                        walk(b, params, method, ev);
                    }
                }
                _ => {}
            }
        }
    }
    walk(&l.init.body, &[], "__init__", &mut ev);
    for m in &l.methods {
        walk(&m.body, &m.params, &m.name, &mut ev);
    }
    ev
}
