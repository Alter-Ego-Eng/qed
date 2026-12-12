//! `qed trace`: from a place in generated code to the model element it
//! comes from. Generators write the model element of each function and
//! branch in a comment (`/* Pump.Therapy[Running->Alarmed on occlusion] */`,
//! ``/// Model element `Probe`.``); a finding of a compiler or an analyzer
//! (gcc, clippy, cppcheck MISRA, Verilator) at `file:line` is traced to the
//! nearest such element above it, and from there to its line in the model.
//! Safety standards ask for this traceability from code back to the
//! requirement (DO-178C, ISO 26262 part 6).

use std::io::BufRead;
use std::path::Path;

use qed_model::trace::{Span, Trace, TracedFile};
use qed_model::tuml::{self, SourceMap};

/// The model element a line of a generated text comes from: the most
/// specific element id written in a comment on that line or above it.
pub fn element_at(text: &str, line: usize, map: &SourceMap) -> Option<String> {
    let line = i64::try_from(line).ok()?;
    spans(text, map)
        .into_iter()
        .find(|s| s.first <= line && line <= s.last)
        .map(|s| s.element)
}

/// The element a line names in a comment, if any.
fn named(l: &str, map: &SourceMap) -> Option<String> {
    let comment = comment(l)?;
    let id = mentioned(comment, map)?;
    // A list of transitions in a function's documentation: the lines after
    // it are in the function, not in the last transition listed.
    let item = comment.trim_start().starts_with("- ");
    Some(match id.split_once('[') {
        Some((machine, _)) if item => machine.to_string(),
        _ => id,
    })
}

/// The spans of a generated text: each line belongs to the last element
/// named in a comment on it or above it; consecutive lines of one element
/// make one span.
pub fn spans(text: &str, map: &SourceMap) -> Vec<Span> {
    let mut spans: Vec<Span> = Vec::new();
    let mut current: Option<String> = None;
    for (i, l) in text.lines().enumerate() {
        let n = i64::try_from(i + 1).unwrap_or(i64::MAX);
        if let Some(id) = named(l, map) {
            current = Some(id);
        }
        let Some(id) = &current else { continue };
        match spans.last_mut() {
            Some(s) if &s.element == id && s.last + 1 == n => s.last = n,
            _ => spans.push(Span {
                first: n,
                last: n,
                element: id.clone(),
                line: map.get(id).map_or(0, |p| i64::from(p.line)),
            }),
        }
    }
    spans
}

/// The trace of every generated file below `dir`, by path (sorted, with
/// `/` separators); files that are not text are left out.
pub fn of_dir(model: &str, dir: &Path, map: &SourceMap) -> Result<Trace, String> {
    let mut paths = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        for entry in std::fs::read_dir(&d).map_err(|e| format!("{}: {e}", d.display()))? {
            let p = entry.map_err(|e| e.to_string())?.path();
            if p.is_dir() {
                stack.push(p);
            } else {
                paths.push(p);
            }
        }
    }
    let mut files = Vec::new();
    for p in paths {
        let Ok(text) = std::fs::read_to_string(&p) else {
            continue;
        };
        let rel = p.strip_prefix(dir).unwrap_or(&p);
        let path = rel
            .components()
            .map(|c| c.as_os_str().to_string_lossy())
            .collect::<Vec<_>>()
            .join("/");
        files.push(TracedFile {
            path,
            spans: spans(&text, map),
        });
    }
    files.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(Trace {
        model: model.to_string(),
        files,
    })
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
    let spans = spans(text, map);
    let at = |line: usize| {
        let line = i64::try_from(line).unwrap_or(i64::MAX);
        spans
            .iter()
            .find(|s| s.first <= line && line <= s.last)
            .map(|s| s.element.clone())
    };
    for (i, l) in text.lines().enumerate() {
        let t = l.trim();
        let only_comment = ["//", "/*", "*", "#", "--"]
            .iter()
            .any(|c| t.starts_with(c));
        if t.is_empty() || only_comment || t.chars().all(|c| "{}()[];,".contains(c)) {
            continue;
        }
        code += 1;
        if let Some(id) = at(i + 1) {
            traced += 1;
            if id.contains('.') || id.contains('[') {
                fine += 1;
            }
        }
    }
    (code, traced, fine)
}

/// The requirements an element helps meet: those that name it, or an element
/// that contains it (its class, its state machine).
pub fn requirements_of(model: &qed_model::ir::Model, id: &str) -> Vec<String> {
    model
        .requirements
        .iter()
        .filter(|r| {
            r.satisfied_by.iter().any(|t| {
                id == t || id.starts_with(&format!("{t}.")) || id.starts_with(&format!("{t}["))
            })
        })
        .map(|r| format!("\"{}\"", r.name))
        .collect()
}

/// `qed trace MODEL [FILE:LINE...]`: each place, or each finding read from
/// standard input followed by the model line it comes from.
pub fn run(model: &str, places: &[&str]) -> Result<(), String> {
    let text = std::fs::read_to_string(model).map_err(|e| format!("{model}: {e}"))?;
    let (parsed, map) = tuml::parse_all(&text).map_err(|e| {
        format!(
            "{model}: the model does not read: {}",
            e.first().map_or(String::new(), |e| e.message.clone())
        )
    })?;
    if let ["--dir", dir] = places {
        let trace = of_dir(&parsed.name, Path::new(dir), &map)?;
        print!(
            "{}",
            qed_model::canonical::to_string(&trace).map_err(|e| e.to_string())?
        );
        return Ok(());
    }
    let lines: Vec<&str> = text.lines().collect();
    let describe = |file: &str, line: usize| -> Option<String> {
        let generated = std::fs::read_to_string(file).ok()?;
        let id = element_at(&generated, line, &map)?;
        let pos = map.get(&id)?;
        let source = lines.get(pos.line as usize - 1).map_or("", |l| l.trim());
        let meets = requirements_of(&parsed, &id);
        let meets = if meets.is_empty() {
            String::new()
        } else {
            format!(" (meets {})", meets.join(", "))
        };
        Some(format!(
            "{model}:{}:{}: {id}: {source}{meets}",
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

    /// The element of a line found by searching upwards from it, as
    /// `element_at` did before traces were spans.
    fn searched(text: &str, line: usize, map: &SourceMap) -> Option<String> {
        let lines: Vec<&str> = text.lines().collect();
        lines[..line].iter().rev().find_map(|l| named(l, map))
    }

    #[test]
    fn spans_cover_each_line_with_the_element_above_it() {
        let (_, map) = tuml::parse_all(PUMP).unwrap();
        for text in [C, RS] {
            let spans = spans(text, &map);
            for w in spans.windows(2) {
                assert!(w[0].last < w[1].first, "spans in order: {w:?}");
            }
            for line in 1..=text.lines().count() {
                assert_eq!(
                    element_at(text, line, &map),
                    searched(text, line, &map),
                    "line {line}"
                );
            }
            for s in &spans {
                assert!(s.first <= s.last && s.line > 0, "{s:?}");
            }
        }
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
