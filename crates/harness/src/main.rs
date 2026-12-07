//! `qed`: the harness command line.

use std::process::ExitCode;

use qed_model::{canonical, ir::Model, tuml};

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
