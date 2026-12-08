//! `qed trace`: from a place in generated code to the model element it
//! comes from. Generators write the model element of each function and
//! branch in a comment (`/* Pump.Therapy[Running->Alarmed on occlusion] */`,
//! ``/// Model element `Probe`.``); a finding of a compiler or an analyzer
//! (gcc, clippy, cppcheck MISRA, Verilator) at `file:line` is traced to the
//! nearest such element above it, and from there to its line in the model.
//! Safety standards ask for this traceability from code back to the
//! requirement (DO-178C, ISO 26262 part 6).

use std::io::BufRead;

use qed_model::tuml::{self, SourceMap};

/// The model element a line of a generated text comes from: the most
/// specific element id written in a comment on that line or above it.
pub fn element_at(text: &str, line: usize, map: &SourceMap) -> Option<String> {
    let lines: Vec<&str> = text.lines().collect();
    let last = line.checked_sub(1)?.min(lines.len().checked_sub(1)?);
    for l in lines[..=last].iter().rev() {
        let Some(comment) = comment(l) else {
            continue;
        };
        if let Some(id) = mentioned(comment, map) {
            // A list of transitions in a function's documentation: the
            // line is in the function, not in the last one listed.
            let item = comment.trim_start().starts_with("- ");
            return Some(match id.split_once('[') {
                Some((machine, _)) if item => machine.to_string(),
                _ => id,
            });
        }
    }
    None
}

/// The comment part of a line, in the languages qed generates.
fn comment(l: &str) -> Option<&str> {
    let t = l.trim_start();
    for lead in ["///", "//!", "*", "#", "--"] {
        if let Some(rest) = t.strip_prefix(lead) {
            return Some(rest);
        }
    }
    ["//", "/*"]
        .iter()
        .filter_map(|m| l.find(m).map(|at| &l[at + m.len()..]))
        .next()
}

/// The longest element id written in a comment, as a whole word.
fn mentioned(comment: &str, map: &SourceMap) -> Option<String> {
    let ident = |c: char| c.is_alphanumeric() || c == '_';
    map.keys()
        .filter(|id| {
            comment.match_indices(id.as_str()).any(|(at, _)| {
                let before = comment[..at].chars().next_back();
                let after = comment[at + id.len()..].chars().next();
                !before.is_some_and(|c| ident(c) || c == '.')
                    && !after.is_some_and(|c| ident(c) || c == '[')
            })
        })
        .max_by_key(|id| id.len())
        .cloned()
}

/// `path:line` in a finding (`gcc`: `f.c:12:5: warning: …`; `rustc`: `-->
/// f.rs:12:5`; cppcheck: `[f.c:12]`), when the path is a file.
fn place(finding: &str) -> Option<(String, usize)> {
    for (at, _) in finding.match_indices(':') {
        let digits: String = finding[at + 1..]
            .chars()
            .take_while(char::is_ascii_digit)
            .collect();
        if digits.is_empty() {
            continue;
        }
        let start = finding[..at]
            .rfind(|c: char| c.is_whitespace() || c == '[' || c == '(')
            .map_or(0, |s| s + 1);
        let path = &finding[start..at];
        if !path.is_empty() && std::path::Path::new(path).is_file() {
            return Some((path.to_string(), digits.parse().ok()?));
        }
    }
    None
}

/// The code lines of a generated text (not blank, not only a comment or a
/// brace), how many trace to an element, and how many to one finer than a
/// class (an attribute, a rule, a state machine, a transition).
pub fn coverage(text: &str, map: &SourceMap) -> (usize, usize, usize) {
    let (mut code, mut traced, mut fine) = (0, 0, 0);
    for (i, l) in text.lines().enumerate() {
        let t = l.trim();
        let only_comment = ["//", "/*", "*", "#", "--"]
            .iter()
            .any(|c| t.starts_with(c));
        if t.is_empty() || only_comment || t.chars().all(|c| "{}()[];,".contains(c)) {
            continue;
        }
        code += 1;
        if let Some(id) = element_at(text, i + 1, map) {
            traced += 1;
            if id.contains('.') || id.contains('[') {
                fine += 1;
            }
        }
    }
    (code, traced, fine)
}

/// `qed trace MODEL [FILE:LINE...]`: each place, or each finding read from
/// standard input followed by the model line it comes from.
pub fn run(model: &str, places: &[&str]) -> Result<(), String> {
    let text = std::fs::read_to_string(model).map_err(|e| format!("{model}: {e}"))?;
    let (_, map) = tuml::parse_all(&text).map_err(|e| {
        format!(
            "{model}: the model does not read: {}",
            e.first().map_or(String::new(), |e| e.message.clone())
        )
    })?;
    let lines: Vec<&str> = text.lines().collect();
    let describe = |file: &str, line: usize| -> Option<String> {
        let generated = std::fs::read_to_string(file).ok()?;
        let id = element_at(&generated, line, &map)?;
        let pos = map.get(&id)?;
        let source = lines.get(pos.line as usize - 1).map_or("", |l| l.trim());
        Some(format!(
            "{model}:{}:{}: {id}: {source}",
            pos.line, pos.column
        ))
    };
    if let ["--coverage", files @ ..] = places {
        let (mut all, mut all_traced, mut all_fine) = (0, 0, 0);
        for f in files {
            let generated = std::fs::read_to_string(f).map_err(|e| format!("{f}: {e}"))?;
            let (code, traced, fine) = coverage(&generated, &map);
            println!(
                "{f}: {traced} of {code} code lines traced, {fine} to an element within a class"
            );
            all += code;
            all_traced += traced;
            all_fine += fine;
        }
        println!(
            "all: {all_traced} of {all} code lines traced, {all_fine} to an element within a class"
        );
        return Ok(());
    }
    if !places.is_empty() {
        for p in places {
            let (file, line) = p
                .rsplit_once(':')
                .and_then(|(f, l)| Some((f, l.parse::<usize>().ok()?)))
                .ok_or_else(|| format!("{p}: expected FILE:LINE"))?;
            match describe(file, line) {
                Some(d) => println!("{d}"),
                None => println!("{p}: no model element"),
            }
        }
        return Ok(());
    }
    for finding in std::io::stdin().lock().lines() {
        let finding = finding.map_err(|e| e.to_string())?;
        println!("{finding}");
        if let Some((file, line)) = place(&finding)
            && let Some(d) = describe(&file, line)
        {
            let indent: String = finding.chars().take_while(|c| c.is_whitespace()).collect();
            println!("{indent}  = model: {d}");
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const PUMP: &str = include_str!("../../../model/domain/pump.tuml");
    const C: &str = include_str!("../../../generated/embedded/pump/c-embedded/pump.c");
    const RS: &str = include_str!("../../../generated/embedded/pump/rust-no-std/src/lib.rs");

    fn line_of(text: &str, needle: &str) -> usize {
        text.lines().position(|l| l.contains(needle)).unwrap() + 1
    }

    #[test]
    fn a_line_of_a_branch_traces_to_its_transition() {
        let (_, map) = tuml::parse_all(PUMP).unwrap();
        // The line after the branch's comment, in C and in Rust.
        for (text, comment) in [(C, "/* "), (RS, "// ")] {
            let id = "Pump.Therapy[Running->Alarmed on occlusion]";
            let at = line_of(text, &format!("{comment}{id}")) + 1;
            assert_eq!(
                element_at(text, at, &map).as_deref(),
                Some("Pump.Therapy[Running->Alarmed on occlusion]")
            );
        }
        // The rule checked in `rules_hold`.
        let at = line_of(RS, "rule \"never more than programmed\"") + 1;
        assert_eq!(
            element_at(RS, at, &map).as_deref(),
            Some("Pump.neverMoreThanProgrammed")
        );
    }

    #[test]
    fn a_line_after_a_list_of_transitions_traces_to_the_machine() {
        let (_, map) = tuml::parse_all(PUMP).unwrap();
        let at = line_of(RS, "pub fn occlusion(") + 1;
        assert_eq!(element_at(RS, at, &map).as_deref(), Some("Pump.Therapy"));
    }

    #[test]
    fn findings_name_their_place() {
        let f = "generated/embedded/pump/c-embedded/pump.c";
        // Paths are relative to the crate when tests run.
        let path = format!("../../{f}");
        assert_eq!(
            place(&format!("{path}:12:5: warning: conversion")),
            Some((path.clone(), 12))
        );
        assert_eq!(
            place(&format!("[{path}:40] (style) misra-c2012-10.4")),
            Some((path.clone(), 40))
        );
        assert_eq!(
            place(&format!("   --> {path}:7:9")),
            Some((path.clone(), 7))
        );
        assert_eq!(place("no place here: 12"), None);
    }
}
