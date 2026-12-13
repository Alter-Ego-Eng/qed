//! The procedure transformation written in qed
//! (`model/transformations/procedures.tuml`) gives, on every model of the
//! repository that a fixed-size target can hold, exactly the procedures the
//! Rust oracle (`qed_cartridge_api::procedure`) gives; and its text is in
//! canonical form.

use std::path::{Path, PathBuf};

use qed_cartridge_api::{bounded, procedure, targets};
use qed_model::procedure::Procedures;
use qed_model::tuml;

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");

fn read(path: &str) -> String {
    std::fs::read_to_string(format!("{ROOT}/{path}")).unwrap()
}

fn models(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let mut entries: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
    entries.sort();
    for p in entries {
        if p.is_dir() {
            models(&p, out);
        } else if p.extension().is_some_and(|x| x == "tuml") {
            out.push(p);
        }
    }
}

/// How many (model, target) pairs the transformation written in `text`
/// gets right, and how many it gets wrong.
fn agreement(text: &str) -> (usize, usize) {
    let t = tuml::transformation::parse(text).unwrap_or_else(|e| panic!("{e:?}"));
    // A metamodel with its packages (`qed.tuml` uses `expressions.tuml`).
    let meta = |name: &str| {
        let file = Path::new(ROOT).join(format!("model/self/{name}.tuml"));
        let used = tuml::workspace::used_models(&file).unwrap();
        tuml::workspace::compose(&tuml::workspace::parse_file(&file).unwrap(), &used)
    };
    let (bounded_meta, qed_meta, procedure_meta) =
        (meta("bounded"), meta("qed"), meta("procedure"));
    let mut files = Vec::new();
    for dir in ["model/domain", "model/fixtures", "model/sessions"] {
        models(&Path::new(ROOT).join(dir), &mut files);
    }
    let (mut right, mut wrong) = (0, 0);
    for f in &files {
        let Ok(model) = tuml::parse(&std::fs::read_to_string(f).unwrap()) else {
            continue;
        };
        // The model as generators read it (derived values, timed transitions).
        let model = qed_model::lowering::lower(&model);
        for target in [targets::c(), targets::rust()] {
            let Ok(view) = bounded::view(&model, target) else {
                continue;
            };
            let expected = procedure::oracle::procedures(&model, target).unwrap();
            let got = qed_transform::run(
                &t,
                &[&bounded_meta, &qed_meta],
                &procedure_meta,
                &[
                    serde_json::to_value(&view).unwrap(),
                    serde_json::to_value(&model).unwrap(),
                ],
            )
            .unwrap_or_else(|e| panic!("{}: {e}", f.display()));
            let got: Procedures = serde_json::from_value(got).unwrap();
            if got == expected {
                right += 1;
            } else {
                wrong += 1;
            }
        }
    }
    (right, wrong)
}

#[test]
fn the_transformation_in_qed_agrees_with_the_oracle() {
    let (right, wrong) = agreement(&read("model/transformations/procedures.tuml"));
    assert_eq!(wrong, 0);
    assert!(right >= 20, "only {right} models checked");
}

/// The comparison is not vacuous: each of these edits of the
/// transformation gives wrong procedures on some model.
#[test]
fn wrong_transformations_are_caught() {
    let text = read("model/transformations/procedures.tuml");
    for (from, to) in [
        ("the other has no guard", "the other has a guard"),
        ("the move has a guard and", "the move has no guard and"),
        (
            "whether the transition has a guard",
            "whether the transition has no guard",
        ),
        (
            "the parameter has a range or",
            "the parameter has no range or",
        ),
        (
            "the name of the param ref is equal to",
            "the name of the param ref is not equal to",
        ),
        ("the distinct source", "the source"),
        (
            "the refuse of the call is equal to true",
            "the refuse of the call is equal to false",
        ),
        (
            "the source of the transition",
            "the target of the transition",
        ),
        ("left: a Value from the lhs", "left: a Value from the rhs"),
        (
            "condition: a Value from the guard",
            "condition: a Value from the afterwards",
        ),
    ] {
        assert!(text.contains(from), "{from}");
        let (_, wrong) = agreement(&text.replace(from, to));
        assert!(wrong > 0, "not caught: {from} -> {to}");
    }
}

#[test]
fn the_transformation_is_canonical() {
    let text = read("model/transformations/procedures.tuml");
    let t = tuml::transformation::parse(&text).unwrap();
    assert_eq!(tuml::transformation::print(&t), text);
    assert_eq!(
        tuml::transformation::parse(&tuml::transformation::print(&t)).unwrap(),
        t
    );
}
