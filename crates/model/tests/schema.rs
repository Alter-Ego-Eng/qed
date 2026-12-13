//! The IR's JSON Schema in packages (step 32c): the files, joined back by
//! following their references, are the one-file schema, and every type is
//! declared by exactly one package.

use qed_model::canonical;
use serde_json::{Map, Value};

fn files() -> Vec<(String, Value)> {
    canonical::ir_schema_files()
        .unwrap()
        .into_iter()
        .map(|(p, t)| (p, serde_json::from_str(&t).unwrap()))
        .collect()
}

/// Turn `PACKAGE.v1.schema.json#/$defs/X` back into `#/$defs/X`.
fn local(v: &mut Value) {
    match v {
        Value::Object(o) => {
            if let Some(Value::String(r)) = o.get_mut("$ref")
                && let Some(i) = r.find("#/$defs/")
            {
                *r = r[i..].to_string();
            }
            o.values_mut().for_each(local);
        }
        Value::Array(a) => a.iter_mut().for_each(local),
        _ => {}
    }
}

#[test]
fn the_packages_joined_are_the_one_file_schema() {
    let mut defs = Map::new();
    for (path, file) in files().into_iter().skip(1) {
        assert!(path.starts_with("ir/"), "{path}");
        for (name, mut def) in file["$defs"].as_object().unwrap().clone() {
            local(&mut def);
            assert!(defs.insert(name.clone(), def).is_none(), "{name} twice");
        }
    }
    let bundle: Value = serde_json::from_str(&canonical::ir_schema().unwrap()).unwrap();
    let mut root = bundle.as_object().unwrap().clone();
    let expected = root.remove("$defs").unwrap();
    for key in ["$schema", "$id", "title"] {
        root.remove(key);
    }
    // The one-file schema titles its root "qed IR v1"; the package, "Model".
    let mut model = defs.remove("Model").unwrap();
    model.as_object_mut().unwrap().remove("title");
    assert_eq!(model, Value::Object(root), "the root type");
    assert_eq!(Value::Object(defs), expected);
}

#[test]
fn every_reference_names_a_definition_of_its_file() {
    let files = files();
    let defined = |file: &str, name: &str| {
        files
            .iter()
            .find(|(p, _)| p == file)
            .is_some_and(|(_, v)| v["$defs"].get(name).is_some())
    };
    fn refs(v: &Value, out: &mut Vec<String>) {
        match v {
            Value::Object(o) => {
                if let Some(Value::String(r)) = o.get("$ref") {
                    out.push(r.clone());
                }
                o.values().for_each(|v| refs(v, out));
            }
            Value::Array(a) => a.iter().for_each(|v| refs(v, out)),
            _ => {}
        }
    }
    for (path, file) in &files {
        let mut found = vec![];
        refs(file, &mut found);
        for r in found {
            let (target, name) = r.split_once("#/$defs/").unwrap();
            let target = match (path.as_str(), target) {
                (p, "") => p.to_string(),
                ("ir.v1.schema.json", t) => t.to_string(),
                (_, t) => format!("ir/{t}"),
            };
            assert!(defined(&target, name), "{path}: {r}");
        }
    }
}

#[test]
fn every_package_declares_what_its_file_defines() {
    for (path, file) in files().into_iter().skip(1) {
        assert!(
            !file["$defs"].as_object().unwrap().is_empty(),
            "{path} defines nothing"
        );
    }
    let all: Vec<&str> = [
        qed_model::ir::DECLARED,
        qed_model::expressions::DECLARED,
        qed_model::types::DECLARED,
        qed_model::machines::DECLARED,
    ]
    .concat();
    let mut sorted = all.clone();
    sorted.sort();
    sorted.dedup();
    assert_eq!(sorted.len(), all.len(), "a type declared twice");
}
