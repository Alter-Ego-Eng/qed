//! Validation of the transformation from the bounded view to procedures
//! (step 21a): on every model of the repository with a state machine that a
//! fixed-size target can hold, the tests derived from the model give the
//! same outcome, object and transition at every step when the event is run
//! as the machine says ([`Sim::fire`]) and as its procedure says
//! ([`Sim::perform`]).

use std::path::{Path, PathBuf};

use qed_cartridge_api::procedure::{self, Operator, Procedure, Value};
use qed_cartridge_api::rewrite;
use qed_model::tuml;
use qed_sim::{Limits, Sim, suite};

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");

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

/// Every model of the repository but the metamodels and target models.
fn all() -> Vec<PathBuf> {
    let mut files = Vec::new();
    for dir in ["model/domain", "model/fixtures", "model/sessions"] {
        models(&Path::new(ROOT).join(dir), &mut files);
    }
    files
}

const LIMITS: Limits = Limits {
    states: 300,
    tests: 400,
    combinations: 64,
    search: 2_000,
    walks: 40,
    walk_length: 40,
    seed: 1,
};

#[test]
fn procedures_agree_with_the_machine_on_every_model() {
    let files = all();
    let limits = LIMITS;
    let (mut classes, mut steps) = (0, 0);
    for f in &files {
        let text = std::fs::read_to_string(f).unwrap();
        let Ok(model) = tuml::parse(&text) else {
            continue;
        };
        let model = qed_model::lowering::lower(&model);
        let Ok(sims) = Sim::classes(&model) else {
            continue;
        };
        for sim in &sims {
            classes += 1;
            let procedures = sim.procedures().unwrap();
            for test in suite(sim, limits).tests {
                let (_, mut obj) = sim.init();
                for (n, step) in test.iter().enumerate() {
                    let fired = sim.fire(&obj, step);
                    let performed = sim.perform(&procedures[step.event], &obj, step);
                    assert_eq!(
                        fired,
                        performed,
                        "{}: {} at step {n} of {test:?}",
                        f.display(),
                        sim.name()
                    );
                    steps += 1;
                    obj = fired.1;
                }
            }
        }
    }
    assert!(classes >= 8, "only {classes} classes checked");
    assert!(steps > 10_000, "only {steps} steps checked");
}

/// The check is not vacuous: each kind of wrong procedure disagrees with the
/// machine on some model of the repository.
#[test]
fn wrong_procedures_are_caught() {
    type Mutation = fn(&mut Procedure);
    let mutations: [(&str, Mutation); 10] = [
        ("refused states", |p| p.refused.clear()),
        ("conditions", |p| {
            p.branches.iter_mut().for_each(|b| b.guarded = false);
        }),
        ("ranges", |p| {
            p.arguments.iter_mut().for_each(|a| a.range = None)
        }),
        ("targets", |p| {
            p.branches
                .iter_mut()
                .for_each(|b| b.target = b.source.clone());
        }),
        ("conditions' content", |p| {
            p.branches.iter_mut().for_each(|b| {
                if let Some(c) = &mut b.condition {
                    *c = Value::Unary {
                        operator: Operator::Not,
                        operand: Box::new(c.clone()),
                    };
                }
            });
        }),
        ("writes", |p| {
            p.branches.iter_mut().for_each(|b| b.writes.clear());
        }),
        ("written values", |p| {
            p.branches.iter_mut().for_each(|b| {
                b.writes.iter_mut().for_each(|w| {
                    w.value = Value::Binary {
                        operator: Operator::Add,
                        left: Box::new(w.value.clone()),
                        right: Box::new(Value::Constant { value: 1 }),
                    }
                })
            });
        }),
        ("list updates", |p| {
            p.branches.iter_mut().for_each(|b| b.updates.clear());
        }),
        ("calls", |p| {
            p.branches.iter_mut().for_each(|b| b.calls.clear());
        }),
        ("postconditions", |p| {
            p.branches.iter_mut().for_each(|b| {
                if let Some(c) = &mut b.afterwards {
                    *c = Value::Unary {
                        operator: Operator::Not,
                        operand: Box::new(c.clone()),
                    };
                }
            });
        }),
    ];
    let mut caught = [false; 10];
    for f in all() {
        let text = std::fs::read_to_string(&f).unwrap();
        let Ok(model) = tuml::parse(&text) else {
            continue;
        };
        let model = qed_model::lowering::lower(&model);
        let Ok(sims) = Sim::classes(&model) else {
            continue;
        };
        for sim in &sims {
            let tests = suite(sim, LIMITS).tests;
            for (k, (_, mutate)) in mutations.iter().enumerate() {
                let mut procedures = sim.procedures().unwrap();
                procedures.iter_mut().for_each(mutate);
                caught[k] |= tests.iter().any(|test| {
                    let (_, mut obj) = sim.init();
                    test.iter().any(|step| {
                        let fired = sim.fire(&obj, step);
                        let differs = sim.perform(&procedures[step.event], &obj, step) != fired;
                        obj = fired.1;
                        differs
                    })
                });
            }
        }
    }
    for ((what, _), c) in mutations.iter().zip(caught) {
        assert!(c, "wrong {what} not caught");
    }
}

/// Validation of the rewrite that unrolls lists (step 21d), which the
/// hardware target prints: on every model with lists, the unrolled
/// procedures give the same outcome, object and transition as the machine
/// at every step of the derived tests, and the unrolled rules hold exactly
/// when the model's do.
#[test]
fn unrolled_lists_agree_with_the_machine_on_every_model() {
    let (mut classes, mut steps) = (0, 0);
    for f in all() {
        let text = std::fs::read_to_string(&f).unwrap();
        let Ok(model) = tuml::parse(&text) else {
            continue;
        };
        let model = qed_model::lowering::lower(&model);
        let Ok(sims) = Sim::classes(&model) else {
            continue;
        };
        let caps = rewrite::capacities(&model);
        for sim in &sims {
            if !sim.class().values.iter().any(|v| v.capacity.is_some()) {
                continue;
            }
            classes += 1;
            let unrolled = sim.unrolled().unwrap();
            let rules: Vec<_> = sim
                .class()
                .class
                .invariants
                .iter()
                .map(|i| (i, rewrite::unroll(&caps, &procedure::lower(&i.expr))))
                .collect();
            for test in suite(sim, LIMITS).tests {
                let (_, mut obj) = sim.init();
                for (n, step) in test.iter().enumerate() {
                    let fired = sim.fire(&obj, step);
                    let performed = sim.perform(&unrolled[step.event], &obj, step);
                    assert_eq!(
                        fired,
                        performed,
                        "{}: {} at step {n} of {test:?}",
                        f.display(),
                        sim.name()
                    );
                    for (inv, v) in &rules {
                        assert_eq!(
                            sim.holds(&fired.1, v),
                            sim.holds_expr(&fired.1, &inv.expr),
                            "{}: rule {} unrolled",
                            f.display(),
                            inv.id
                        );
                    }
                    steps += 1;
                    obj = fired.1;
                }
            }
        }
    }
    assert!(classes >= 3, "only {classes} classes with lists checked");
    assert!(steps > 1_000, "only {steps} steps checked");
}

/// Each kind of wrong unrolling disagrees with the machine somewhere.
#[test]
fn wrong_unrollings_are_caught() {
    fn map(v: &mut Value, f: &impl Fn(&mut Value)) {
        f(v);
        match v {
            Value::Unary { operand, .. } => map(operand, f),
            Value::Binary { left, right, .. } => {
                map(left, f);
                map(right, f);
            }
            Value::Choice {
                condition,
                chosen,
                other,
            } => {
                map(condition, f);
                map(chosen, f);
                map(other, f);
            }
            _ => {}
        }
    }
    fn values(p: &mut Procedure, f: &impl Fn(&mut Value)) {
        for b in &mut p.branches {
            b.condition.iter_mut().for_each(|c| map(c, f));
            b.writes.iter_mut().for_each(|w| map(&mut w.value, f));
        }
    }
    type Mutation = fn(&mut Procedure);
    let mutations: [(&str, Mutation); 4] = [
        ("positions read beyond the count", |p| {
            values(p, &|v| {
                if let Value::Choice { condition, .. } = v {
                    **condition = Value::Truth { value: true };
                }
            });
        }),
        ("one position too few", |p| {
            values(p, &|v| {
                if let Value::Binary { left, .. } = v
                    && matches!(**left, Value::Choice { .. })
                {
                    **left = Value::Constant { value: 0 };
                }
            });
        }),
        ("stores without their condition", |p| {
            for b in &mut p.branches {
                b.stores.iter_mut().for_each(|s| s.when = None);
            }
        }),
        ("the count not stored", |p| {
            for b in &mut p.branches {
                b.stores.retain(|s| s.position.is_some());
            }
        }),
    ];
    let mut caught = [false; 4];
    for f in all() {
        let text = std::fs::read_to_string(&f).unwrap();
        let Ok(model) = tuml::parse(&text) else {
            continue;
        };
        let model = qed_model::lowering::lower(&model);
        let Ok(sims) = Sim::classes(&model) else {
            continue;
        };
        for sim in &sims {
            if !sim.class().values.iter().any(|v| v.capacity.is_some()) {
                continue;
            }
            let tests = suite(sim, LIMITS).tests;
            for (k, (_, mutate)) in mutations.iter().enumerate() {
                let mut procedures = sim.unrolled().unwrap();
                procedures.iter_mut().for_each(mutate);
                caught[k] |= tests.iter().any(|test| {
                    let (_, mut obj) = sim.init();
                    test.iter().any(|step| {
                        let fired = sim.fire(&obj, step);
                        let differs = sim.perform(&procedures[step.event], &obj, step) != fired;
                        obj = fired.1;
                        differs
                    })
                });
            }
        }
    }
    for ((what, _), c) in mutations.iter().zip(caught) {
        assert!(c, "wrong unrolling not caught: {what}");
    }
}
