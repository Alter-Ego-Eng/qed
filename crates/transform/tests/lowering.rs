//! The lowering written in qed (`model/transformations/lowering.tuml`)
//! agrees with the Rust lowering (`qed_mda::lower`), its oracle: on every
//! model of the repository and both service profiles it makes the same
//! platform, byte for byte, or refuses it with the Rust's reason among its
//! own; and so on profiles and models with seeded faults. Its text is in
//! canonical form.

use std::path::{Path, PathBuf};

use qed_model::ir::Model;
use qed_model::{canonical, tuml};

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

/// A metamodel with its packages (`qed.tuml` uses `expressions.tuml`).
fn meta(name: &str) -> Model {
    let file = Path::new(ROOT).join(format!("model/self/{name}.tuml"));
    let used = tuml::workspace::used_models(&file).unwrap();
    tuml::workspace::compose(&tuml::workspace::parse_file(&file).unwrap(), &used)
}

struct Lowering {
    t: qed_model::transformation::Transformation,
    qed: Model,
    profile: Model,
    psm: Model,
}

impl Lowering {
    fn new() -> Self {
        let text = read("model/transformations/lowering.tuml");
        Lowering {
            t: tuml::transformation::parse(&text).unwrap_or_else(|e| panic!("{e:?}")),
            qed: meta("qed"),
            profile: meta("profile"),
            psm: meta("psm"),
        }
    }

    /// Whether the transformation agrees with the Rust on a model (as
    /// generators read it) and a profile; the difference otherwise.
    fn agrees(&self, model: &Model, profile: &qed_mda::Profile) -> Result<(), String> {
        let model = qed_model::lowering::lower(model);
        let input = |json: String| serde_json::from_str::<serde_json::Value>(&json).unwrap();
        let ir = input(canonical::to_string(&model).unwrap());
        let settings = input(canonical::to_string(&profile.to_model()).unwrap());
        let qed = qed_transform::run(
            &self.t,
            &[&self.qed, &self.profile],
            &self.psm,
            &[ir, settings],
        );
        match (qed_mda::lower(&model, profile), qed) {
            (Ok(platform), Ok(out)) => {
                let rust = input(canonical::to_string(&platform).unwrap());
                if rust == out {
                    Ok(())
                } else {
                    Err(format!(
                        "different platforms:\n{}\n{}",
                        serde_json::to_string(&rust).unwrap(),
                        serde_json::to_string(&out).unwrap()
                    ))
                }
            }
            (Err(e), Err(refusals)) => {
                if refusals.lines().any(|l| l == e.to_string()) {
                    Ok(())
                } else {
                    Err(format!("the Rust refuses \"{e}\", qed:\n{refusals}"))
                }
            }
            (Ok(_), Err(refusals)) => Err(format!("only qed refuses:\n{refusals}")),
            (Err(e), Ok(_)) => Err(format!("only the Rust refuses: {e}")),
        }
    }
}

fn profile(name: &str) -> qed_mda::Profile {
    qed_mda::Profile::parse(&read(&format!("profiles/{name}.toml"))).unwrap()
}

#[test]
fn the_lowering_agrees_with_the_rust_on_every_model() {
    let l = Lowering::new();
    let mut files = Vec::new();
    for dir in ["model/domain", "model/fixtures", "model/sessions"] {
        models(&Path::new(ROOT).join(dir), &mut files);
    }
    let (mut lowered, mut refused, mut wrong) = (0, 0, Vec::new());
    for f in &files {
        let Ok(model) = tuml::parse(&std::fs::read_to_string(f).unwrap()) else {
            continue;
        };
        for p in [profile("local"), profile("cloud")] {
            let ok = qed_mda::lower(&qed_model::lowering::lower(&model), &p).is_ok();
            match l.agrees(&model, &p) {
                Ok(()) if ok => lowered += 1,
                Ok(()) => refused += 1,
                Err(e) => wrong.push(format!("{} ({}): {e}", f.display(), p.name)),
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n\n"));
    // Most models lower; models of qed itself are refused (lists without a
    // maximum, attributes named `id`).
    assert!(
        lowered >= 20 && refused >= 10,
        "{lowered} lowered, {refused} refused"
    );
}

#[test]
fn faulty_profiles_are_refused_alike() {
    let l = Lowering::new();
    let shop = tuml::parse(&read("model/domain/shop.tuml")).unwrap();
    let cloud = read("profiles/cloud.toml");
    let faults = [
        ("min_replicas = 2", "min_replicas = 0"),
        ("min_replicas = 2", "min_replicas = 11"),
        ("target_cpu_percent = 70", "target_cpu_percent = 0"),
        ("target_cpu_percent = 70", "target_cpu_percent = 101"),
        ("cpu_millicores = 250\n", ""),
        ("cpu_millicores = 250", "cpu_millicores = 0"),
        ("memory_mebibytes = 256", "memory_mebibytes = 0"),
        ("service_port = 8080", "service_port = 0"),
        ("service_port = 8080", "service_port = 70000"),
    ];
    for (from, to) in faults {
        assert!(cloud.contains(from), "{from}");
        let p = qed_mda::Profile::parse(&cloud.replacen(from, to, 1)).unwrap();
        assert!(qed_mda::lower(&shop, &p).is_err(), "{to} is accepted");
        l.agrees(&shop, &p).unwrap_or_else(|e| panic!("{to}: {e}"));
    }
    // A profile without the sections of services (as `embedded`).
    let p = profile("embedded");
    assert!(qed_mda::lower(&shop, &p).is_err());
    l.agrees(&shop, &p).unwrap();
}

#[test]
fn faulty_models_are_refused_alike() {
    let l = Lowering::new();
    let models = [
        // An operation path twice: `Box` and `Boxe` share `/api/boxes`.
        "Model Store, version 1.\n\nA Box has:\n  - label: text\n\nA Boxe has:\n  - label: text\n",
        // A join table with the name of a table.
        "Model Store, version 1.\n\nA Tag has:\n  - label: text\n\nAn Order has:\n  - tags: list of references to Tag\n\nAn OrderTags has:\n  - label: text\n",
        // A query of an abstract class.
        "Model Store, version 1.\n\nAn Item is abstract and has:\n  - price: integer from 0 to 100\n\nA Book is a kind of Item and has:\n  - title: text\n\nQuery cheap items:\n  each Item such that the price is less than 10.\n",
    ];
    for text in models {
        let model = tuml::parse(text).unwrap_or_else(|e| panic!("{e:?}\n{text}"));
        let p = profile("local");
        assert!(
            qed_mda::lower(&qed_model::lowering::lower(&model), &p).is_err(),
            "accepted:\n{text}"
        );
        l.agrees(&model, &p)
            .unwrap_or_else(|e| panic!("{e}\n{text}"));
    }
}

#[test]
fn the_lowering_is_in_canonical_form() {
    let text = read("model/transformations/lowering.tuml");
    let t = tuml::transformation::parse(&text).unwrap();
    let printed = tuml::transformation::print(&t);
    if printed != text {
        let at = printed
            .lines()
            .zip(text.lines())
            .position(|(a, b)| a != b)
            .unwrap_or(0);
        panic!(
            "line {}:\n{:?}\n{:?}",
            at + 1,
            printed.lines().nth(at),
            text.lines().nth(at)
        );
    }
}
