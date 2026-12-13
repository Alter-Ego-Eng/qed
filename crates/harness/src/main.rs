//! `qed`: the harness command line.

use std::process::ExitCode;

mod agents;
mod change;
mod conform;
mod gatefix;
mod impact;
mod lift;
mod lsp;
mod mcp;
mod report;
mod roundtrip;
mod trace;
mod transform;
mod translate;

use qed_model::{
    canonical,
    ir::{Diagnostic, Model, Severity},
    tuml,
};
use report::{Format, Sources};

const USAGE: &str = "\
usage:
  qed parse FILE.tuml       print the canonical IR JSON of a model
  qed fmt [--canonical] FILE.tuml...
                            rewrite models in canonical layout, keeping
                            accepted phrases as written (--canonical: the
                            canonical phrases too)
  qed fmt --check [--canonical] FILE...
                            fail if any model is not formatted so
  qed ir fmt FILE           rewrite an IR JSON file in canonical form
  qed ir check-fmt FILE...  fail if any IR JSON file is not canonical
  qed ir compact FILE       print an IR JSON file compactly with sorted keys
  qed gen PROFILE [--model MODEL] [--out DIR] [--check]
                            generate artifacts for profiles/PROFILE.toml; a
                            deployment profile lowers MODEL (gates included)
                            into generated/PROFILE/<service>/<cartridge>/
                            (or DIR/<cartridge>/); --check: fail if the
                            committed output differs
  qed check FILE|DIR [--format text|json|markdown] [--profile P]...
                            (a directory: every model, then the models together)
                            run the Lean verification gate on a model
                            (.tuml or IR JSON; *.psm.json: the platform gate;
                            a target model or *.target.json: the target gate);
                            exit 1 if any error. Each problem points at its
                            line (--json = --format json). --profile P adds
                            what P's lowering, platform gate and cartridges
                            refuse, so one report holds every problem
  qed change MODEL.tuml (--request TEXT | --request-file FILE) SOURCE
             [--rounds N] [--transcript FILE.json] [--review FILE.md] [--dry-run]
             [--profile P]...
                            the change loop: a source proposes a patch, the
                            grammar and the Lean gate (and with --profile, the
                            profile's generators) check it, every problem
                            goes back to the source, up to N rounds (default
                            3); MODEL is rewritten only by a patch that passes.
                            SOURCE: --patches FILE... (recorded, one per round)
                            | --command CMD (JSON request on stdin, patch on
                            stdout) | --claude [--llm-model ID] [--effort E]
  qed language [--format json|textmate|editor] [--check]
                            the words of the language and their roles, from
                            the grammar; editor support generated from them;
                            --check runs the Lean language gate
  qed lsp                   a language server for .tuml and .tpatch files
                            (standard input and output): diagnostics,
                            completion, hover, definition, outline
  qed mcp                   a Model Context Protocol server for coding agents
                            (standard input and output): context, grammar,
                            check, apply, review, render, generate, complete
  qed guard                 a hook for coding agents' file edits (JSON on
                            standard input): refuses edits of generated files
                            and existing models (exit 2, reason on stderr);
                            QED_GUARD_EXEMPT=prefix:prefix allows some models
  qed agent-files [--check] render integrations/instructions.md as the Claude
                            Code skill, AGENTS.md and GEMINI.md
  qed fix MODEL.tuml [--patch PATCH.tpatch] [--dry-run]
                            apply the fixes that are the only plausible ones
                            (a misspelled name with one nearest name of the
                            right kind) to the model, or to the patch; then
                            list the problems left, with suggested fixes
  qed apply MODEL.tuml PATCH.tpatch [--fix] [--dry-run] [--format F] [--review FILE.md]
                            apply a patch, run the gate, and rewrite the
                            model only if the gate passes (--dry-run: print
                            the patched model instead of writing it;
                            --fix: correct misspelled names that have one
                            plausible correction first; --review: write the
                            review page of the change)
  qed lower MODEL --profile NAME [--format json|markdown]
                            run the gate, lower the model for
                            profiles/NAME.toml to its platform-specific model,
                            and run the platform gate on the result
  qed render MODEL          print the documentation page of a model
                            (Markdown with Mermaid diagrams)
  qed diff OLD (NEW | --patch PATCH) [--format markdown|term|json]
           [--color auto|always|never] [--impact] [--profile P]...
           [--because TEXT]
                            the review of a change: a badge, one sentence per
                            change (renames and moves found), and the merged
                            diagram (markdown, for GitHub and pages), coloured
                            boxes (term), or the change set (json; --json);
                            hazards first; --impact: the generated files each
                            profile changes (or those of --profile); --because:
                            the requester's rationale, labelled
  qed view MODEL --target c|rust|systemverilog|wit [--procedures [--transformed]]
                            print the bounded view of a model for a
                            fixed-size target (JSON): what its cartridge
                            generates from, or why the target refuses it;
                            --procedures: what each event does (step 21),
                            after the target's rewrites; --transformed: before
  qed trace MODEL [FILE:LINE...]
                            the model element a place in generated code comes
                            from, and its line in MODEL; without places,
                            each finding read from standard input (gcc,
                            clippy, cppcheck, Verilator) followed by it
  qed trace MODEL --dir DIR the trace of every file generated in DIR (JSON,
                            model/self/trace.tuml): spans of lines and the
                            model element each comes from
  qed lift DIR [--lang L,..] the structure of a codebase (Python, Rust, C, C++)
                            as a concept graph (canonical JSON; deterministic)
  qed lift DIR --tuml OUT   one structure-level model per module; check them
                            together with `qed check OUT`
  qed lift DIR --check [--format text|json]
                            imports that name nothing, functions declared and
                            defined nowhere
  qed lift DIR --outline FILE     signatures and docstrings of one file
  qed lift DIR --impact FILE:LINE... [--depth N]
                            the concepts and tests that depend on those lines
  qed lift DIR --rank TEXTFILE [--top N]
                            the files a text (an issue) is about, ranked
  qed lift DIR --model MODEL --profile PROFILE [--out PATCH]
                            lift edits of code generated into DIR back into
                            a patch of MODEL, checked by regeneration and the
                            gate; or refuse each edit, with its model element
  qed transform FILE.tuml --input JSON...
                            run a model transformation written in qed
                            (model/transformations/) on canonical JSON
                            instances of its source metamodels
  qed export --ocl FILE.tuml
                            print the model's rules, ranges, initial values,
                            events and operation contracts as OCL 2.4
  qed import --ocl FILE.ocl --model MODEL [--out PATCH]
                            read OCL constraints back into a patch of MODEL
                            (applied by qed apply); refuses OCL outside
                            qed's two-valued subset, with the reason
  qed translate SOURCE.c|SOURCE.py [--out DIR] [--lift-only]
                            translate hand-written embedded C or Python
                            through the model: lift it (state idiom) into a
                            model and a binding, gate the model, run the
                            tests derived from it on the source, generate C
                            and no_std Rust, run the tests on both;
                            DIR/report.md lists assumptions and results;
                            --lift-only stops after the gate (the source
                            is never executed)
  qed conform DIR --model MODEL [--binding BINDING.json]
                            run tests derived from MODEL on the embedded C in
                            DIR (generated or edited), or the no_std Rust
                            crate DIR, and on the model; the first step where
                            they differ (needs gcc or rustc); with --binding,
                            hand-written C or Python (`qed translate`)
  qed context MODEL [--detail structure|summary|full]
                            print the model as an LLM should see it: without
                            descriptions, with their first sentence, or in full
  qed grammar model|patch|target|transformation [--format ebnf|gbnf|lark] [--vocabulary MODEL.tuml]
                            print the grammar for constrained decoding; with a
                            vocabulary, patch targets must be the model's names
  qed schema [--platform|--target|--view]
                            print the JSON Schema of the IR in one file (or of
                            the platform-specific model, target models, or
                            bounded views)
  qed schema --dir DIR [--check]
                            write every schema into DIR, the IR in one file per
                            package (ir/*.v1.schema.json); --check compares
  qed cartridges            list registered cartridges
";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let result = match args.as_slice() {
        ["parse", file] => parse(file),
        ["fmt", "--check", "--canonical", files @ ..]
        | ["fmt", "--canonical", "--check", files @ ..]
            if !files.is_empty() =>
        {
            fmt(files, true, true)
        }
        ["fmt", "--canonical", files @ ..] if !files.is_empty() => fmt(files, false, true),
        ["fmt", "--check", files @ ..] if !files.is_empty() => fmt(files, true, false),
        ["fmt", files @ ..] if !files.is_empty() => fmt(files, false, false),
        ["ir", "fmt", file] => ir_fmt(file),
        ["ir", "check-fmt", files @ ..] if !files.is_empty() => ir_check_fmt(files),
        ["ir", "compact", file] => ir_compact(file),
        ["gen", profile, rest @ ..] => gen_command(profile, rest),
        ["apply", model, patch, flags @ ..] => match parse_flags(flags) {
            Some(f) => apply(model, patch, f),
            None => {
                eprint!("{USAGE}");
                return ExitCode::from(2);
            }
        },
        ["change", model, rest @ ..] => change::run(model, rest),
        ["fix", model, rest @ ..] => fix(model, rest),
        ["lsp"] => lsp::run(),
        ["mcp"] => mcp::run(),
        ["guard"] => agents::guard(),
        ["agent-files", rest @ ..] => agents::agent_files(rest),
        ["--help" | "-h" | "help"] => {
            print!("{USAGE}");
            Ok(())
        }
        ["--version" | "-V"] => {
            println!("qed {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        ["language", rest @ ..] => language(rest),
        ["rules", rest @ ..] => rules(rest),
        ["render", file] => render_page(file),
        ["lower", file, "--profile", profile] => lower(file, profile, "json"),
        ["lower", file, "--profile", profile, "--format", format] => lower(file, profile, format),
        ["diff", old, rest @ ..] => diff_command(old, rest),
        ["trace", model, places @ ..] => trace::run(model, places).map_err(Into::into),
        ["lift", dir, rest @ ..] if rest.contains(&"--model") => roundtrip::run(dir, rest),
        ["conform", dir, rest @ ..] => conform::run(dir, rest),
        ["translate", source, rest @ ..] => translate::run(source, rest),
        ["transform", file, rest @ ..] => transform::run(file, rest),
        ["export", "--ocl", file] => export_ocl(file),
        ["import", "--ocl", ocl, "--model", model, rest @ ..] => import_ocl(ocl, model, rest),
        ["lift", dir, rest @ ..] => lift::run(dir, rest).map_err(|e| e.to_string().into()),
        ["grammar", start, flags @ ..] => grammar(start, flags),
        ["view", file, "--target", target] => view(file, target, false, false),
        ["view", file, "--target", target, "--procedures"] => view(file, target, true, false),
        [
            "view",
            file,
            "--target",
            target,
            "--procedures",
            "--transformed",
        ] => view(file, target, true, true),
        ["context", file] => context(file, "full"),
        ["context", file, "--detail", level] => context(file, level),
        ["check", file, flags @ ..] => match parse_flags(flags) {
            Some(Flags {
                dry_run: false,
                fix: false,
                review: None,
                format,
                profiles,
            }) => check(file, format, &profiles),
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
        ["schema", "--target"] => canonical::target_schema()
            .map(|s| print!("{s}"))
            .map_err(Into::into),
        ["schema", "--view"] => canonical::view_schema()
            .map(|s| print!("{s}"))
            .map_err(Into::into),
        ["schema", "--dir", dir] => schema_dir(dir, false),
        ["schema", "--dir", dir, "--check"] => schema_dir(dir, true),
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
    } else if file.ends_with(".target.json") {
        canonical::reformat::<qed_model::target::Target>(text)?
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
    } else if file.ends_with(".target.json") {
        serde_json::to_value(canonical::from_str::<qed_model::target::Target>(&text)?)?
    } else if file.ends_with(".view.json") {
        serde_json::to_value(canonical::from_str::<qed_model::bounded::View>(&text)?)?
    } else if file.ends_with(".language.json") {
        serde_json::to_value(canonical::from_str::<qed_model::language::Language>(&text)?)?
    } else {
        serde_json::to_value(canonical::from_str::<Model>(&text)?)?
    };
    println!("{}", serde_json::to_string(&value)?);
    Ok(())
}

fn parse(file: &str) -> Result<()> {
    let text = std::fs::read_to_string(file)?;
    if tuml::target::is_target(&text) {
        let target = tuml::target::parse(&text).map_err(|e| format!("{file}: {e}"))?;
        print!("{}", canonical::to_string(&target)?);
        return Ok(());
    }
    if tuml::transformation::is_transformation(&text) {
        let t = tuml::transformation::parse(&text).map_err(|e| format!("{file}: {e}"))?;
        print!("{}", canonical::to_string(&t)?);
        return Ok(());
    }
    let model = tuml::parse_with(&text, &used_of(file)?).map_err(|e| format!("{file}: {e}"))?;
    print!("{}", canonical::to_string(&model)?);
    Ok(())
}

/// The models a model file uses, with what they use (step 32a).
pub(crate) fn used_of(file: &str) -> Result<Vec<Model>> {
    Ok(tuml::workspace::used_models(std::path::Path::new(file))?)
}

/// `qed fmt`: the canonical layout, keeping accepted phrases as written;
/// `--canonical`: the canonical phrases too (step 29d).
fn fmt(files: &[&str], check: bool, canonical: bool) -> Result<()> {
    let mut bad = Vec::new();
    for file in files {
        let text = std::fs::read_to_string(file)?;
        let printed = if tuml::target::is_target(&text) {
            tuml::target::print(&tuml::target::parse(&text).map_err(|e| format!("{file}: {e}"))?)
        } else if tuml::transformation::is_transformation(&text) {
            tuml::transformation::print(
                &tuml::transformation::parse(&text).map_err(|e| format!("{file}: {e}"))?,
            )
        } else {
            if canonical {
                let model =
                    tuml::parse_with(&text, &used_of(file)?).map_err(|e| format!("{file}: {e}"))?;
                tuml::print(&model).map_err(|e| format!("{file}: {e}"))?
            } else {
                tuml::format_with(&text, &used_of(file)?).map_err(|e| format!("{file}: {e}"))?
            }
        };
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
        let what = if canonical {
            "not in canonical form"
        } else {
            "not formatted (run qed fmt)"
        };
        Err(format!("{what}: {}", bad.join(", ")).into())
    }
}

/// Generate artifacts. A self-hosting profile generates from its own
/// metamodels into its `output`; a deployment profile lowers `model` and writes
/// each cartridge's files to `generated/<profile>/<service>/<cartridge>/`.
/// `qed gen PROFILE [--model MODEL] [--out DIR] [--check]`.
fn gen_command(profile: &str, args: &[&str]) -> Result<()> {
    let (mut model, mut out, mut check) = (None, None, false);
    let mut i = 0;
    while i < args.len() {
        match (args[i], args.get(i + 1)) {
            ("--model", Some(m)) => {
                model = Some(*m);
                i += 1;
            }
            ("--out", Some(d)) => {
                out = Some(*d);
                i += 1;
            }
            ("--check", _) => check = true,
            (other, _) => return Err(format!("qed gen: unexpected argument {other:?}").into()),
        }
        i += 1;
    }
    generate(profile, model, out, check)
}

fn generate(profile: &str, model: Option<&str>, out: Option<&str>, check: bool) -> Result<()> {
    let p = load_profile(profile)?;
    let mut stale = Vec::new();
    if let Some(output) = &p.output {
        if model.is_some() || out.is_some() {
            return Err(format!("profile `{profile}` generates from its own models").into());
        }
        for model_path in &p.models {
            // Each model on its own, with the models it uses (step 32a).
            let used = used_of(model_path)?;
            let model = tuml::parse_with(&std::fs::read_to_string(model_path)?, &used)
                .map_err(|e| format!("{model_path}: {e}"))?;
            for id in &p.cartridges {
                let files = run_cartridge(id, &model, &used, profile, None, &p.cartridges)?;
                sync_files(&files, std::path::Path::new(output), check, &mut stale)?;
            }
        }
    } else if p.deployment.is_none() {
        // A target without a platform model (embedded firmware): the
        // cartridges work on the checked domain model alone.
        let Some(model_path) = model else {
            return Err(format!(
                "profile `{profile}` generates from a domain model: add --model FILE"
            )
            .into());
        };
        let model = gate_checked(model_path)?;
        let base = match out {
            Some(dir) => std::path::PathBuf::from(dir),
            None => std::path::Path::new("generated")
                .join(profile)
                .join(qed_cartridge_api::rust::snake(&model.name)),
        };
        for id in &p.cartridges {
            let files = run_cartridge(id, &model, &[], profile, None, &p.cartridges)?;
            sync_files(&files, &base.join(id), check, &mut stale)?;
        }
    } else {
        let Some(model_path) = model else {
            return Err(
                format!("profile `{profile}` lowers a domain model: add --model FILE").into(),
            );
        };
        let (model, platform) = lower_checked(model_path, &p)?;
        let base = match out {
            Some(dir) => std::path::PathBuf::from(dir),
            None => std::path::Path::new("generated")
                .join(profile)
                .join(&platform.name),
        };
        for id in &p.cartridges {
            let files = run_cartridge(id, &model, &[], profile, Some(&platform), &p.cartridges)?;
            sync_files(&files, &base.join(id), check, &mut stale)?;
        }
    }
    if stale.is_empty() {
        Ok(())
    } else {
        let again = match model {
            Some(m) => format!("qed gen {profile} --model {m}"),
            None => format!("qed gen {profile}"),
        };
        Err(format!("not up to date (run `{again}`): {}", stale.join(", ")).into())
    }
}

fn run_cartridge(
    id: &str,
    model: &Model,
    used: &[Model],
    profile: &str,
    platform: Option<&qed_model::psm::Platform>,
    cartridges: &[String],
) -> Result<std::collections::BTreeMap<String, String>> {
    let cartridge = qed_codegen::find(id).ok_or_else(|| format!("unknown cartridge `{id}`"))?;
    let mut out = qed_cartridge_api::Emitter::default();
    let model = &qed_model::lowering::lower(model);
    cartridge
        .generate(
            &qed_cartridge_api::Input {
                used,
                model,
                profile,
                platform,
                cartridges,
            },
            &mut out,
        )
        .map_err(|e| format!("cartridge `{id}`: {e}"))?;
    Ok(out.files().clone())
}

/// Write files under `base`, or with `check`, record those that differ.
fn sync_files(
    files: &std::collections::BTreeMap<String, String>,
    base: &std::path::Path,
    check: bool,
    stale: &mut Vec<String>,
) -> Result<()> {
    for (rel, contents) in files {
        let target = base.join(rel);
        let same = std::fs::read_to_string(&target).is_ok_and(|old| old == *contents);
        if same {
            continue;
        }
        if check {
            stale.push(target.display().to_string());
        } else {
            if let Some(dir) = target.parent() {
                std::fs::create_dir_all(dir)?;
            }
            std::fs::write(&target, contents)?;
            println!("wrote {}", target.display());
        }
    }
    Ok(())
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
    // A release archive puts the gate next to qed.
    let beside = std::env::current_exe().ok().and_then(|exe| {
        let p = exe.with_file_name(format!("qed-check{}", std::env::consts::EXE_SUFFIX));
        p.exists().then_some(p)
    });
    beside.unwrap_or_else(|| "qed-check".into())
}

fn load_model(file: &str) -> Result<Model> {
    let text = std::fs::read_to_string(file)?;
    if file.ends_with(".tuml") {
        Ok(tuml::parse_with(&text, &used_of(file)?).map_err(|e| format!("{file}: {e}"))?)
    } else {
        Ok(canonical::from_str(&text)?)
    }
}

fn check(file: &str, format: Format, profiles: &[&str]) -> Result<()> {
    if std::path::Path::new(file).is_dir() {
        return check_assembly(file, format, profiles);
    }
    if file.ends_with(".psm.json") {
        let platform: qed_model::psm::Platform =
            canonical::from_str(&std::fs::read_to_string(file)?)?;
        return report(&run_platform_gate(&platform)?, &Sources::default(), format);
    }
    if file.ends_with(".target.json") {
        let target: qed_model::target::Target =
            canonical::from_str(&std::fs::read_to_string(file)?)?;
        return report(&run_target_gate(&target)?, &Sources::default(), format);
    }
    if file.ends_with(".tuml") {
        let text = std::fs::read_to_string(file)?;
        if tuml::target::is_target(&text) {
            let target = tuml::target::parse(&text).map_err(|e| format!("{file}: {e}"))?;
            return report(&run_target_gate(&target)?, &Sources::default(), format);
        }
        if tuml::transformation::is_transformation(&text) {
            return transform::check(file);
        }
        // Every problem at once: all syntax errors (the parser resumes at the
        // next declaration), or else every name that does not resolve.
        let used = used_of(file)?;
        let (model, map) = match tuml::parse_all_with(&text, &used) {
            Ok(m) => m,
            Err(problems) => {
                let r = report::Reading {
                    problems: &problems,
                    model: (file, &text),
                    patch: None,
                };
                print!("{}", r.render(format));
                return Err(Rejected.into());
            }
        };
        let sources = Sources {
            model: Some((file, &text)),
            patch: None,
            map: Some(&map),
        };
        // The gate reads the model with the types it uses (step 32a).
        tuml::workspace::forward_declarations_hold(&model, &used)
            .map_err(|e| format!("{file}: {e}"))?;
        let mut diagnostics = run_gate(&tuml::workspace::compose(&model, &used))?;
        for p in profiles {
            diagnostics.extend(profile_diagnostics(&model, p)?);
        }
        let result = report(&diagnostics, &sources, format);
        // Hints (step 29c): shorter canonical phrases, never errors.
        if format == Format::Text {
            for h in tuml::hints(&text, false) {
                println!(
                    "{file}:{}:{}: hint: {}",
                    h.pos.line,
                    h.pos.column,
                    h.message()
                );
            }
        }
        result
    } else {
        report(&run_gate(&load_model(file)?)?, &Sources::default(), format)
    }
}

/// `qed check DIR`: every model under DIR (models of the modules of one
/// codebase or system) through the gate, then the assembly gate on them
/// together: `uses` names a model of the assembly, names are unique, and
/// models that depend on each other in a cycle are reported.
fn check_assembly(dir: &str, format: Format, profiles: &[&str]) -> Result<()> {
    fn walk(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) -> std::io::Result<()> {
        for e in std::fs::read_dir(dir)? {
            let p = e?.path();
            if p.is_dir() {
                walk(&p, out)?;
            } else if p.extension().is_some_and(|x| x == "tuml") {
                out.push(p);
            }
        }
        Ok(())
    }
    let mut files = Vec::new();
    walk(std::path::Path::new(dir), &mut files)?;
    files.sort();
    let mut diagnostics = Vec::new();
    let mut locations = Vec::new();
    let mut models: Vec<(String, String, Model)> = Vec::new();
    let mut unreadable = false;
    for f in &files {
        let path = f.display().to_string();
        let text = std::fs::read_to_string(f)?;
        if tuml::target::is_target(&text) || tuml::transformation::is_transformation(&text) {
            continue;
        }
        let used = used_of(&path)?;
        let (model, map) = match tuml::parse_all_with(&text, &used) {
            Ok(m) => m,
            Err(problems) => {
                let r = report::Reading {
                    problems: &problems,
                    model: (&path, &text),
                    patch: None,
                };
                print!("{}", r.render(format));
                unreadable = true;
                continue;
            }
        };
        let sources = Sources {
            model: Some((&path, &text)),
            patch: None,
            map: Some(&map),
        };
        tuml::workspace::forward_declarations_hold(&model, &used)
            .map_err(|e| format!("{path}: {e}"))?;
        let mut found = run_gate(&tuml::workspace::compose(&model, &used))?;
        for p in profiles {
            found.extend(profile_diagnostics(&model, p)?);
        }
        locations.extend(found.iter().map(|d| sources.locate(d)));
        diagnostics.extend(found);
        models.push((path, text, model));
    }
    let json = models
        .iter()
        .map(|(_, _, m)| canonical::to_string(m))
        .collect::<std::result::Result<Vec<_>, _>>()?;
    let assembly = run_checker(&["--assembly"], &format!("[{}]", json.join(",")))?;
    for d in &assembly {
        // An assembly diagnostic names a model: point at its header.
        let at = models.iter().find(|(_, _, m)| m.name == d.element);
        locations.push(at.map(|(path, text, _)| report::Location {
            file: path.clone(),
            line: 1,
            column: 7,
            source: text.lines().next().unwrap_or("").to_string(),
        }));
    }
    diagnostics.extend(assembly);
    let passes = !unreadable && !diagnostics.iter().any(|d| d.severity == Severity::Error);
    match format {
        Format::Text => {
            let text = report::text(&diagnostics, &locations);
            let pass = "qed: the model passes the gate\n";
            print!("{}", text.strip_suffix(pass).unwrap_or(&text));
            if passes {
                println!("qed: {} models pass the gate together", models.len());
            }
        }
        Format::Json => println!(
            "{}",
            serde_json::to_string_pretty(&report::json(&diagnostics, &locations))?
        ),
        Format::Markdown => print!("{}", report::markdown(&diagnostics, &locations)),
    }
    if !passes {
        return Err(Rejected.into());
    }
    Ok(())
}

/// What a profile refuses in a model, as diagnostics: the lowering, the
/// platform gate, and each cartridge (rule `Gen.<cartridge>`), so one report
/// holds every problem. Cartridges also run when the Lean gate rejects the
/// model (a cartridge that fails on such a model is skipped).
fn profile_diagnostics(model: &Model, name: &str) -> Result<Vec<Diagnostic>> {
    let model = &qed_model::lowering::lower(model);
    let p = load_profile(name)?;
    let mut out = Vec::new();
    let error = |element: &str, rule: String, message: String| Diagnostic {
        element: element.to_string(),
        rule,
        severity: Severity::Error,
        message,
        hint: None,
    };
    let platform = if p.deployment.is_some() {
        match qed_mda::lower(model, &p) {
            Ok(platform) => {
                out.extend(run_platform_gate(&platform)?);
                Some(platform)
            }
            Err(e) => {
                out.push(error(&model.name, format!("Lower.{name}"), e.to_string()));
                return Ok(out);
            }
        }
    } else {
        None
    };
    for id in &p.cartridges {
        let Some(cartridge) = qed_codegen::find(id) else {
            continue;
        };
        let run = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let mut emitter = qed_cartridge_api::Emitter::default();
            cartridge.generate(
                &qed_cartridge_api::Input {
                    used: &[],
                    model,
                    profile: name,
                    platform: platform.as_ref(),
                    cartridges: &p.cartridges,
                },
                &mut emitter,
            )
        }));
        if let Ok(Err(qed_cartridge_api::CartridgeError::Unsupported { element, reason })) = run {
            out.push(error(&element, format!("Gen.{id}"), reason));
        }
    }
    Ok(out)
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
    /// `apply --fix`: correct what has one plausible correction first.
    fix: bool,
    /// `check --profile P` (repeatable): also what P's lowering, platform
    /// gate and cartridges refuse.
    profiles: Vec<&'a str>,
    review: Option<&'a str>,
    format: Format,
}

fn parse_flags<'a>(flags: &[&'a str]) -> Option<Flags<'a>> {
    let mut out = Flags {
        dry_run: false,
        fix: false,
        profiles: Vec::new(),
        review: None,
        format: Format::Text,
    };
    let mut it = flags.iter();
    while let Some(f) = it.next() {
        match *f {
            "--dry-run" => out.dry_run = true,
            "--fix" => out.fix = true,
            "--profile" => out.profiles.push(*it.next()?),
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
    let (_, platform) = lower_checked(file, &load_profile(profile)?)?;
    match format {
        "json" => print!("{}", canonical::to_string(&platform)?),
        _ => println!("{}", qed_review::platform(&platform)),
    }
    Ok(())
}

/// Read a model and run the gate on it. Diagnostics are printed, and an
/// error returned, when the gate rejects it.
fn gate_checked(file: &str) -> Result<Model> {
    let text = std::fs::read_to_string(file)?;
    let (model, map) = if file.ends_with(".tuml") {
        // A domain model is generated with the types it uses (step 32a).
        let used = used_of(file)?;
        let (m, map) =
            tuml::parse_located_with(&text, &used).map_err(|e| format!("{file}: {e}"))?;
        (tuml::workspace::compose(&m, &used), Some(map))
    } else {
        (canonical::from_str(&text)?, None)
    };
    let diagnostics = run_gate(&model)?;
    if diagnostics.iter().any(|d| d.severity == Severity::Error) {
        eprintln!("qed: the model does not pass the gate, so nothing is generated from it");
        let sources = Sources {
            model: Some((file, &text)),
            patch: None,
            map: map.as_ref(),
        };
        report(&diagnostics, &sources, Format::Text)?;
    }
    Ok(model)
}

/// Run the gate on a model, lower it for a profile, and run the platform gate
/// on the result. Diagnostics are printed when a gate rejects.
fn lower_checked(
    file: &str,
    profile: &qed_mda::Profile,
) -> Result<(Model, qed_model::psm::Platform)> {
    let model = qed_model::lowering::lower(&gate_checked(file)?);
    let platform = qed_mda::lower(&model, profile).map_err(|e| format!("{file}: {e}"))?;
    // The platform gate checks the result independently of the lowering:
    // a profile cannot weaken security by design without being stopped.
    let diagnostics = run_platform_gate(&platform)?;
    if diagnostics.iter().any(|d| d.severity == Severity::Error) {
        eprintln!(
            "qed: the platform model for profile `{}` does not pass the platform gate",
            profile.name
        );
        report(&diagnostics, &Sources::default(), Format::Text)?;
    }
    Ok((model, platform))
}

/// `qed export --ocl FILE.tuml`.
fn export_ocl(file: &str) -> Result<()> {
    print!("{}", qed_ocl::export(&load_model(file)?)?);
    Ok(())
}

/// `qed import --ocl FILE.ocl --model MODEL [--out PATCH]`.
fn import_ocl(ocl: &str, model: &str, rest: &[&str]) -> Result<()> {
    let out = match rest {
        [] => None,
        ["--out", f] => Some(*f),
        _ => return Err("usage: qed import --ocl FILE.ocl --model MODEL [--out PATCH]".into()),
    };
    let r = qed_ocl::import(
        &std::fs::read_to_string(model)?,
        &std::fs::read_to_string(ocl)?,
    )
    .map_err(|e| format!("{ocl}: {e}"))?;
    for n in &r.notes {
        eprintln!("note: {n}");
    }
    match (r.patch, out) {
        (None, _) => eprintln!("the OCL says what the model says: no patch"),
        (Some(p), Some(f)) => {
            std::fs::write(f, p)?;
            eprintln!("wrote {f}; apply it with qed apply {model} {f}");
        }
        (Some(p), None) => print!("{p}"),
    }
    Ok(())
}

fn render_page(file: &str) -> Result<()> {
    println!("{}", qed_review::document(&load_model(file)?)?);
    Ok(())
}

/// `qed diff OLD (NEW | --patch PATCH) [--format markdown|term|json]
/// [--json] [--color auto|always|never]`.
fn diff_command(old_file: &str, args: &[&str]) -> Result<()> {
    let (mut new_file, mut patch, mut format, mut color) = (None, None, "markdown", "auto");
    let (mut with_impact, mut profiles, mut because) = (false, Vec::new(), None);
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match *a {
            "--patch" => patch = Some(*it.next().ok_or("--patch needs a file")?),
            "--impact" => with_impact = true,
            "--profile" => profiles.push(*it.next().ok_or("--profile needs a name")?),
            "--because" => because = Some(*it.next().ok_or("--because needs a text")?),
            "--json" => format = "json",
            "--format" => format = it.next().ok_or("--format needs a value")?,
            "--color" => color = it.next().ok_or("--color needs a value")?,
            f if f.starts_with("--") => return Err(format!("unknown option {f}").into()),
            f if new_file.is_none() => new_file = Some(f),
            f => return Err(format!("unexpected argument {f}").into()),
        }
    }
    let old = load_model(old_file)?;
    let old_text = std::fs::read_to_string(old_file)?;
    let new_text;
    let new = match (new_file, patch) {
        (Some(n), None) => {
            new_text = std::fs::read_to_string(n)?;
            load_model(n)?
        }
        (None, Some(p)) => {
            let model_text = std::fs::read_to_string(old_file)?;
            let patch_text = std::fs::read_to_string(p)?;
            let used = used_of(old_file)?;
            match tuml::apply_all_with(&model_text, &patch_text, &used) {
                Ok((m, _)) => {
                    new_text = tuml::splice_with(&model_text, Some(&patch_text), &m, &used)?;
                    m
                }
                Err(problems) => {
                    let r = report::Reading {
                        problems: &problems,
                        model: (old_file, &model_text),
                        patch: Some((p, &patch_text)),
                    };
                    print!("{}", r.text());
                    return Err(Rejected.into());
                }
            }
        }
        _ => return Err("give the new model, or --patch PATCH".into()),
    };
    let impact = if with_impact || !profiles.is_empty() {
        Some(impact::impact(&old, &new, &profiles)?)
    } else {
        None
    };
    // The rationale is the requester's, labelled as such: qed never writes it.
    let why = because.map(qed_review::rationale);
    // Declarations worded differently with the same meaning (step 29b).
    let reworded = tuml::reworded_with(&old_text, &new_text, &used_of(old_file)?);
    match format {
        "json" => {
            let items = qed_review::change_set(&old, &new)?;
            let hazards = qed_review::risk::hazards(&old, &new, &items)?;
            let out = serde_json::json!({
                "because": because,
                "changes": items.iter().map(qed_review::Item::to_json).collect::<Vec<_>>(),
                "hazards": hazards.iter().map(|h| serde_json::json!({
                    "category": h.category.words(),
                    "element": h.element,
                    "sentence": h.sentence,
                })).collect::<Vec<_>>(),
                "impact": impact.as_deref().map(impact::json),
                "reworded": reworded,
            });
            println!("{}", serde_json::to_string_pretty(&out)?);
        }
        "term" => {
            use std::io::IsTerminal;
            let paint = match color {
                "always" => true,
                "never" => false,
                _ => std::io::stdout().is_terminal() && std::env::var_os("NO_COLOR").is_none(),
            };
            let width = std::env::var("COLUMNS")
                .ok()
                .and_then(|c| c.parse().ok())
                .unwrap_or(100);
            print!("{}", why.unwrap_or_default());
            if !reworded.is_empty() {
                println!(
                    "Meaning unchanged (worded differently): {}",
                    reworded.join("; ")
                );
            }
            print!("{}", qed_review::term::review(&old, &new, paint, width)?);
            if let Some(i) = &impact {
                print!("\n{}", impact::markdown(i));
            }
        }
        "markdown" => {
            // The rationale and the impact go under the title.
            let mut extra = why.unwrap_or_default();
            if let Some(i) = &impact {
                extra += &impact::markdown(i);
                extra.push('\n');
            }
            let page = qed_review::with_rewordings(&qed_review::review(&old, &new)?, &reworded);
            println!("{}", qed_review::with_preface(&page, &extra));
        }
        other => {
            return Err(format!("unknown format {other:?}: use markdown, term or json").into());
        }
    }
    Ok(())
}

/// A patch that moves declarations to another model (step 32b): both models
/// are written, or neither, once each passes the gate.
fn apply_move(
    model_file: &str,
    model_text: &str,
    mv: &tuml::moving::Move,
    flags: &Flags<'_>,
) -> Result<()> {
    use tuml::workspace::compose;
    let moved = tuml::moving::apply(std::path::Path::new(model_file), model_text, mv)
        .map_err(|e| format!("the move cannot be applied; {model_file} is unchanged: {e}"))?;
    let target_file = moved.target_file.display().to_string();
    let mut diagnostics = run_gate(&compose(&moved.source, &moved.source_used))?;
    diagnostics.extend(run_gate(&compose(&moved.target, &moved.target_used))?);
    if diagnostics.iter().any(|d| d.severity == Severity::Error) {
        eprintln!("qed: the moved models do not pass the gate; nothing is written");
        let sources = Sources {
            model: None,
            patch: None,
            map: None,
        };
        return report(&diagnostics, &sources, flags.format);
    }
    if flags.review.is_some() {
        eprintln!("qed: a move changes no element: no review page");
    }
    if flags.dry_run {
        print!("{}\n{}", moved.source_text, moved.target_text);
    } else {
        std::fs::write(&target_file, &moved.target_text)?;
        std::fs::write(model_file, &moved.source_text)?;
    }
    eprintln!(
        "qed: moved {} to {} ({target_file}{}){}",
        mv.names.join(", "),
        mv.to,
        if moved.created { ", new" } else { "" },
        if flags.dry_run { " (dry run)" } else { "" }
    );
    Ok(())
}

fn apply(model_file: &str, patch_file: &str, flags: Flags<'_>) -> Result<()> {
    let model_text = std::fs::read_to_string(model_file)?;
    let mut patch_text = std::fs::read_to_string(patch_file)?;
    if flags.fix {
        let (fixed, applied) = tuml::fix::auto_patch(&model_text, &patch_text);
        for f in &applied {
            let line = format!("qed: corrected the patch, line {}: {}", f.pos.line, f.title);
            // Told on standard output too, so an agent sees it with the result.
            if flags.format == Format::Text {
                eprintln!("{line}");
            } else {
                println!("{line}\n");
            }
        }
        patch_text = fixed;
    }
    if let Ok(Some(mv)) = tuml::moving::of_patch(&patch_text) {
        return apply_move(model_file, &model_text, &mv, &flags);
    }
    let used = used_of(model_file)?;
    let (model, map) = match tuml::apply_all_with(&model_text, &patch_text, &used) {
        Ok(m) => m,
        Err(problems) => {
            eprintln!("qed: the patch cannot be applied; {model_file} is unchanged");
            let r = report::Reading {
                problems: &problems,
                model: (model_file, &model_text),
                patch: Some((patch_file, &patch_text)),
            };
            print!("{}", r.render(flags.format));
            return Err(Rejected.into());
        }
    };
    tuml::workspace::forward_declarations_hold(&model, &used)
        .map_err(|e| format!("{model_file}: {e}"))?;
    let diagnostics = run_gate(&tuml::workspace::compose(&model, &used))?;
    let sources = Sources {
        model: Some((model_file, &model_text)),
        patch: Some((patch_file, &patch_text)),
        map: Some(&map),
    };
    if diagnostics.iter().any(|d| d.severity == Severity::Error) {
        eprintln!("qed: the patched model does not pass the gate; {model_file} is unchanged");
        return report(&diagnostics, &sources, flags.format);
    }
    let text = tuml::splice_with(&model_text, Some(&patch_text), &model, &used)?;
    if let Some(page) = flags.review {
        let before =
            tuml::parse_with(&model_text, &used).map_err(|e| format!("{model_file}: {e}"))?;
        let page_text = qed_review::with_rewordings(
            &qed_review::review(&before, &model)?,
            &tuml::reworded_with(&model_text, &text, &used),
        );
        std::fs::write(page, format!("{page_text}\n"))?;
    }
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

/// `qed fix MODEL [--patch PATCH] [--dry-run]`: apply the fixes that are the
/// only plausible ones (misspelled names with one nearest name of the right
/// kind), to the model or to the patch, then report what is left.
fn fix(model_file: &str, args: &[&str]) -> Result<()> {
    let (mut patch_file, mut dry_run) = (None, false);
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match *a {
            "--patch" => patch_file = Some(*it.next().ok_or("--patch needs a file")?),
            "--dry-run" => dry_run = true,
            other => return Err(format!("unknown option {other}").into()),
        }
    }
    let model_text = std::fs::read_to_string(model_file)?;
    let (file, before, (after, applied)) = match patch_file {
        Some(p) => {
            let text = std::fs::read_to_string(p)?;
            let fixed = tuml::fix::auto_patch(&model_text, &text);
            (p, text, fixed)
        }
        None => (
            model_file,
            model_text.clone(),
            tuml::fix::auto_model(&model_text),
        ),
    };
    for f in &applied {
        eprintln!("qed: {file}:{}:{}: {}", f.pos.line, f.pos.column, f.title);
    }
    if dry_run {
        print!("{after}");
    } else if after != before {
        std::fs::write(file, &after)?;
    }
    eprintln!(
        "qed: {} applied{}",
        match applied.len() {
            1 => "1 fix".to_string(),
            n => format!("{n} fixes"),
        },
        if dry_run { " (dry run)" } else { "" }
    );
    let remaining = match patch_file {
        Some(_) => tuml::apply_all(&model_text, &after).err(),
        None => tuml::parse_all(&after).err(),
    };
    if let Some(problems) = remaining {
        let r = report::Reading {
            problems: &problems,
            model: (model_file, &model_text),
            patch: patch_file.map(|p| (p, after.as_str())),
        };
        print!("{}", r.text());
        return Err(Rejected.into());
    }
    Ok(())
}

/// Run the Lean gate on a model and return its diagnostics.
fn run_gate(model: &Model) -> Result<Vec<Diagnostic>> {
    // The gate reads derived values where they are used.
    let model = &qed_model::lowering::lower(model);
    let mut diagnostics = run_checker(&[], &canonical::to_string(model)?)?;
    // QED_HINTS=generic keeps the Lean gate's own hints (for benchmarks).
    if std::env::var("QED_HINTS").as_deref() != Ok("generic") {
        gatefix::concrete(model, &mut diagnostics);
    }
    Ok(diagnostics)
}

/// Run the Lean platform gate on a platform-specific model.
fn run_platform_gate(platform: &qed_model::psm::Platform) -> Result<Vec<Diagnostic>> {
    run_checker(&["--platform"], &canonical::to_string(platform)?)
}

/// `qed language [--format json|textmate|editor] [--check]`: the words of
/// the language and their roles (computed from the grammar), the editor
/// support generated from them, or the Lean language gate's verdict.
fn language(args: &[&str]) -> Result<()> {
    let mut format = "json";
    let mut check = false;
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match *a {
            "--format" => format = it.next().ok_or("--format needs a value")?,
            "--check" => check = true,
            other => return Err(format!("unexpected argument {other:?}").into()),
        }
    }
    let language = qed_model::grammar::language();
    if check {
        let diagnostics = run_checker(&["--language"], &canonical::to_string(&language)?)?;
        return report(&diagnostics, &Sources::default(), Format::Text);
    }
    match format {
        "json" => print!("{}", canonical::to_string(&language)?),
        "textmate" => print!("{}", qed_model::grammar::textmate(&language)),
        "editor" => print!("{}", qed_model::grammar::editor_settings(&language)),
        other => {
            return Err(format!("unknown format {other:?}: use json, textmate or editor").into());
        }
    }
    Ok(())
}

/// `qed rules`: the catalogue of rules (`model/self/diagnostics.tuml`), as
/// text, JSON or Markdown; `--docs FILE [--check]` rewrites (or checks) the
/// tables of a document between `<!-- qed rules LIST -->` markers.
fn rules(args: &[&str]) -> Result<()> {
    let (mut format, mut docs, mut check) = ("text", None, false);
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match *a {
            "--format" => format = it.next().ok_or("--format needs a value")?,
            "--docs" => docs = Some(*it.next().ok_or("--docs needs a file")?),
            "--check" => check = true,
            other => return Err(format!("unexpected argument {other:?}").into()),
        }
    }
    use qed_model::rules;
    if let Some(file) = docs {
        let text = std::fs::read_to_string(file).map_err(|e| format!("{file}: {e}"))?;
        let updated = rules::update_docs(&text).map_err(|e| format!("{file}: {e}"))?;
        if check {
            if updated != text {
                return Err(format!(
                    "{file}: the tables of rules differ from model/self/diagnostics.tuml; run `qed rules --docs {file}`"
                )
                .into());
            }
        } else if updated != text {
            std::fs::write(file, updated).map_err(|e| format!("{file}: {e}"))?;
            eprintln!("qed: rewrote the tables of rules in {file}");
        }
        return Ok(());
    }
    let all = rules::all();
    match format {
        "text" => {
            for e in &all {
                let kind = if e.warning { "warning" } else { "error" };
                println!(
                    "{:<18} {kind:<7} {}: {}",
                    e.code, e.element, e.specification
                );
            }
        }
        "json" => {
            let rows: Vec<_> = all
                .iter()
                .map(|e| {
                    serde_json::json!({
                        "list": e.list, "rule": e.code, "element": e.element,
                        "severity": if e.warning { "Warning" } else { "Error" },
                        "specification": e.specification,
                    })
                })
                .collect();
            println!("{}", serde_json::to_string_pretty(&rows)?);
        }
        "markdown" => {
            let mut lists: Vec<&str> = all.iter().map(|e| e.list).collect();
            lists.dedup();
            for list in lists {
                println!("### {list}\n\n{}", rules::markdown(list));
            }
        }
        other => {
            return Err(format!("unknown format {other:?}: use text, json or markdown").into());
        }
    }
    Ok(())
}

/// Run the Lean target gate on a target model.
fn run_target_gate(target: &qed_model::target::Target) -> Result<Vec<Diagnostic>> {
    run_checker(&["--target"], &canonical::to_string(target)?)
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

/// The bounded view of a model for a fixed-size target, as JSON: what a
/// cartridge for that target generates from (`model/self/bounded.tuml`).
fn view(file: &str, target: &str, procedures: bool, transformed: bool) -> Result<()> {
    let t = qed_cartridge_api::targets::by_name(target).ok_or_else(|| {
        format!("unknown target {target:?}: use c, rust, systemverilog, wit or lean")
    })?;
    let model = qed_model::lowering::lower(&load_model(file)?);
    if procedures {
        let p = if transformed {
            qed_cartridge_api::procedure::transformed(&model, t)
        } else {
            qed_cartridge_api::procedure::procedures(&model, t)
        }
        .map_err(|e| format!("{file}: {e}"))?;
        print!("{}", canonical::to_string(&p)?);
        return Ok(());
    }
    let v = qed_cartridge_api::bounded::view(&model, t).map_err(|e| format!("{file}: {e}"))?;
    print!("{}", canonical::to_string(&v)?);
    Ok(())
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
        "target" => Start::Target,
        "transformation" => Start::Transformation,
        other => {
            return Err(format!(
                "unknown start symbol {other:?}: use model, patch, target or transformation"
            )
            .into());
        }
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
        other => {
            return Err(format!("unknown format {other:?}: use ebnf, gbnf or lark").into());
        }
    };
    print!("{text}");
    Ok(())
}

/// `qed schema --dir DIR [--check]`: every published schema, the IR in one
/// file per package (step 32c).
fn schema_dir(dir: &str, check: bool) -> Result<()> {
    let mut stale = Vec::new();
    for (path, text) in canonical::schema_files()? {
        let path = std::path::Path::new(dir).join(path);
        if check {
            if std::fs::read_to_string(&path).ok().as_deref() != Some(text.as_str()) {
                stale.push(path.display().to_string());
            }
        } else {
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent)?;
            }
            std::fs::write(&path, text)?;
            println!("wrote {}", path.display());
        }
    }
    if stale.is_empty() {
        Ok(())
    } else {
        Err(format!("stale, run qed schema --dir {dir}: {}", stale.join(", ")).into())
    }
}
