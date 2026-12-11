//! `qed translate SOURCE.c --out DIR` (step 20a): translation through the
//! model. The hand-written C is lifted into a model and its binding
//! (`qed_translate`), the Lean gate checks the model, the tests derived
//! from the model run on the C through the binding, the embedded profile
//! generates C and `no_std` Rust from the model, and the same tests run on
//! the generated C. Nothing on the way is trusted by itself: the
//! translation is accepted when the tests agree on the source, the model
//! and the target. `DIR/report.md` lists the assumptions, the choices, what
//! stayed outside the model, and the conformance results.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use qed_cartridge_api::rust::snake;
use qed_model::{canonical, tuml};
use qed_sim::{Limits, Sim};
use qed_translate::File;

use crate::Result;
use crate::report::Format;

/// The C files of a source: the local headers it includes (from its
/// directory), then the source itself.
fn files_of(source: &Path) -> Result<Vec<(String, String)>> {
    let text = std::fs::read_to_string(source).map_err(|e| format!("{}: {e}", source.display()))?;
    let dir = source.parent().unwrap_or(Path::new("."));
    let mut out = Vec::new();
    for l in text.lines() {
        let Some(rest) = l.trim().strip_prefix("#include") else {
            continue;
        };
        let rest = rest.trim();
        if let Some(name) = rest.strip_prefix('"').and_then(|r| r.split('"').next()) {
            let path = dir.join(name);
            if path.is_file() {
                out.push((name.to_string(), std::fs::read_to_string(&path)?));
            }
        }
    }
    let name = source
        .file_name()
        .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
    out.push((name, text));
    Ok(out)
}

fn conformance(r: &std::result::Result<qed_sim::c::Report, String>) -> String {
    match r {
        Ok(r) => {
            let verdict = match &r.difference {
                None => "agrees with the model on every step".to_string(),
                Some(d) => format!(
                    "differs from the model after `{}`: model `{}`, code `{}`",
                    d.events.join("; "),
                    d.model,
                    d.code
                ),
            };
            format!(
                "{} tests, {} steps, {}/{} transitions fired: {verdict}",
                r.tests, r.steps, r.fired, r.transitions
            )
        }
        Err(e) => format!("not run: {e}"),
    }
}

pub fn run(source: &str, args: &[&str]) -> Result<()> {
    let out = match args {
        ["--out", dir] => PathBuf::from(dir),
        [] => PathBuf::from("translated"),
        _ => return Err("qed translate SOURCE.c [--out DIR]".into()),
    };
    let src = Path::new(source);
    let files = files_of(src)?;
    let lifted = qed_translate::lift(
        &files
            .iter()
            .map(|(n, t)| File { name: n, text: t })
            .collect::<Vec<_>>(),
    )?;
    std::fs::create_dir_all(&out)?;
    let name = snake(&lifted.binding.class);
    let model_file = out.join(format!("{name}.tuml"));
    let binding_file = out.join(format!("{name}.binding.json"));
    std::fs::write(&model_file, &lifted.model)?;
    std::fs::write(&binding_file, canonical::to_string(&lifted.binding)?)?;
    println!(
        "lifted {} into {} (binding: {})",
        source,
        model_file.display(),
        binding_file.display()
    );
    let model_path = model_file.to_string_lossy().into_owned();
    let mut report = format!(
        "# Translation of {source}\n\nThe C was lifted into [`{name}.tuml`]({name}.tuml); [`{name}.binding.json`]({name}.binding.json) maps the model onto the C.\n\n"
    );
    // The gate: a refusal is a finding about the source.
    let gate = crate::check(&model_path, Format::Text, &[]);
    if gate.is_err() {
        let _ = write!(
            report,
            "## Gate\n\nThe model does not pass the gate: each problem above is a finding about the C. An effect that can leave the range of its C type (`R.EffectRange`) does what the C language model says ({}), and the model cannot. Fix the C, or state the behaviour in the model, then translate again.\n",
            qed_translate::c_overflow()
        );
        std::fs::write(out.join("report.md"), &report)?;
        return Err("the lifted model does not pass the gate: nothing is generated (see the problems above)".into());
    }
    report.push_str("## Gate\n\nThe model passes the Lean gate.\n\n## Assumptions\n\nWhat the C leaves open, proposed from evidence and checked by the gate and by conformance on the C:\n\n");
    for a in &lifted.binding.assumptions {
        let _ = writeln!(
            report,
            "- `{}`: {}; evidence: {}",
            a.element, a.says, a.evidence
        );
    }
    if lifted.binding.assumptions.is_empty() {
        report.push_str("- none\n");
    }
    report.push_str("\n## Choices\n\n");
    // Fields the C reuses, split into one attribute per meaning (step 20c).
    let mut split = false;
    for f in &lifted.binding.attributes {
        if f.states.is_empty()
            || lifted
                .binding
                .attributes
                .iter()
                .find(|g| g.field == f.field)
                .is_some_and(|g| g.attribute != f.attribute)
        {
            continue;
        }
        split = true;
        let parts: Vec<String> = lifted
            .binding
            .attributes
            .iter()
            .filter(|g| g.field == f.field)
            .map(|g| format!("`{}` (held in {})", g.attribute, g.states.join(", ")))
            .collect();
        let _ = writeln!(
            report,
            "- In the model: the C reuses the field `{}` for unrelated values; it is split into {}. Review the names.",
            f.field,
            parts.join(" and ")
        );
    }
    if !split {
        report.push_str("- In the model: none (no field was split).\n");
    }
    report.push_str("- In the profile: the embedded profile's targets and their rewrites (`model/targets/c.tuml`, `model/targets/rust.tuml`).\n\n## Outside the model\n\n- Nothing: every function of the object was lifted.\n\n## Conformance\n\n");
    // The source, through its binding.
    let text = std::fs::read_to_string(&model_file)?;
    let model = tuml::parse(&text).map_err(|e| format!("{model_path}: {e}"))?;
    let sims = Sim::classes(&model)?;
    let sim = sims
        .first()
        .ok_or("the lifted model has no class with a state machine")?;
    let dir = src.parent().unwrap_or(Path::new("."));
    let dir = if dir.as_os_str().is_empty() {
        Path::new(".")
    } else {
        dir
    };
    let on_source = qed_sim::c::conform_foreign(sim, dir, &lifted.binding, Limits::default());
    let line = conformance(&on_source);
    println!("source C: {line}");
    let _ = writeln!(report, "- The source C: {line}.");
    // The target, generated from the model.
    let generated = out.join("generated");
    crate::generate(
        "embedded",
        Some(&model_path),
        Some(&generated.to_string_lossy()),
        false,
    )?;
    println!("generated C and no_std Rust into {}", generated.display());
    let on_target = qed_sim::c::conform(
        sim,
        &generated.join("c-embedded"),
        &snake(&model.name),
        Limits::default(),
    );
    let line = conformance(&on_target);
    println!("generated C: {line}");
    let _ = writeln!(report, "- The generated C: {line}.");
    report.push_str("- The generated `no_std` Rust comes from the same model by the same procedures as the C; it is checked by its own tests (`scripts/check-embedded.sh`), not yet back to back.\n");
    std::fs::write(out.join("report.md"), &report)?;
    println!("report: {}", out.join("report.md").display());
    let differs = |r: &std::result::Result<qed_sim::c::Report, String>| !matches!(r, Ok(r) if r.difference.is_none());
    if differs(&on_source) || differs(&on_target) {
        return Err("the translation is not accepted: the tests do not agree on the source, the model and the target".into());
    }
    println!("the translation is accepted: the source, the model and the target agree");
    Ok(())
}
