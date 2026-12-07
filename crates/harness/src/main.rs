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
