//! Command cartridges (step 49): programs outside qed that generate files
//! from a model, named in a profile (`[commands.plates]`).
//!
//! qed writes one JSON object on the program's standard input:
//! `{"format": "qed.command.v1", "cartridge": NAME, "model": IR,
//! "profile": PROFILE}`, the model with the classes, associations and
//! instances of the models it uses. The program writes one JSON object on
//! its standard output: `{"format": "qed.command.v1", "files": [{"path":
//! P, "text": T} | {"path": P, "base64": B}], "refusals": [{"element": E,
//! "reason": R}]}`, and exits with 0. qed checks the paths, runs the
//! program a second time (always, or only with `--check`) and compares the
//! files byte for byte, so a program that is not deterministic is refused.

use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use qed_model::ir::Model;
use serde_json::{Value, json};

use crate::Result;

pub const FORMAT: &str = "qed.command.v1";

/// Set by `qed gen --check`: a command with `rerun = "on-check"` then runs
/// twice.
pub static CHECKING: AtomicBool = AtomicBool::new(false);

pub type Files = BTreeMap<String, Vec<u8>>;

/// The files the command `name` of `profile` makes from `model`.
pub fn run(
    name: &str,
    command: &qed_mda::profile::Command,
    model: &Model,
    profile: &qed_mda::Profile,
) -> Result<Files> {
    let input = json!({
        "format": FORMAT,
        "cartridge": name,
        "model": serde_json::to_value(model)?,
        "profile": serde_json::to_value(profile.to_model())?,
    });
    let input = qed_model::canonical::to_string(&input)?;
    let first = once(name, command, &input)?;
    let twice = match command.rerun {
        qed_mda::profile::Rerun::Always => true,
        qed_mda::profile::Rerun::OnCheck => CHECKING.load(Ordering::Relaxed),
    };
    if twice {
        let second = once(name, command, &input)?;
        if let Some(path) = first
            .iter()
            .find(|(p, b)| second.get(*p) != Some(*b))
            .map(|(p, _)| p.clone())
            .or_else(|| second.keys().find(|p| !first.contains_key(*p)).cloned())
        {
            return Err(format!(
                "command `{name}` is not deterministic: two runs on the same input give different {path}; take every choice from the model or the profile (a seed), never from the clock or the system"
            )
            .into());
        }
    }
    Ok(first)
}

/// One run of the program on `input`.
fn once(name: &str, command: &qed_mda::profile::Command, input: &str) -> Result<Files> {
    let program = &command.program;
    let mut child = Command::new(&program[0])
        .args(&program[1..])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("command `{name}`: cannot run {}: {e}", program[0]))?;
    let mut stdin = child.stdin.take().expect("piped");
    let input = input.to_string();
    let writer = std::thread::spawn(move || {
        // A program that does not read its input closes the pipe early.
        let _ = stdin.write_all(input.as_bytes());
    });
    let mut stdout = child.stdout.take().expect("piped");
    let reader = std::thread::spawn(move || {
        let mut out = Vec::new();
        stdout.read_to_end(&mut out).map(|_| out)
    });
    let mut stderr = child.stderr.take().expect("piped");
    let errors = std::thread::spawn(move || {
        let mut out = String::new();
        let _ = stderr.read_to_string(&mut out);
        out
    });
    let deadline = command
        .timeout_seconds
        .map(|s| Instant::now() + Duration::from_secs(s.unsigned_abs()));
    let status = loop {
        if let Some(status) = child.try_wait()? {
            break status;
        }
        if deadline.is_some_and(|d| Instant::now() > d) {
            let _ = child.kill();
            let _ = child.wait();
            return Err(format!(
                "command `{name}` took more than {} seconds; it was stopped",
                command.timeout_seconds.unwrap_or_default()
            )
            .into());
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    let _ = writer.join();
    let out = reader.join().map_err(|_| "reading the output failed")??;
    let err = errors.join().unwrap_or_default();
    if !status.success() {
        return Err(format!(
            "command `{name}` failed ({status}){}",
            if err.trim().is_empty() {
                String::new()
            } else {
                format!(":\n{}", err.trim_end())
            }
        )
        .into());
    }
    output(name, &out)
}

/// The files of a program's output, or its refusals as an error.
fn output(name: &str, out: &[u8]) -> Result<Files> {
    let bad = |what: &str| format!("command `{name}`: {what}");
    let v: Value = serde_json::from_slice(out)
        .map_err(|e| bad(&format!("the output is not one JSON object: {e}")))?;
    if v["format"] != FORMAT {
        return Err(bad(&format!("the output's format is not \"{FORMAT}\"")).into());
    }
    if let Some(refusals) = v["refusals"].as_array().filter(|r| !r.is_empty()) {
        let lines: Vec<String> = refusals
            .iter()
            .map(|r| {
                format!(
                    "  {}: {}",
                    r["element"].as_str().unwrap_or("?"),
                    r["reason"].as_str().unwrap_or("?")
                )
            })
            .collect();
        return Err(bad(&format!("refuses the model:\n{}", lines.join("\n"))).into());
    }
    let mut files = Files::new();
    for f in v["files"]
        .as_array()
        .ok_or_else(|| bad("the output has no \"files\" list"))?
    {
        let path = f["path"]
            .as_str()
            .ok_or_else(|| bad("a file has no path"))?;
        let safe = !path.is_empty()
            && !path.starts_with('/')
            && !path.contains('\\')
            && path
                .split('/')
                .all(|p| !p.is_empty() && p != "." && p != "..");
        if !safe {
            return Err(bad(&format!(
                "the path \"{path}\" is not a relative path inside the output"
            ))
            .into());
        }
        let bytes = match (f["text"].as_str(), f["base64"].as_str()) {
            (Some(t), None) => t.as_bytes().to_vec(),
            (None, Some(b)) => base64(b).ok_or_else(|| bad(&format!("{path}: bad base64")))?,
            _ => return Err(bad(&format!("{path}: give either \"text\" or \"base64\"")).into()),
        };
        if files.insert(path.to_string(), bytes).is_some() {
            return Err(bad(&format!("{path} is written twice")).into());
        }
    }
    Ok(files)
}

/// Standard base64 (RFC 4648, with padding), or `None`.
fn base64(text: &str) -> Option<Vec<u8>> {
    let value = |c: u8| -> Option<u32> {
        Some(match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        } as u32)
    };
    let bytes: Vec<u8> = text.bytes().filter(|c| !c.is_ascii_whitespace()).collect();
    if !bytes.len().is_multiple_of(4) {
        return None;
    }
    let mut out = Vec::with_capacity(bytes.len() / 4 * 3);
    for chunk in bytes.chunks(4) {
        let pad = chunk.iter().rev().take_while(|&&c| c == b'=').count();
        if pad > 2 {
            return None;
        }
        let mut n = 0u32;
        for &c in &chunk[..4 - pad] {
            n = n << 6 | value(c)?;
        }
        n <<= 6 * pad as u32;
        let three = [(n >> 16) as u8, (n >> 8) as u8, n as u8];
        out.extend_from_slice(&three[..3 - pad]);
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_decodes_padding() {
        assert_eq!(base64("aGk=").as_deref(), Some(&b"hi"[..]));
        assert_eq!(base64("aGkh").as_deref(), Some(&b"hi!"[..]));
        assert_eq!(base64("aA==").as_deref(), Some(&b"h"[..]));
        assert_eq!(base64("a"), None);
    }

    #[test]
    fn paths_stay_inside_the_output() {
        for bad in ["/etc/x", "../x", "a/../b", "a//b", ""] {
            let out = format!(
                r#"{{"format":"{FORMAT}","files":[{{"path":"{bad}","text":""}}],"refusals":[]}}"#
            );
            assert!(output("t", out.as_bytes()).is_err(), "{bad}");
        }
    }

    #[test]
    fn refusals_are_errors() {
        let out = format!(
            r#"{{"format":"{FORMAT}","files":[],"refusals":[{{"element":"Home","reason":"no rooms"}}]}}"#
        );
        let e = output("t", out.as_bytes()).unwrap_err().to_string();
        assert!(e.contains("Home: no rooms"), "{e}");
    }
}
