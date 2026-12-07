//! `qed`: the harness command line.

use std::process::ExitCode;

use qed_model::{
    canonical,
    ir::{Diagnostic, Model, Severity},
    tuml,
};

const USAGE: &str = "\
usage:
  qed parse FILE.tuml       print the canonical IR JSON of a model
  qed fmt FILE.tuml...      rewrite models in canonical form
  qed fmt --check FILE...   fail if any model is not in canonical form
  qed ir fmt FILE           rewrite an IR JSON file in canonical form
  qed ir check-fmt FILE...  fail if any IR JSON file is not canonical
  qed ir compact FILE       print an IR JSON file compactly with sorted keys
  qed gen PROFILE [--check] generate artifacts for profiles/PROFILE.toml
                            (--check: fail if committed output differs)
  qed check FILE [--json]   run the Lean verification gate on a model
                            (.tuml or IR JSON); exit 1 if any error
  qed apply MODEL.tuml PATCH.tpatch [--dry-run] [--json] [--review FILE.md]
                            apply a patch, run the gate, and rewrite the
                            model only if the gate passes (--dry-run: print
                            the patched model instead of writing it;
                            --review: write the review page of the change)
  qed render MODEL          print the documentation page of a model
                            (Markdown with Mermaid diagrams)
  qed diff OLD NEW [--json] print the review page of a change: every changed
                            element, and diagrams before and after
  qed context MODEL [--detail structure|summary|full]
                            print the model as an LLM should see it: without
                            descriptions, with their first sentence, or in full
  qed grammar model|patch [--format ebnf|gbnf|lark] [--vocabulary MODEL.tuml]
                            print the grammar for constrained decoding; with a
                            vocabulary, patch targets must be the model's names
  qed schema                print the JSON Schema of the IR
  qed cartridges            list registered cartridges
";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let result = match args.as_slice() {
        ["parse", file] => parse(file),
        ["fmt", "--check", files @ ..] if !files.is_empty() => fmt(files, true),
        ["fmt", files @ ..] if !files.is_empty() => fmt(files, false),
        ["ir", "fmt", file] => ir_fmt(file),
        ["ir", "check-fmt", files @ ..] if !files.is_empty() => ir_check_fmt(files),
        ["ir", "compact", file] => ir_compact(file),
        ["gen", profile] => generate(profile, false),
        ["gen", profile, "--check"] => generate(profile, true),
        ["apply", model, patch, flags @ ..] => match apply_flags(flags) {
            Some((dry_run, json, review)) => apply(model, patch, dry_run, json, review),
            None => {
                eprint!("{USAGE}");
                return ExitCode::from(2);
            }
        },
        ["render", file] => render_page(file),
        ["diff", old, new] => diff(old, new, false),
        ["diff", old, new, "--json"] => diff(old, new, true),
        ["grammar", start, flags @ ..] => grammar(start, flags),
        ["context", file] => context(file, "full"),
        ["context", file, "--detail", level] => context(file, level),
        ["check", file] => check(file, false),
        ["check", file, "--json"] => check(file, true),
        ["schema"] => canonical::ir_schema()
            .map(|s| print!("{s}"))
            .map_err(Into::into),
        ["cartridges"] => {
            for c in qed_codegen::registry() {
                println!("{}\t{}\t{}", c.id(), c.version(), c.profiles().join(","));
            }
            Ok(())
        }
        _ => {
            eprint!("{USAGE}");
            return ExitCode::from(2);
        }
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) if e.is::<Rejected>() => ExitCode::FAILURE,
        Err(e) => {
            eprintln!("qed: {e}");
            ExitCode::FAILURE
        }
    }
}

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn ir_fmt(file: &str) -> Result<()> {
    let text = std::fs::read_to_string(file)?;
    std::fs::write(file, canonical::reformat::<Model>(&text)?)?;
    Ok(())
}

fn ir_check_fmt(files: &[&str]) -> Result<()> {
    let mut bad = Vec::new();
    for file in files {
        let text = std::fs::read_to_string(file)?;
        if canonical::reformat::<Model>(&text)? != text {
            bad.push(*file);
        }
    }
    if bad.is_empty() {
        Ok(())
    } else {
        Err(format!("not canonical: {}", bad.join(", ")).into())
    }
}

fn ir_compact(file: &str) -> Result<()> {
    let model: Model = canonical::from_str(&std::fs::read_to_string(file)?)?;
    println!("{}", serde_json::to_string(&serde_json::to_value(&model)?)?);
    Ok(())
}

fn parse(file: &str) -> Result<()> {
    let model = tuml::parse(&std::fs::read_to_string(file)?).map_err(|e| format!("{file}: {e}"))?;
    print!("{}", canonical::to_string(&model)?);
    Ok(())
}

fn fmt(files: &[&str], check: bool) -> Result<()> {
    let mut bad = Vec::new();
    for file in files {
        let text = std::fs::read_to_string(file)?;
        let model = tuml::parse(&text).map_err(|e| format!("{file}: {e}"))?;
        let printed = tuml::print(&model).map_err(|e| format!("{file}: {e}"))?;
        if printed != text {
            if check {
                bad.push(*file);
            } else {
                std::fs::write(file, printed)?;
            }
        }
    }
    if bad.is_empty() {
        Ok(())
    } else {
        Err(format!("not in canonical form: {}", bad.join(", ")).into())
    }
}

/// The part of a profile that generation needs today.
#[derive(serde::Deserialize)]
struct Profile {
    name: String,
    model: Option<String>,
    output: Option<String>,
    cartridges: Vec<String>,
}

fn generate(profile: &str, check: bool) -> Result<()> {
    let path = format!("profiles/{profile}.toml");
    let p: Profile =
        toml::from_str(&std::fs::read_to_string(&path)?).map_err(|e| format!("{path}: {e}"))?;
    let (Some(model_path), Some(output)) = (p.model, p.output) else {
        return Err(format!(
            "{path}: profile `{}` has no model and output yet (MDA lowering is build step 7)",
            p.name
        )
        .into());
    };
    let model = tuml::parse(&std::fs::read_to_string(&model_path)?)
        .map_err(|e| format!("{model_path}: {e}"))?;
    let mut stale = Vec::new();
    for id in &p.cartridges {
        let cartridge = qed_codegen::find(id).ok_or_else(|| format!("unknown cartridge `{id}`"))?;
        let mut out = qed_cartridge_api::Emitter::default();
        cartridge.generate(
            &qed_cartridge_api::Input {
                model: &model,
                profile,
            },
            &mut out,
        )?;
        for (rel, contents) in out.files() {
            let target = std::path::Path::new(&output).join(rel);
            let same = std::fs::read_to_string(&target).is_ok_and(|old| old == *contents);
            if check {
                if !same {
                    stale.push(target.display().to_string());
                }
            } else if !same {
                if let Some(dir) = target.parent() {
                    std::fs::create_dir_all(dir)?;
                }
                std::fs::write(&target, contents)?;
                println!("wrote {}", target.display());
            }
        }
    }
    if stale.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "not up to date (run `qed gen {profile}`): {}",
            stale.join(", ")
        )
        .into())
    }
}

/// The gate rejected the model; diagnostics are already printed.
#[derive(Debug)]
struct Rejected;

impl std::fmt::Display for Rejected {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("model rejected by the gate")
    }
}

impl std::error::Error for Rejected {}

/// The Lean gate executable: `$QED_CHECK`, the in-tree build, or `qed-check` on `PATH`.
fn gate_command() -> std::path::PathBuf {
    if let Some(p) = std::env::var_os("QED_CHECK") {
        return p.into();
    }
    let local = std::path::Path::new("lean/.lake/build/bin/qed-check");
    if local.exists() {
        return local.into();
    }
    "qed-check".into()
}

fn load_model(file: &str) -> Result<Model> {
    let text = std::fs::read_to_string(file)?;
    if file.ends_with(".tuml") {
        Ok(tuml::parse(&text).map_err(|e| format!("{file}: {e}"))?)
    } else {
        Ok(canonical::from_str(&text)?)
    }
}

fn check(file: &str, json: bool) -> Result<()> {
    let diagnostics = run_gate(&load_model(file)?)?;
    report(&diagnostics, json)
}

/// Print diagnostics; `Rejected` if any is an error.
fn report(diagnostics: &[Diagnostic], json: bool) -> Result<()> {
    if json {
        println!("{}", serde_json::to_string_pretty(diagnostics)?);
    } else {
        print!("{}", render(diagnostics));
    }
    if diagnostics.iter().any(|d| d.severity == Severity::Error) {
        return Err(Rejected.into());
    }
    Ok(())
}

/// Apply a patch, then run the gate; write the canonical model only if both succeed.
/// `--dry-run`, `--json` and `--review FILE`, in any order.
fn apply_flags<'a>(flags: &[&'a str]) -> Option<(bool, bool, Option<&'a str>)> {
    let (mut dry_run, mut json, mut review) = (false, false, None);
    let mut it = flags.iter();
    while let Some(f) = it.next() {
        match *f {
            "--dry-run" => dry_run = true,
            "--json" => json = true,
            "--review" => review = Some(*it.next()?),
            _ => return None,
        }
    }
    Some((dry_run, json, review))
}

fn render_page(file: &str) -> Result<()> {
    println!("{}", qed_review::document(&load_model(file)?)?);
    Ok(())
}

fn diff(old: &str, new: &str, json: bool) -> Result<()> {
    let (old, new) = (load_model(old)?, load_model(new)?);
    if json {
        let changes: Vec<_> = qed_review::diff(&old, &new)?
            .iter()
            .map(qed_review::Change::to_json)
            .collect();
        println!("{}", serde_json::to_string_pretty(&changes)?);
    } else {
        println!("{}", qed_review::review(&old, &new)?);
    }
    Ok(())
}

fn apply(
    model_file: &str,
    patch_file: &str,
    dry_run: bool,
    json: bool,
    review: Option<&str>,
) -> Result<()> {
    let model_text = std::fs::read_to_string(model_file)?;
    let patch_text = std::fs::read_to_string(patch_file)?;
    let model = tuml::apply(&model_text, &patch_text).map_err(|e| {
        let file = if e.pos.patch { patch_file } else { model_file };
        format!("{file}: {e}")
    })?;
    let diagnostics = run_gate(&model)?;
    if diagnostics.iter().any(|d| d.severity == Severity::Error) {
        eprintln!("qed: the patched model does not pass the gate; {model_file} is unchanged");
        return report(&diagnostics, json);
    }
    if let Some(page) = review {
        let before = tuml::parse(&model_text).map_err(|e| format!("{model_file}: {e}"))?;
        std::fs::write(page, format!("{}\n", qed_review::review(&before, &model)?))?;
    }
    let text = tuml::print(&model)?;
    if dry_run {
        print!("{text}");
    } else {
        std::fs::write(model_file, text)?;
        if !json {
            println!("qed: patch applied; the model passes the gate");
        }
    }
    if json {
        println!("{}", serde_json::to_string_pretty(&diagnostics)?);
    }
    Ok(())
}

/// Run the Lean gate on a model and return its diagnostics.
fn run_gate(model: &Model) -> Result<Vec<Diagnostic>> {
    let ir = std::env::temp_dir().join(format!("qed-check-{}.ir.json", std::process::id()));
    std::fs::write(&ir, canonical::to_string(model)?)?;
    let gate = gate_command();
    let output = std::process::Command::new(&gate).arg(&ir).output();
    let _ = std::fs::remove_file(&ir);
    let output = output.map_err(|e| format!("cannot run the Lean gate {}: {e}", gate.display()))?;
    if output.status.code() == Some(2) {
        return Err(format!(
            "the Lean gate failed: {}",
            String::from_utf8_lossy(&output.stderr)
        )
        .into());
    }
    let stdout = String::from_utf8(output.stdout)?;
    Ok(serde_json::from_str(&stdout)?)
}

/// Human-readable report: one block per diagnostic, then a summary line.
fn render(diagnostics: &[Diagnostic]) -> String {
    let mut out = String::new();
    for d in diagnostics {
        let level = match d.severity {
            Severity::Error => "error",
            Severity::Warning => "warning",
        };
        out += &format!("{level}[{}] {}: {}\n", d.rule, d.element, d.message);
        if let Some(h) = &d.hint {
            out += &format!("  hint: {h}\n");
        }
    }
    let errors = diagnostics
        .iter()
        .filter(|d| d.severity == Severity::Error)
        .count();
    out += &match errors {
        0 => "qed: the model passes the gate\n".to_string(),
        1 => "1 error\n".to_string(),
        n => format!("{n} errors\n"),
    };
    out
}

fn context(file: &str, level: &str) -> Result<()> {
    let detail = match level {
        "structure" => tuml::Detail::Structure,
        "summary" => tuml::Detail::Summary,
        "full" => tuml::Detail::Full,
        other => {
            return Err(
                format!("unknown detail level {other:?}: use structure, summary or full").into(),
            );
        }
    };
    print!("{}", tuml::print_with(&load_model(file)?, detail)?);
    Ok(())
}

fn grammar(start: &str, flags: &[&str]) -> Result<()> {
    use qed_model::grammar::{self, Start};
    let start = match start {
        "model" => Start::Model,
        "patch" => Start::Patch,
        other => return Err(format!("unknown start symbol {other:?}: use model or patch").into()),
    };
    let (mut format, mut vocabulary) = ("ebnf", None);
    let mut rest = flags.iter();
    while let Some(flag) = rest.next() {
        match (*flag, rest.next()) {
            ("--format", Some(f)) => format = f,
            ("--vocabulary", Some(file)) => vocabulary = Some(load_model(file)?),
            _ => return Err(format!("unexpected argument {flag:?}").into()),
        }
    }
    let rules = grammar::rules(start, vocabulary.as_ref());
    let text = match format {
        "ebnf" => grammar::ebnf(&rules),
        "gbnf" => grammar::gbnf(&rules),
        "lark" => grammar::lark(&rules),
        other => return Err(format!("unknown format {other:?}: use ebnf, gbnf or lark").into()),
    };
    print!("{text}");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn diag(severity: Severity, hint: Option<&str>) -> Diagnostic {
        Diagnostic {
            element: "Order.Lifecycle.Shipped".into(),
            rule: "SM.Reachable".into(),
            severity,
            message: "state Shipped cannot be reached from the initial state".into(),
            hint: hint.map(Into::into),
        }
    }

    #[test]
    fn renders_clean_model() {
        assert_eq!(render(&[]), "qed: the model passes the gate\n");
    }

    #[test]
    fn renders_errors_with_hints_and_counts_only_errors() {
        let out = render(&[
            diag(
                Severity::Error,
                Some("add a transition that ends in Shipped"),
            ),
            diag(Severity::Warning, None),
        ]);
        assert_eq!(
            out,
            "error[SM.Reachable] Order.Lifecycle.Shipped: state Shipped cannot be reached from the initial state\n  \
             hint: add a transition that ends in Shipped\n\
             warning[SM.Reachable] Order.Lifecycle.Shipped: state Shipped cannot be reached from the initial state\n\
             1 error\n"
        );
    }
}
