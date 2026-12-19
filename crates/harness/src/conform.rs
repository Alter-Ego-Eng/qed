//! `qed conform DIR --model MODEL`: does the embedded C in DIR (as
//! generated, or edited) behave as the model? Tests derived from the model
//! (`qed-sim`: boundary values, a search over reachable objects, a search
//! toward every transition, random walks) run on the model's interpreter
//! and on the C, compiled with a driver; every step must agree: outcome,
//! state and every value (roadmap step 18d, back-to-back testing).
//! `--binding FILE`: hand-written C or Python, through the binding
//! `qed translate` wrote (steps 20a, 20d): its own functions, fields and
//! constants. DIR holding a `Cargo.toml`: the generated `no_std` Rust.

use std::path::Path;

use std::collections::BTreeSet;

use qed_model::ir::Model;
use qed_model::tuml;
use qed_sim::{Limits, Sim};

use crate::Result;

pub fn run(dir: &str, args: &[&str]) -> Result<()> {
    let mut model_file = None;
    let mut binding_file = None;
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match *a {
            "--model" => model_file = Some(*it.next().ok_or("--model needs a file")?),
            "--binding" => binding_file = Some(*it.next().ok_or("--binding needs a file")?),
            other => return Err(format!("qed conform: unexpected argument {other:?}").into()),
        }
    }
    let model_file = model_file.ok_or("qed conform DIR --model MODEL")?;
    let text = std::fs::read_to_string(model_file)?;
    let model = tuml::parse(&text).map_err(|e| format!("{model_file}: {e}"))?;
    let model = qed_model::lowering::lower(&model);
    let sims = Sim::classes(&model)?;
    if sims.is_empty() {
        return Err(format!("{model_file}: no class has a state machine").into());
    }
    // The C of the c-embedded cartridge: DIR itself, or DIR/c-embedded.
    // Hand-written C, through the binding `qed translate` wrote.
    let binding: Option<qed_model::binding::Binding> = match binding_file {
        Some(f) => Some(qed_model::canonical::from_str(&std::fs::read_to_string(
            f,
        )?)?),
        None => None,
    };
    let base = Path::new(dir);
    let dir = if base.join("c-embedded").is_dir() {
        base.join("c-embedded")
    } else {
        base.to_path_buf()
    };
    let prefix = qed_cartridge_api::rust::snake(&model.name);
    let mut differ = false;
    let mut fired: BTreeSet<String> = BTreeSet::new();
    // What runs: the source through its binding, the generated `no_std`
    // Rust (DIR holds its Cargo.toml), or the generated C.
    let lang = match &binding {
        Some(b) if b.source.ends_with(".py") => "Python",
        Some(b) if b.source.ends_with(".rs") => "Rust",
        Some(_) => "C",
        None if base.join("Cargo.toml").is_file() => "Rust",
        None => "C",
    };
    for sim in &sims {
        let r = match &binding {
            Some(b) if lang == "Python" => {
                qed_sim::python::conform(sim, base, b, Limits::default())?
            }
            Some(b) if lang == "Rust" => {
                qed_sim::rust_source::conform(sim, base, b, Limits::default())?
            }
            Some(b) => qed_sim::c::conform_foreign(sim, base, b, Limits::default())?,
            None if lang == "Rust" => qed_sim::rust::conform(sim, base, Limits::default())?,
            None => qed_sim::c::conform(sim, &dir, &prefix, Limits::default())?,
        };
        fired.extend(r.fired_ids.iter().cloned());
        println!(
            "{}: {} tests, {} steps, {}/{} transitions fired",
            sim.name(),
            r.tests,
            r.steps,
            r.fired,
            r.transitions
        );
        match r.difference {
            None => println!(
                "{}: the {lang} behaves as the model on every step",
                sim.name()
            ),
            Some(d) => {
                differ = true;
                println!("{}: the {lang} differs from the model after:", sim.name());
                for e in &d.events {
                    println!("  {e}");
                }
                // The labels line up: `model: `, `C:     `, `Python:`.
                println!(
                    "  model: {}\n  {:<7}{}",
                    d.model,
                    format!("{lang}:"),
                    if lang == "Python" {
                        format!(" {}", d.code)
                    } else {
                        d.code.clone()
                    }
                );
                println!(
                    "  (each line: outcome, state index, then every value in the order of the class)"
                );
            }
        }
    }
    for line in coverage(&model, &fired) {
        println!("{line}");
    }
    if differ {
        return Err(format!("the {lang} does not conform to the model").into());
    }
    Ok(())
}

/// What the tests exercised of each requirement: the transitions of the
/// elements that meet it that fired. Rules, values and queries are checked
/// after every step, so a requirement they meet is checked on every step.
pub fn coverage(model: &Model, fired: &BTreeSet<String>) -> Vec<String> {
    let mut out = Vec::new();
    for r in &model.requirements {
        let mut transitions: BTreeSet<&str> = BTreeSet::new();
        let mut every_step = false;
        for id in &r.satisfied_by {
            let mut found = false;
            for c in &model.classes {
                let Some(sm) = &c.statemachine else { continue };
                for t in &sm.transitions {
                    if t.id == *id
                        || sm.id == *id
                        || c.id == *id
                        || t.source == *id
                        || t.target == *id
                    {
                        transitions.insert(&t.id);
                        found = true;
                    }
                }
                found |= sm.id == *id || c.id == *id || sm.states.iter().any(|x| x.id == *id);
            }
            if !found {
                every_step = true;
            }
        }
        let n = transitions.iter().filter(|t| fired.contains(**t)).count();
        let mut parts = Vec::new();
        if !transitions.is_empty() {
            parts.push(format!(
                "{n}/{} of its transitions fired",
                transitions.len()
            ));
            let missed: Vec<String> = transitions
                .iter()
                .filter(|t| !fired.contains(**t))
                .map(|t| (*t).to_string())
                .collect();
            if !missed.is_empty() {
                parts.push(format!("not fired: {}", missed.join(", ")));
            }
        }
        if every_step {
            parts.push("checked after every step".into());
        }
        if parts.is_empty() {
            let details = model
                .requirements
                .iter()
                .filter(|c| c.refines.contains(&r.id))
                .count();
            parts.push(if details > 0 {
                format!("through the {details} requirement(s) that detail it")
            } else {
                "nothing in the model meets it yet".into()
            });
        }
        out.push(format!("requirement \"{}\": {}", r.name, parts.join("; ")));
    }
    out
}
