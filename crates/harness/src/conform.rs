//! `qed conform DIR --model MODEL`: does the embedded C in DIR (as
//! generated, or edited) behave as the model? Tests derived from the model
//! (`qed-sim`: boundary values, a search over reachable objects, a search
//! toward every transition, random walks) run on the model's interpreter
//! and on the C, compiled with a driver; every step must agree: outcome,
//! state and every value (roadmap step 18d, back-to-back testing).
//! `--binding FILE`: hand-written C, through the binding `qed translate`
//! wrote (step 20a): its own functions, fields and constants.

use std::path::Path;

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
    for sim in &sims {
        let r = match &binding {
            Some(b) => qed_sim::c::conform_foreign(sim, base, b, Limits::default())?,
            None => qed_sim::c::conform(sim, &dir, &prefix, Limits::default())?,
        };
        println!(
            "{}: {} tests, {} steps, {}/{} transitions fired",
            sim.name(),
            r.tests,
            r.steps,
            r.fired,
            r.transitions
        );
        match r.difference {
            None => println!("{}: the C behaves as the model on every step", sim.name()),
            Some(d) => {
                differ = true;
                println!("{}: the C differs from the model after:", sim.name());
                for e in &d.events {
                    println!("  {e}");
                }
                println!("  model: {}\n  C:     {}", d.model, d.code);
                println!(
                    "  (each line: outcome, state index, then every value in the order of the class)"
                );
            }
        }
    }
    if differ {
        return Err("the C does not conform to the model".into());
    }
    Ok(())
}
