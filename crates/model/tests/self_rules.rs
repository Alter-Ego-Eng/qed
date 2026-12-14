//! The rules of the self metamodels, generated as Rust checks (step 35e),
//! back to back with the Lean gate: on every IR fixture, the generated Rust
//! rules fail exactly where the gate reports their catalogue entries (the
//! gate's diagnostics are the fixture's `.expected.json`, or none for a
//! fixture that passes it). A rule with a hand-written Rust oracle is also
//! compared with it (`qed_model::inheritance`).

use std::collections::BTreeSet;
use std::path::Path;

use qed_model::ir::Model;

/// Every failure of a generated rule, as the gate reports it: the
/// catalogue entry and the element.
fn failures(m: &Model) -> BTreeSet<(String, String)> {
    let mut out = BTreeSet::new();
    let mut fail = |rule: &str, element: &str| {
        out.insert((rule.to_string(), element.to_string()));
    };
    for e in &m.enums {
        if !e.the_name_of_an_enumeration_is_an_identifier() {
            fail("S.Identifier", &e.id);
        }
        for l in &e.literals {
            if !l.the_name_of_a_value_of_an_enumeration_is_an_identifier() {
                fail("S.Identifier", &l.id);
            }
        }
    }
    for c in &m.classes {
        if !c.the_name_of_a_class_is_an_identifier() {
            fail("S.Identifier", &c.id);
        }
        if !m.a_superclass_is_a_class(c) {
            fail("S.Superclass", &c.id);
        }
        let on_circle = !m.inheritance_has_no_circles(c);
        // Back to back with the parser's Rust oracle as well.
        assert_eq!(
            on_circle,
            qed_model::inheritance::circle(m, &c.id).is_some(),
            "{}",
            c.id
        );
        if on_circle {
            fail("S.Inheritance", &c.id);
        }
        for a in &c.attrs {
            if !a.the_name_of_an_attribute_is_an_identifier() {
                fail("S.Identifier", &a.id);
            }
            if !a.multiplicity.a_multiplicity_is_a_range() {
                fail("S.Multiplicity", &a.id);
            }
        }
        for i in &c.invariants {
            if !i.the_name_of_a_rule_is_an_identifier() {
                fail("S.Identifier", &i.id);
            }
        }
        if let Some(sm) = &c.statemachine {
            if !sm.the_name_of_a_state_machine_is_an_identifier() {
                fail("S.Identifier", &sm.id);
            }
            let initial = sm.the_initial_state_is_a_state();
            if !initial {
                fail("SM.Initial", &sm.id);
            }
            for s in &sm.states {
                if !s.the_name_of_a_state_is_an_identifier() {
                    fail("S.Identifier", &s.id);
                }
                // Silent while the initial state is missing, as in the gate:
                // `SM.Initial` is the root cause.
                if initial && !sm.every_state_is_reachable(s) {
                    fail("SM.Reachable", &s.id);
                }
            }
            for t in &sm.transitions {
                if !sm.transition_ends_are_states(t) {
                    fail("SM.Endpoints", &t.id);
                }
                if !sm.no_exit_from_a_final_state(t) {
                    fail("SM.FinalNoExit", &t.id);
                }
            }
            // The gate names each competing transition; compared by machine.
            if !sm.transitions_are_deterministic() {
                fail("SM.Deterministic", &sm.id);
            }
        }
    }
    for a in &m.associations {
        if !a.the_name_of_an_association_is_an_identifier() {
            fail("S.Identifier", &a.id);
        }
        if !a.an_association_has_two_ends() {
            fail("S.AssociationEnds", &a.id);
        }
        for e in &a.ends {
            if !e.the_name_of_an_association_end_is_an_identifier() {
                fail("S.Identifier", &e.id);
            }
            if !m.association_ends_name_classes(a, e) || !e.multiplicity.a_multiplicity_is_a_range()
            {
                fail("S.AssociationEnd", &e.id);
            }
        }
    }
    out
}

/// The gate's diagnostics of the rules the generated checks cover.
fn reported(expected: &Path, covered: &BTreeSet<String>) -> BTreeSet<(String, String)> {
    let Ok(text) = std::fs::read_to_string(expected) else {
        return BTreeSet::new();
    };
    let ds: serde_json::Value = serde_json::from_str(&text).unwrap();
    ds.as_array()
        .unwrap()
        .iter()
        .filter(|d| d["severity"] == "Error")
        .map(|d| {
            let rule = d["rule"].as_str().unwrap().to_string();
            let mut element = d["element"].as_str().unwrap().to_string();
            if rule == "SM.Deterministic"
                && let Some((machine, _)) = element.split_once('[')
            {
                element = machine.to_string();
            }
            (rule, element)
        })
        .filter(|(rule, _)| covered.contains(rule))
        .collect()
}

#[test]
fn generated_rules_agree_with_the_gate_on_every_fixture() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../model/fixtures");
    let covered: BTreeSet<String> = [
        "S.Identifier",
        "S.Superclass",
        "S.Inheritance",
        "S.Multiplicity",
        "S.AssociationEnds",
        "S.AssociationEnd",
        "SM.Initial",
        "SM.Reachable",
        "SM.Endpoints",
        "SM.FinalNoExit",
        "SM.Deterministic",
    ]
    .into_iter()
    .map(String::from)
    .collect();
    let mut files: Vec<_> = std::fs::read_dir(&root)
        .unwrap()
        .chain(std::fs::read_dir(root.join("gate")).unwrap())
        .map(|e| e.unwrap().path())
        .filter(|p| p.to_string_lossy().ends_with(".ir.json"))
        .collect();
    files.sort();
    let (mut compared, mut failing) = (0, BTreeSet::new());
    let mut problems = Vec::new();
    for f in &files {
        let text = std::fs::read_to_string(f).unwrap();
        let Ok(m) = serde_json::from_str::<Model>(&text) else {
            continue;
        };
        let name = f.to_string_lossy().replace(".ir.json", ".expected.json");
        let gate = reported(Path::new(&name), &covered);
        let rust = failures(&m);
        if gate != rust {
            problems.push(format!(
                "{}: gate {gate:?}, generated rules {rust:?}",
                f.display()
            ));
        }
        compared += 1;
        failing.extend(gate.into_iter().map(|(rule, _)| rule));
    }
    assert!(compared > 20, "only {compared} fixtures read");
    // Every rule is seen failing on some fixture, not only holding.
    assert_eq!(failing, covered, "rules never seen failing");
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

#[test]
fn the_parser_refuses_a_circle_of_kinds_where_it_is_written() {
    let text = "Model M, version 1.\n\nAn A is a kind of B and has:\n  - x: integer\n\nA B is a kind of A and has:\n  - y: integer\n\nA C is a kind of A and has:\n  - z: integer\n";
    let e = qed_model::tuml::parse(text).unwrap_err().to_string();
    assert!(
        e.contains("line 3")
            && e.contains("A is a kind of itself: A is a kind of B is a kind of A"),
        "{e}"
    );
    assert!(!e.contains("C is a kind of itself"), "{e}");
}

/// Every expression in a JSON value, at any depth.
fn expressions(v: &serde_json::Value, out: &mut Vec<qed_model::ir::Expr>) {
    match v {
        serde_json::Value::Object(o) => {
            if o.len() == 1
                && let Ok(e) = serde_json::from_value::<qed_model::ir::Expr>(v.clone())
            {
                out.push(e);
            }
            for x in o.values() {
                expressions(x, out);
            }
        }
        serde_json::Value::Array(a) => a.iter().for_each(|x| expressions(x, out)),
        _ => {}
    }
}

/// The walk `uses` of `model/self/expressions.tuml`, generated (step 35e),
/// back to back with the hand-written walk it replaced, on every
/// expression of every fixture, for every name it reads and one it does not.
#[test]
fn generated_walks_agree_with_the_hand_written_ones() {
    use qed_model::ir::Expr;
    fn oracle(e: &Expr, name: &str) -> bool {
        matches!(e, Expr::ParamRef { name: n } if n == name)
            || e.children().into_iter().any(|c| oracle(c, name))
    }
    fn names(e: &Expr, out: &mut BTreeSet<String>) {
        if let Expr::ParamRef { name } = e {
            out.insert(name.clone());
        }
        for c in e.children() {
            names(c, out);
        }
    }
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../model/fixtures");
    let mut files: Vec<_> = std::fs::read_dir(&root)
        .unwrap()
        .chain(std::fs::read_dir(root.join("gate")).unwrap())
        .map(|e| e.unwrap().path())
        .filter(|p| p.to_string_lossy().ends_with(".ir.json"))
        .collect();
    files.sort();
    let (mut compared, mut reading) = (0, 0);
    for f in &files {
        let v: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(f).unwrap()).unwrap();
        let mut found = Vec::new();
        expressions(&v, &mut found);
        for e in &found {
            let mut ns = BTreeSet::new();
            names(e, &mut ns);
            ns.insert("no such name".to_string());
            for n in &ns {
                let generated = qed_model::expressions::uses(e, n);
                assert_eq!(generated, oracle(e, n), "{}: {e:?} uses {n}", f.display());
                compared += 1;
                reading += usize::from(generated);
            }
        }
    }
    assert!(
        compared > 500 && reading > 100,
        "{compared} compared, {reading} reading"
    );
}
