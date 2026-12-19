//! The lift of a Rust source (step 18d): the reader's object, typed by the
//! Rust language model, through the back end the C and Python lifts share.

use std::sync::LazyLock;

use qed_model::target::{Idiom, StorageType, Target};

use crate::c::{self, Func};
use crate::units::*;
use crate::{File, Kind, Lifted, Refusal, Result, rust};

/// The Rust language model (`model/targets/rust.tuml`): its integer types,
/// and the idioms the Rust lifter reads (step 18d).
static RUST: LazyLock<Target> = LazyLock::new(|| {
    qed_model::tuml::target::parse(include_str!("../../../model/targets/rust.tuml"))
        .unwrap_or_else(|e| panic!("model/targets/rust.tuml: {e}"))
});

/// The Rust language model.
pub fn rust_language() -> &'static Target {
    &RUST
}

/// Rust's integer types wider than the 32 signed bits a model calculates in.
const RUST_WIDE: [&str; 8] = [
    "u32", "u64", "u128", "usize", "i64", "i128", "isize", "char",
];

/// Lift a Rust source (step 18d): the type in the state idiom becomes a
/// model and a binding. Ranges come from the Rust types, as the Rust
/// language model gives them; what the code leaves open is an assumption.
pub fn lift_rust(files: &[File<'_>]) -> Result<Lifted> {
    let f = files.last().ok_or_else(|| Refusal {
        file: String::new(),
        line: 1,
        message: "no Rust file".into(),
    })?;
    let refuse = |line: u32, message: String| Refusal {
        file: f.name.into(),
        line,
        message,
    };
    let listed = |i: Idiom| RUST.idioms.iter().any(|u| u.idiom == i);
    let toks = rust::tokens(f.text).map_err(|e| refuse(e.line, e.message))?;
    if !listed(Idiom::CompoundAssignments)
        && let Some(t) = toks
            .iter()
            .find(|t| matches!(&t.t, c::Tok::Op(o) if o == "+=" || o == "-="))
    {
        return Err(refuse(t.line, "a compound assignment, which the Rust language model does not list as an idiom: write the assignment in full".into()));
    }
    let mut low = rust::read(f.text).map_err(|e| refuse(e.line, e.message))?;
    if listed(Idiom::NamedConstants) {
        for func in &mut low.unit.funcs {
            let params = func.params.clone();
            c::substitute(&mut func.body, &low.defines, &params);
        }
    }
    let rust_type = |ty: &str| RUST.types.iter().find(|t| t.name == ty);
    let described = |ty: &str, t: &StorageType| {
        let sign = if t.signed { "signed" } else { "unsigned" };
        format!("{ty} ({sign} {} bits in the Rust language model)", t.bits)
    };
    let typed = |ty: &str, what: String, line: u32| -> Result<(Kind, Option<String>)> {
        if ty == "bool" {
            Ok((Kind::Bool, None))
        } else if let Some(t) = rust_type(ty) {
            Ok((
                Kind::Int(t.min, t.max),
                Some(format!(
                    "the range of {}, the Rust type of {what}",
                    described(ty, t)
                )),
            ))
        } else if RUST_WIDE.contains(&ty) {
            Err(refuse(
                line,
                format!(
                    "{what} is a {ty}: a fixed-size model stores integers within 32 signed bits; give it a narrower type"
                ),
            ))
        } else {
            Err(refuse(
                line,
                format!("{what} has the type {ty}, which is not lifted"),
            ))
        }
    };
    let field = |_: &str, fl: &c::Field| typed(&fl.ty, format!("the field {}", fl.name), fl.line);
    let param = |_: &str, func: &Func, pr: &c::Param| {
        typed(
            &pr.ty,
            format!("the parameter {} of {}", pr.name, func.name),
            func.line,
        )
    };
    let units = vec![(f.name.to_string(), low.unit.clone())];
    let mut lifted = lift_units(
        &units,
        f.name.to_string(),
        f.name.to_string(),
        &Typing {
            language: "Rust",
            step: "18d",
            field: &field,
            param: &param,
        },
    )?;
    lifted.binding.init = low.constructor.clone();
    // States are named by their path in the source (`Mode::Empty`).
    for st in &mut lifted.binding.states {
        st.constant = format!("{}::{}", low.state_enum, st.constant);
    }
    lifted.binding.structure = low.structure.clone();
    lifted.outside.extend(low.outside.iter().cloned());
    Ok(lifted)
}
