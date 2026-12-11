//! Procedures (step 21a): what each event of a bounded class does,
//! independent of the language that writes it. The shape is generated from
//! `model/self/procedure.tuml`; the transformation from the bounded view is
//! written in qed itself (`model/transformations/procedures.tuml`) and run by
//! `qed_transform`. It decides the meaning of an event once:
//!
//! 1. every parameter with a range is checked first (out of range);
//! 2. the branches are the event's transitions, tried in order: the first
//!    whose source is the object's state and whose condition holds is taken;
//! 3. when none is taken, the event is refused in the states where every
//!    transition on it has a condition, and not allowed in every other;
//! 4. a branch reads the object as it was before the event, and its result
//!    is kept only if the ranges and the rules hold (rule broken otherwise).
//!
//! The C, `no_std` Rust and SystemVerilog cartridges print procedures;
//! `qed-sim` interprets them back to back with the model, on every model.
//! [`oracle`] is the same transformation written by hand in Rust, kept only
//! to test the one written in qed.

use std::sync::LazyLock;

use qed_model::ir::Model;
use qed_model::target::Target;
use qed_model::transformation::Transformation;
use qed_model::tuml;

pub use qed_model::procedure::{Argument, Bounds, Branch, Machine, Procedure, Procedures};

use crate::CartridgeError;
use crate::bounded::{self, BoundedClass};

/// The transformation and its metamodels: Bounded and Qed, then Procedure.
struct Compiled {
    t: Transformation,
    bounded: Model,
    qed: Model,
    procedure: Model,
}

static COMPILED: LazyLock<Compiled> = LazyLock::new(|| {
    let meta = |name: &str, text: &str| {
        tuml::parse(text).unwrap_or_else(|e| panic!("model/self/{name}.tuml: {e}"))
    };
    Compiled {
        t: tuml::transformation::parse(include_str!(
            "../../../model/transformations/procedures.tuml"
        ))
        .unwrap_or_else(|e| panic!("model/transformations/procedures.tuml: {e}")),
        bounded: meta("bounded", include_str!("../../../model/self/bounded.tuml")),
        qed: meta("qed", include_str!("../../../model/self/qed.tuml")),
        procedure: meta(
            "procedure",
            include_str!("../../../model/self/procedure.tuml"),
        ),
    }
});

/// The procedures of a model for a target, or the first construct the target
/// cannot store.
pub fn procedures(model: &Model, target: &Target) -> Result<Procedures, CartridgeError> {
    let view = bounded::view(model, target)?;
    let c = &*COMPILED;
    let json = |v: serde_json::Result<serde_json::Value>| {
        v.map_err(|e| CartridgeError::Transformation(e.to_string()))
    };
    let out = qed_transform::run(
        &c.t,
        &[&c.bounded, &c.qed],
        &c.procedure,
        &[
            json(serde_json::to_value(&view))?,
            json(serde_json::to_value(model))?,
        ],
    )
    .map_err(CartridgeError::Transformation)?;
    serde_json::from_value(out).map_err(|e| CartridgeError::Transformation(e.to_string()))
}

/// The procedures of one class with a state machine.
pub fn machine(
    model: &Model,
    target: &Target,
    c: &BoundedClass<'_>,
) -> Result<Option<Machine>, CartridgeError> {
    Ok(procedures(model, target)?
        .machines
        .into_iter()
        .find(|m| m.class == c.class.id))
}

/// Whether the event can be refused: in a refused state, or by a call.
pub fn refusable(p: &Procedure) -> bool {
    p.calls_refuse || !p.refused.is_empty()
}

/// The argument of a parameter, by name.
pub fn argument<'p>(p: &'p Procedure, name: &str) -> Option<&'p Argument> {
    p.arguments.iter().find(|a| a.name == name)
}

/// The same transformation written by hand in Rust: the oracle that the one
/// written in qed is tested against, on every model of the repository.
pub mod oracle {
    use std::collections::BTreeSet;

    use super::{Argument, Bounds, Branch, Machine, Procedure, Procedures};

    use qed_model::ir::Model;
    use qed_model::target::Target;

    use crate::CartridgeError;
    use crate::bounded::{self, BoundedClass, Event};

    /// The procedure of one event.
    pub fn procedure(e: &Event<'_>) -> Procedure {
        let arguments = e
            .params
            .iter()
            .map(|p| Argument {
                name: p.name.clone(),
                read: e.uses(p),
                range: p.range.as_ref().map(|r| Bounds {
                    min: r.min,
                    max: r.max,
                }),
            })
            .collect();
        let branches = e
            .transitions
            .iter()
            .map(|t| Branch {
                transition: t.id.clone(),
                source: t.source.clone(),
                target: t.target.clone(),
                guarded: t.guard.is_some(),
            })
            .collect::<Vec<_>>();
        // States with a guarded branch and no unguarded one, in the order of
        // their first branch.
        let unguarded: BTreeSet<&str> = branches
            .iter()
            .filter(|b| !b.guarded)
            .map(|b| b.source.as_str())
            .collect();
        let mut refused: Vec<String> = Vec::new();
        for b in &branches {
            if b.guarded && !unguarded.contains(b.source.as_str()) && !refused.contains(&b.source) {
                refused.push(b.source.clone());
            }
        }
        Procedure {
            event: e.name.clone(),
            arguments,
            branches,
            refused,
            calls_refuse: e
                .transitions
                .iter()
                .any(|t| t.calls.iter().any(|c| c.refuse)),
        }
    }

    /// The procedures of a class with a state machine.
    pub fn machine(c: &BoundedClass<'_>) -> Option<Machine> {
        let m = c.machine?;
        Some(Machine {
            class: c.class.id.clone(),
            machine: m.id.clone(),
            procedures: c.events.iter().map(procedure).collect(),
        })
    }

    /// The procedures of a model for a target, or the first construct the target
    /// cannot store.
    pub fn procedures(model: &Model, target: &Target) -> Result<Procedures, CartridgeError> {
        let classes = bounded::classes(model, target)?;
        Ok(Procedures {
            model: model.name.clone(),
            target: target.name.clone(),
            machines: classes.iter().filter_map(machine).collect(),
        })
    }
}
