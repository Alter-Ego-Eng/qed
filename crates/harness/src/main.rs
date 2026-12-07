//! `qed`: the harness command line.

use std::process::ExitCode;

mod report;

use qed_model::{
    canonical,
    ir::{Diagnostic, Model, Severity},
    tuml,
};
use report::{Format, Sources};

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
  qed check FILE [--format text|json|markdown]
                            run the Lean verification gate on a model
                            (.tuml or IR JSON; *.psm.json: the platform gate);
                            exit 1 if any error. Each problem points at its
                            line (--json = --format json)
  qed apply MODEL.tuml PATCH.tpatch [--dry-run] [--format F] [--review FILE.md]
                            apply a patch, run the gate, and rewrite the
                            model only if the gate passes (--dry-run: print
                            the patched model instead of writing it;
                            --review: write the review page of the change)
  qed lower MODEL --profile NAME [--format json|markdown]
                            run the gate, lower the model for
                            profiles/NAME.toml to its platform-specific model,
                            and run the platform gate on the result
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
  qed schema [--platform]   print the JSON Schema of the IR (or of the
                            platform-specific model)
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
        ["apply", model, patch, flags @ ..] => match parse_flags(flags) {
            Some(f) => apply(model, patch, f),
            None => {
                eprint!("{USAGE}");
                return ExitCode::from(2);
            }
        },
        ["render", file] => render_page(file),
        ["lower", file, "--profile", profile] => lower(file, profile, "json"),
        ["lower", file, "--profile", profile, "--format", format] => lower(file, profile, format),
        ["diff", old, new] => diff(old, new, false),
        ["diff", old, new, "--json"] => diff(old, new, true),
        ["grammar", start, flags @ ..] => grammar(start, flags),
        ["context", file] => context(file, "full"),
        ["context", file, "--detail", level] => context(file, level),
        ["check", file, flags @ ..] => match parse_flags(flags) {
            Some(Flags {
                dry_run: false,
                review: None,
                format,
            }) => check(file, format),
            _ => {
                eprint!("{USAGE}");
                return ExitCode::from(2);
            }
        },
        ["schema"] => canonical::ir_schema()
            .map(|s| print!("{s}"))
            .map_err(Into::into),
        ["schema", "--platform"] => canonical::platform_schema()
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

/// Canonical form of an IR file: a platform model for `*.psm.json`, a domain
/// model otherwise.
fn reformat(file: &str, text: &str) -> Result<String> {
    Ok(if file.ends_with(".psm.json") {
        canonical::reformat::<qed_model::psm::Platform>(text)?
    } else {
        canonical::reformat::<Model>(text)?
    })
}

fn ir_fmt(file: &str) -> Result<()> {
    let text = std::fs::read_to_string(file)?;
    std::fs::write(file, reformat(file, &text)?)?;
    Ok(())
}

fn ir_check_fmt(files: &[&str]) -> Result<()> {
    let mut bad = Vec::new();
    for file in files {
        let text = std::fs::read_to_string(file)?;
        if reformat(file, &text)? != text {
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
    let text = std::fs::read_to_string(file)?;
    let value = if file.ends_with(".psm.json") {
        serde_json::to_value(canonical::from_str::<qed_model::psm::Platform>(&text)?)?
    } else {
        serde_json::to_value(canonical::from_str::<Model>(&text)?)?
    };
    println!("{}", serde_json::to_string(&value)?);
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

/// Generate the artifacts of a self-hosting profile (its metamodels).
fn generate(profile: &str, check: bool) -> Result<()> {
    let path = format!("profiles/{profile}.toml");
    let p = load_profile(profile)?;
    let Some(output) = p.output else {
        return Err(format!(
            "{path}: profile `{}` has no models and output; domain generation reads a model (`qed lower`)",
            p.name
        )
        .into());
    };
    let mut stale = Vec::new();
    for model_path in &p.models {
        let model = tuml::parse(&std::fs::read_to_string(model_path)?)
            .map_err(|e| format!("{model_path}: {e}"))?;
        for id in &p.cartridges {
            let cartridge =
                qed_codegen::find(id).ok_or_else(|| format!("unknown cartridge `{id}`"))?;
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

fn check(file: &str, format: Format) -> Result<()> {
    if file.ends_with(".psm.json") {
        let platform: qed_model::psm::Platform =
            canonical::from_str(&std::fs::read_to_string(file)?)?;
        return report(&run_platform_gate(&platform)?, &Sources::default(), format);
    }
    if file.ends_with(".tuml") {
        let text = std::fs::read_to_string(file)?;
        let (model, map) = tuml::parse_located(&text).map_err(|e| format!("{file}: {e}"))?;
        let sources = Sources {
            model: Some((file, &text)),
            patch: None,
            map: Some(&map),
        };
        report(&run_gate(&model)?, &sources, format)
    } else {
        report(&run_gate(&load_model(file)?)?, &Sources::default(), format)
    }
}

/// Print diagnostics; `Rejected` if any is an error.
fn report(diagnostics: &[Diagnostic], sources: &Sources<'_>, format: Format) -> Result<()> {
    let locations: Vec<_> = diagnostics.iter().map(|d| sources.locate(d)).collect();
    match format {
        Format::Text => print!("{}", report::text(diagnostics, &locations)),
        Format::Json => println!(
            "{}",
            serde_json::to_string_pretty(&report::json(diagnostics, &locations))?
        ),
        Format::Markdown => print!("{}", report::markdown(diagnostics, &locations)),
    }
    if diagnostics.iter().any(|d| d.severity == Severity::Error) {
        return Err(Rejected.into());
    }
    Ok(())
}

/// Apply a patch, then run the gate; write the canonical model only if both succeed.
/// Options of `check` and `apply`, in any order: `--dry-run`, `--review FILE`,
/// `--json` (the same as `--format json`), `--format text|json|markdown`.
struct Flags<'a> {
    dry_run: bool,
    review: Option<&'a str>,
    format: Format,
}

fn parse_flags<'a>(flags: &[&'a str]) -> Option<Flags<'a>> {
    let mut out = Flags {
        dry_run: false,
        review: None,
        format: Format::Text,
    };
    let mut it = flags.iter();
    while let Some(f) = it.next() {
        match *f {
            "--dry-run" => out.dry_run = true,
            "--json" => out.format = Format::Json,
            "--format" => out.format = Format::parse(it.next()?)?,
            "--review" => out.review = Some(*it.next()?),
            _ => return None,
        }
    }
    Some(out)
}

fn load_profile(name: &str) -> Result<qed_mda::Profile> {
    let path = format!("profiles/{name}.toml");
    let text = std::fs::read_to_string(&path).map_err(|e| format!("{path}: {e}"))?;
    Ok(qed_mda::Profile::parse(&text).map_err(|e| format!("{path}: {e}"))?)
}

fn lower(file: &str, profile: &str, format: &str) -> Result<()> {
    if !["json", "markdown"].contains(&format) {
        return Err(format!("unknown format {format:?}: use json or markdown").into());
    }
    let profile = load_profile(profile)?;
    // Only a model that passes the gate is lowered.
    let text = std::fs::read_to_string(file)?;
    let (model, map) = if file.ends_with(".tuml") {
        let (m, map) = tuml::parse_located(&text).map_err(|e| format!("{file}: {e}"))?;
        (m, Some(map))
    } else {
        (canonical::from_str(&text)?, None)
    };
    let diagnostics = run_gate(&model)?;
    if diagnostics.iter().any(|d| d.severity == Severity::Error) {
        eprintln!("qed: the model does not pass the gate, so it is not lowered");
        let sources = Sources {
            model: Some((file, &text)),
            patch: None,
            map: map.as_ref(),
        };
        return report(&diagnostics, &sources, Format::Text);
    }
    let platform = qed_mda::lower(&model, &profile).map_err(|e| format!("{file}: {e}"))?;
    // The platform gate checks the result independently of the lowering:
    // a profile cannot weaken security by design without being stopped.
    let diagnostics = run_platform_gate(&platform)?;
    if diagnostics.iter().any(|d| d.severity == Severity::Error) {
        eprintln!(
            "qed: the platform model for profile `{}` does not pass the platform gate",
            profile.name
        );
        return report(&diagnostics, &Sources::default(), Format::Text);
    }
    match format {
        "json" => print!("{}", canonical::to_string(&platform)?),
        _ => println!("{}", qed_review::platform(&platform)),
    }
    Ok(())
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

fn apply(model_file: &str, patch_file: &str, flags: Flags<'_>) -> Result<()> {
    let model_text = std::fs::read_to_string(model_file)?;
    let patch_text = std::fs::read_to_string(patch_file)?;
    let (model, map) = tuml::apply_located(&model_text, &patch_text).map_err(|e| {
        let file = if e.pos.patch { patch_file } else { model_file };
        format!("{file}: {e}")
    })?;
    let diagnostics = run_gate(&model)?;
    let sources = Sources {
        model: Some((model_file, &model_text)),
        patch: Some((patch_file, &patch_text)),
        map: Some(&map),
    };
    if diagnostics.iter().any(|d| d.severity == Severity::Error) {
        eprintln!("qed: the patched model does not pass the gate; {model_file} is unchanged");
        return report(&diagnostics, &sources, flags.format);
    }
    if let Some(page) = flags.review {
        let before = tuml::parse(&model_text).map_err(|e| format!("{model_file}: {e}"))?;
        std::fs::write(page, format!("{}\n", qed_review::review(&before, &model)?))?;
    }
    let text = tuml::print(&model)?;
    if flags.dry_run {
        print!("{text}");
    } else {
        std::fs::write(model_file, text)?;
        if flags.format == Format::Text {
            println!("qed: patch applied; the model passes the gate");
        }
    }
    if flags.format != Format::Text {
        report(&diagnostics, &sources, flags.format)?;
    }
    Ok(())
}

/// Run the Lean gate on a model and return its diagnostics.
fn run_gate(model: &Model) -> Result<Vec<Diagnostic>> {
    run_checker(&[], &canonical::to_string(model)?)
}

/// Run the Lean platform gate on a platform-specific model.
fn run_platform_gate(platform: &qed_model::psm::Platform) -> Result<Vec<Diagnostic>> {
    run_checker(&["--platform"], &canonical::to_string(platform)?)
}

fn run_checker(args: &[&str], json: &str) -> Result<Vec<Diagnostic>> {
    let ir = std::env::temp_dir().join(format!("qed-check-{}.json", std::process::id()));
    std::fs::write(&ir, json)?;
    let gate = gate_command();
    let output = std::process::Command::new(&gate)
        .args(args)
        .arg(&ir)
        .output();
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
