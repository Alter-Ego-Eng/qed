//! The simulator checks every postcondition after a step: an effect that
//! contradicts one (in a model that did not pass the gate) breaks the step.

use qed_cartridge_api::targets::Outcome;
use qed_model::tuml;
use qed_sim::{Sim, Step};

fn run(model: &str) -> Vec<Outcome> {
    let m = tuml::parse(model).unwrap();
    let sims = Sim::classes(&m).unwrap();
    let sim = &sims[0];
    let names: Vec<String> = sim.events().into_iter().map(|e| e.0).collect();
    let step = |name: &str, args: Vec<i64>| Step {
        event: names.iter().position(|n| n == name).unwrap(),
        args,
        results: Vec::new(),
    };
    let (_, mut obj) = sim.init();
    let mut out = Vec::new();
    for s in [
        step("program", vec![100, 1000]),
        step("start", vec![]),
        step("tick", vec![10]),
    ] {
        let (o, next, _) = sim.fire(&obj, &s);
        out.push(o);
        obj = next;
    }
    out
}

#[test]
fn a_broken_postcondition_breaks_the_step() {
    let pump = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../model/domain/pump.tuml"),
    )
    .unwrap();
    assert!(pump.contains("afterwards the delivered plus the remaining"));
    assert_eq!(run(&pump), vec![Outcome::Ok; 3]);
    let broken = pump.replacen(
        "set the remaining to the remaining minus the dose and",
        "set the remaining to the remaining minus the dose minus 1 and",
        1,
    );
    assert_ne!(broken, pump);
    assert_eq!(
        run(&broken),
        vec![Outcome::Ok, Outcome::Ok, Outcome::RuleBroken]
    );
}
