//! The deterministic ceiling on SWE-bench (roadmap step 19): what qed's
//! structure lift contributes to an agent, measured without any LLM.
//!
//! For each task, at its base commit with the task's test patch applied (as
//! the SWE-bench harness does before running tests):
//! 1. **localisation**: the rank of the gold patch's files among the source
//!    files ranked against the issue text;
//! 2. **impact**: the concepts the gold patch changes, the concepts and tests
//!    that depend on them (depth 1, 2, 3 and unlimited), and the share of the
//!    tests that must flip (FAIL_TO_PASS) and that must keep passing
//!    (PASS_TO_PASS) that the impact selects, against the size of the
//!    selection;
//! 3. **context**: approximate tokens (bytes / 4) of the gold files, of their
//!    outline, and of the changed concepts alone.
//!
//! The rules are fixed in `qed-lift`; tasks are split into a development
//! fifth and a held-out rest by a hash of their id, so that any tuning can
//! be done on the first and reported on the second.

use qed_lift::{Graph, Language};
use serde::Serialize;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::process::Command;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

const DEPTHS: [Option<u32>; 4] = [Some(1), Some(2), Some(3), None];

#[derive(Serialize)]
struct TaskResult {
    id: String,
    repo: String,
    split: &'static str,
    /// Why the task was skipped, if it was.
    #[serde(skip_serializing_if = "Option::is_none")]
    skipped: Option<String>,
    files: usize,
    concepts: usize,
    lift_ms: u128,
    gold_files: Vec<String>,
    /// 1-based rank of each gold file (0: not ranked, e.g. a new file).
    ranks: Vec<usize>,
    changed: Vec<String>,
    tests_total: usize,
    f2p: usize,
    f2p_mapped: usize,
    p2p: usize,
    p2p_mapped: usize,
    /// FAIL_TO_PASS tests that name a program run (a script, a test
    /// executable), not a test in the code, in a codebase with `main`s.
    f2p_program: usize,
    impact: Vec<ImpactAt>,
    tokens_gold_files: usize,
    tokens_outline: usize,
    tokens_changed: usize,
}

#[derive(Serialize)]
struct ImpactAt {
    depth: Option<u32>,
    concepts: usize,
    tests: usize,
    f2p_found: usize,
    p2p_found: usize,
    /// The impact reaches a `main`: the program tests are reached.
    reaches_main: bool,
}

/// `qed-bench swe TASKS.jsonl --repos DIR [--lang python,rust,c,cpp,go] [--split dev|test] [--only REPO] [--limit N] --out FILE`
///
/// TASKS: SWE-bench rows, or Multi-SWE-bench rows (read as SWE-bench's).
pub fn run(args: &[&str]) -> Result<()> {
    let (mut tasks, mut repos, mut out, mut only, mut limit, mut part) =
        (None, None, None, None, usize::MAX, None);
    let mut languages = vec![Language::Python];
    let mut it = args.iter();
    while let Some(a) = it.next() {
        let mut value = || it.next().copied().ok_or(format!("{a} needs a value"));
        match *a {
            "--repos" => repos = Some(value()?.to_string()),
            "--out" => out = Some(value()?.to_string()),
            "--only" => only = Some(value()?.to_string()),
            "--limit" => limit = value()?.parse()?,
            "--split" => part = Some(value()?.to_string()),
            "--lang" => {
                languages = value()?
                    .split(',')
                    .map(|v| Language::parse(v).ok_or(format!("unknown language {v:?}")))
                    .collect::<std::result::Result<_, _>>()?;
            }
            t if tasks.is_none() && !t.starts_with("--") => tasks = Some(t.to_string()),
            other => return Err(format!("unexpected argument {other:?}").into()),
        }
    }
    let tasks = tasks.ok_or("a TASKS.jsonl file is required")?;
    let repos = repos.ok_or("--repos is required")?;
    let out = out.ok_or("--out is required")?;
    let mut list: Vec<Value> = std::fs::read_to_string(&tasks)?
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| serde_json::from_str(l).map(normalise))
        .collect::<std::result::Result<_, _>>()?;
    list.retain(|t| only.as_deref().is_none_or(|r| str_of(t, "repo") == r));
    list.retain(|t| {
        part.as_deref()
            .is_none_or(|s| split(str_of(t, "instance_id")) == s)
    });
    list.sort_by(|a, b| {
        (str_of(a, "repo"), str_of(a, "instance_id"))
            .cmp(&(str_of(b, "repo"), str_of(b, "instance_id")))
    });
    list.truncate(limit);
    let mut results = Vec::new();
    for (n, t) in list.iter().enumerate() {
        let r =
            task(t, Path::new(&repos), &languages).unwrap_or_else(|e| skipped(t, e.to_string()));
        eprintln!(
            "[{}/{}] {} {}",
            n + 1,
            list.len(),
            r.id,
            r.skipped.as_deref().unwrap_or("ok")
        );
        results.push(r);
    }
    let summary = summarise(&results);
    let doc = serde_json::json!({ "summary": summary, "tasks": results });
    std::fs::write(&out, serde_json::to_string_pretty(&doc)? + "\n")?;
    println!("{}", serde_json::to_string_pretty(&summary)?);
    Ok(())
}

/// A Multi-SWE-bench row in SWE-bench's terms: `base.sha` is the base
/// commit, `fix_patch` the gold patch, the resolved issues the problem
/// statement, and the keys of `f2p_tests` and `p2p_tests` the tests.
fn normalise(mut t: Value) -> Value {
    let Some(fix) = t.get("fix_patch").cloned() else {
        return t;
    };
    let keys = |k: &str| -> Value {
        Value::Array(
            t.get(k)
                .and_then(Value::as_object)
                .map(|m| m.keys().map(|k| Value::String(k.clone())).collect())
                .unwrap_or_default(),
        )
    };
    let mut problem = format!("{}\n{}\n", str_of(&t, "title"), str_of(&t, "body"));
    for issue in t
        .get("resolved_issues")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
    {
        problem.push_str(&format!(
            "{}\n{}\n",
            str_of(issue, "title"),
            str_of(issue, "body")
        ));
    }
    let base = t
        .get("base")
        .and_then(|b| b.get("sha"))
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    let repo = format!("{}/{}", str_of(&t, "org"), str_of(&t, "repo"));
    let (f2p, p2p) = (keys("f2p_tests"), keys("p2p_tests"));
    let o = t.as_object_mut().expect("a JSON object");
    o.insert("patch".into(), fix);
    o.insert("base_commit".into(), Value::String(base));
    o.insert("problem_statement".into(), Value::String(problem));
    o.insert("repo".into(), Value::String(repo));
    o.insert("FAIL_TO_PASS".into(), f2p);
    o.insert("PASS_TO_PASS".into(), p2p);
    t
}

fn str_of<'a>(t: &'a Value, k: &str) -> &'a str {
    t.get(k).and_then(Value::as_str).unwrap_or("")
}

/// A list field that may be a JSON array or a string holding one.
fn list_of(t: &Value, k: &str) -> Vec<String> {
    let v = match t.get(k) {
        Some(Value::String(s)) => serde_json::from_str(s).unwrap_or(Value::Null),
        Some(v) => v.clone(),
        None => Value::Null,
    };
    v.as_array()
        .into_iter()
        .flatten()
        .filter_map(|x| x.as_str().map(String::from))
        .collect()
}

/// Development fifth or held-out rest, by FNV-1a of the task id.
fn split(id: &str) -> &'static str {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in id.bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    if h.is_multiple_of(5) { "dev" } else { "test" }
}

fn skipped(t: &Value, why: String) -> TaskResult {
    let id = str_of(t, "instance_id").to_string();
    TaskResult {
        split: split(&id),
        id,
        repo: str_of(t, "repo").into(),
        skipped: Some(why),
        files: 0,
        concepts: 0,
        lift_ms: 0,
        gold_files: vec![],
        ranks: vec![],
        changed: vec![],
        tests_total: 0,
        f2p: 0,
        f2p_mapped: 0,
        p2p: 0,
        p2p_mapped: 0,
        f2p_program: 0,
        impact: vec![],
        tokens_gold_files: 0,
        tokens_outline: 0,
        tokens_changed: 0,
    }
}

fn git(dir: &Path, args: &[&str], stdin: Option<&str>) -> Result<()> {
    let mut cmd = Command::new("git");
    cmd.arg("-C").arg(dir).args(args);
    let ok = if let Some(input) = stdin {
        use std::io::Write;
        cmd.stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null());
        let mut child = cmd.spawn()?;
        child
            .stdin
            .take()
            .ok_or("no stdin")?
            .write_all(input.as_bytes())?;
        child.wait()?.success()
    } else {
        cmd.output()?.status.success()
    };
    if ok {
        Ok(())
    } else {
        Err(format!("git {} failed", args.join(" ")).into())
    }
}

fn task(t: &Value, repos: &Path, languages: &[Language]) -> Result<TaskResult> {
    let id = str_of(t, "instance_id").to_string();
    let repo = str_of(t, "repo").to_string();
    let dir = repos.join(repo.replace('/', "__"));
    git(
        &dir,
        &["checkout", "-q", "-f", str_of(t, "base_commit")],
        None,
    )?;
    git(&dir, &["clean", "-q", "-f", "-d", "-x"], None)?;
    git(&dir, &["apply", "-"], Some(str_of(t, "test_patch")))?;
    let started = std::time::Instant::now();
    let g = Graph::lift_languages(&dir, languages)?;
    let lift_ms = started.elapsed().as_millis();

    // The gold patch: files, and old-file lines changed (or next to an insertion).
    let hunks = changed_lines(str_of(t, "patch"));
    let gold_files: Vec<String> = hunks
        .keys()
        .filter(|f| Language::source(f))
        .cloned()
        .collect();
    let ranked = g.rank_files(str_of(t, "problem_statement"));
    let ranks: Vec<usize> = gold_files
        .iter()
        .map(|f| ranked.iter().position(|(r, _)| r == f).map_or(0, |p| p + 1))
        .collect();
    // QED_BENCH_SHOW_TOP=N prints the first N files of each ranking (for
    // studying misses), on stderr.
    if let Some(n) = std::env::var("QED_BENCH_SHOW_TOP")
        .ok()
        .and_then(|v| v.parse::<usize>().ok())
    {
        eprintln!("== {id} gold {gold_files:?} at {ranks:?}");
        for (k, (f, s)) in ranked.iter().take(n).enumerate() {
            eprintln!("   {:>2} {s:>7.2} {f}", k + 1);
        }
    }
    let mut changed = BTreeSet::new();
    for (file, lines) in &hunks {
        for &l in lines {
            if let Some(c) = g.at(file, l) {
                changed.insert(c.id.clone());
            }
        }
    }

    // Tests: every test concept; the ones that must flip or keep passing.
    let all_tests: BTreeSet<&String> = g.concepts.keys().filter(|id| g.is_test(id)).collect();
    let test_files: BTreeSet<String> = changed_lines(str_of(t, "test_patch")).into_keys().collect();
    let map = |names: &[String]| -> Vec<Option<String>> {
        names
            .iter()
            .map(|n| test_concept(&g, n, &test_files))
            .collect()
    };
    let f2p = list_of(t, "FAIL_TO_PASS");
    let p2p = list_of(t, "PASS_TO_PASS");
    let f2p_ids = map(&f2p);
    let p2p_ids = map(&p2p);
    let mains = g.mains();
    let f2p_program = if mains.is_empty() {
        0
    } else {
        f2p_ids.iter().filter(|id| id.is_none()).count()
    };
    let mut impact = Vec::new();
    for d in DEPTHS {
        let set = g.impact(&changed, d);
        // A test class or a test file, as runners name them, is reached
        // when one of the tests inside it is.
        let reached = |id: &String| {
            let inside = format!("{id}.");
            set.contains(id)
                || set
                    .range::<String, _>(inside.clone()..)
                    .take_while(|t| t.starts_with(&inside))
                    .any(|t| g.is_test(t))
        };
        let found = |ids: &[Option<String>]| ids.iter().flatten().filter(|id| reached(id)).count();
        impact.push(ImpactAt {
            depth: d,
            concepts: set.len(),
            tests: set.iter().filter(|id| g.is_test(id)).count(),
            f2p_found: found(&f2p_ids),
            p2p_found: found(&p2p_ids),
            reaches_main: mains.iter().any(|m| set.contains(m)),
        });
    }

    // Context, in approximate tokens.
    let tok = |bytes: usize| bytes.div_ceil(4);
    let mut gold_bytes = 0;
    let mut outline_bytes = 0;
    let mut texts: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for f in &gold_files {
        if let Ok(s) = std::fs::read_to_string(dir.join(f)) {
            gold_bytes += s.len();
            outline_bytes += g.outline(f).len();
            texts.insert(f.clone(), s.lines().map(String::from).collect());
        }
    }
    let mut changed_bytes = 0;
    for id in &changed {
        let c = &g.concepts[id];
        if let Some(lines) = texts.get(&c.file) {
            let (s, e) = (c.start as usize, (c.end as usize).min(lines.len()));
            if c.kind == qed_lift::Kind::Module {
                continue; // a change at module level: counted with the outline
            }
            changed_bytes += lines[s.saturating_sub(1)..e]
                .iter()
                .map(|l| l.len() + 1)
                .sum::<usize>();
        }
    }
    Ok(TaskResult {
        split: split(&id),
        id,
        repo,
        skipped: None,
        files: g.modules.len(),
        concepts: g.concepts.len(),
        lift_ms,
        gold_files,
        ranks,
        changed: changed.into_iter().collect(),
        tests_total: all_tests.len(),
        f2p: f2p.len(),
        f2p_mapped: f2p_ids.iter().flatten().count(),
        p2p: p2p.len(),
        p2p_mapped: p2p_ids.iter().flatten().count(),
        f2p_program,
        impact,
        tokens_gold_files: tok(gold_bytes),
        tokens_outline: tok(outline_bytes),
        tokens_changed: tok(changed_bytes),
    })
}

/// Old-file lines a unified diff changes, per file: removed lines, and the
/// lines on both sides of an insertion.
fn changed_lines(diff: &str) -> BTreeMap<String, BTreeSet<u32>> {
    let mut out: BTreeMap<String, BTreeSet<u32>> = BTreeMap::new();
    let mut file: Option<String> = None;
    let mut old = 0u32;
    for l in diff.lines() {
        if let Some(f) = l.strip_prefix("--- ") {
            file = f.strip_prefix("a/").map(String::from); // `/dev/null`: a new file
        } else if l.starts_with("+++ ") {
            if file.is_none() {
                file = None;
            }
        } else if let Some(h) = l.strip_prefix("@@ -") {
            old = h
                .split([',', ' '])
                .next()
                .and_then(|n| n.parse().ok())
                .unwrap_or(1);
        } else if let Some(f) = &file {
            let set = out.entry(f.clone()).or_default();
            match l.chars().next() {
                Some('-') => {
                    set.insert(old);
                    old += 1;
                }
                Some('+') => {
                    set.insert(old.saturating_sub(1).max(1));
                    set.insert(old);
                }
                _ => old += 1,
            }
        }
    }
    out.retain(|_, s| !s.is_empty());
    out
}

/// The concept of a test named as SWE-bench names it:
/// `path/test_x.py::Class::test_m[param]` (pytest), `test_m (module.Class)`
/// (Django's runner), or a bare `test_m` (SymPy's, Go's `TestX/case`),
/// looked up in the files the test patch touches first.
fn test_concept(g: &Graph, name: &str, test_files: &BTreeSet<String>) -> Option<String> {
    // A concept's own name: a Java test class (`org.acme.StringsTest`).
    if g.concepts.contains_key(name) {
        return Some(name.to_string());
    }
    // Gradle: `org.acme.StringsTest > joinsTwo`.
    if let Some((class, method)) = name.split_once(" > ") {
        let id = format!(
            "{class}.{}",
            method.split('(').next().unwrap_or(method).trim()
        );
        if g.concepts.contains_key(&id) {
            return Some(id);
        }
    }
    // JavaScript runners: `path/x.test.ts:title`, a test file, or a title.
    if let Some(id) = titled_test(g, name, test_files) {
        return Some(id);
    }
    let name = name.split('[').next().unwrap_or(name).trim();
    // Go's subtests (`TestRun/empty_input`) belong to their test function.
    let name = if name.contains("::") {
        name
    } else {
        name.split('/').next().unwrap_or(name)
    };
    if let Some((path, rest)) = name.split_once("::") {
        if let Some(module) = g.modules.get(path) {
            let id = format!("{module}.{}", rest.replace("::", "."));
            return g.concepts.contains_key(&id).then_some(id);
        }
        // Rust's test harness: `module::path::test`, relative to its crate.
        let suffix = format!(".{}", name.replace("::", "."));
        let mut found: Vec<&String> = g
            .concepts
            .keys()
            .filter(|k| k.ends_with(&suffix) && g.is_test(k))
            .collect();
        found.sort_by_key(|k| (!test_files.contains(&g.concepts[*k].file), k.len()));
        return found.first().map(|s| s.to_string());
    }
    if let Some((test, owner)) = name.split_once(" (") {
        let owner = owner.trim_end_matches(')');
        let owner = owner.strip_suffix(&format!(".{test}")).unwrap_or(owner);
        let id = format!("{owner}.{test}");
        if g.concepts.contains_key(&id) {
            return Some(id);
        }
        // The runner may name modules relative to another directory.
        let suffix = format!(".{id}");
        return g
            .concepts
            .keys()
            .find(|k| k.ends_with(&suffix) && g.is_test(k))
            .cloned();
    }
    if name.contains(' ') {
        return None; // a docstring line, as Django's runner prints it
    }
    let suffix = format!(".{name}");
    let mut found = test_files
        .iter()
        .flat_map(|f| g.in_file(f))
        .filter(|c| c.id.ends_with(&suffix))
        .map(|c| c.id.clone());
    if let Some(f) = found.next() {
        return Some(f);
    }
    // googletest's `Suite.Name`, anywhere.
    if name.contains('.') {
        let mut all: Vec<&String> = g
            .concepts
            .keys()
            .filter(|k| k.ends_with(&suffix) && g.is_test(k))
            .collect();
        all.sort_by_key(|k| k.len());
        return all.first().map(|s| s.to_string());
    }
    None
}

/// A test named as JavaScript runners name it: `file:title`, Vitest's
/// `file > describe > title`, `file` (all its tests), or a title alone. A
/// title is a test's own, or joined with the titles of the `describe`
/// blocks around it. A file may be named from outside the repository
/// (`/home/repo/packages/…`).
fn titled_test(g: &Graph, name: &str, test_files: &BTreeSet<String>) -> Option<String> {
    let js = |f: &str| qed_lift::ts::is_source(f);
    // The file as the graph knows it: the longest suffix of the path it has.
    let file = |path: &str| -> Option<String> {
        let mut p = path.trim_start_matches('/');
        loop {
            if g.modules.contains_key(p) {
                return Some(p.to_string());
            }
            p = p.split_once('/')?.1;
        }
    };
    let chain = |c: &qed_lift::Concept| {
        let mut parts = vec![c.signature.trim().to_string()];
        let mut cur = c.parent.as_ref().and_then(|p| g.concepts.get(p));
        while let Some(p) = cur.filter(|p| p.test) {
            parts.push(p.signature.trim().to_string());
            cur = p.parent.as_ref().and_then(|q| g.concepts.get(q));
        }
        parts.reverse();
        parts
    };
    let titled = |c: &qed_lift::Concept, titles: &[&str]| {
        c.test
            && js(&c.file)
            && match titles {
                [one] => c.signature.trim() == *one || chain(c).join(" ") == *one,
                many => chain(c).iter().eq(many.iter()),
            }
    };
    let (path, titles): (&str, Vec<&str>) = if name.contains(" > ") {
        let mut parts = name.split(" > ").map(str::trim);
        (parts.next()?, parts.collect())
    } else if let Some((f, t)) = name.split_once(':').filter(|(f, _)| js(f)) {
        (f, vec![t.trim()])
    } else if js(name) {
        return file(name).and_then(|f| g.modules.get(&f).cloned());
    } else {
        ("", vec![name.trim()])
    };
    if !path.is_empty() {
        let f = file(path)?;
        return g
            .in_file(&f)
            .find(|c| titled(c, &titles))
            .map(|c| c.id.clone());
    }
    let mut found: Vec<&qed_lift::Concept> =
        g.concepts.values().filter(|c| titled(c, &titles)).collect();
    found.sort_by_key(|c| (!test_files.contains(&c.file), c.id.len()));
    found.first().map(|c| c.id.clone())
}

#[derive(Serialize, Default)]
struct Summary {
    split: String,
    tasks: usize,
    skipped: usize,
    /// Share of tasks whose first gold file ranks within the top k.
    top1: f64,
    top5: f64,
    top10: f64,
    /// Share of tasks whose gold files all rank within the top 10.
    all_top10: f64,
    /// Per depth: recall of FAIL_TO_PASS and PASS_TO_PASS tests (over the
    /// mapped ones), and the median share of the repository's tests selected.
    impact: Vec<(String, f64, f64, f64)>,
    f2p_mapped: f64,
    /// FAIL_TO_PASS tests that are program runs, and per depth the share of
    /// them whose task's impact reaches a `main`.
    f2p_program: usize,
    impact_program: Vec<(String, f64)>,
    median_tokens_gold_files: usize,
    median_tokens_outline: usize,
    median_tokens_changed: usize,
    median_lift_ms: u128,
}

fn median<T: Copy + Ord + Default>(mut v: Vec<T>) -> T {
    v.sort();
    v.get(v.len() / 2).copied().unwrap_or_default()
}

fn summarise(results: &[TaskResult]) -> Vec<Summary> {
    ["dev", "test", "all"]
        .iter()
        .map(|s| {
            let all: Vec<&TaskResult> = results
                .iter()
                .filter(|r| *s == "all" || r.split == *s)
                .collect();
            let ok: Vec<&&TaskResult> = all
                .iter()
                .filter(|r| r.skipped.is_none() && !r.gold_files.is_empty())
                .collect();
            let n = ok.len().max(1) as f64;
            let first = |r: &TaskResult| {
                r.ranks
                    .iter()
                    .copied()
                    .filter(|&k| k > 0)
                    .min()
                    .unwrap_or(usize::MAX)
            };
            let share =
                |f: &dyn Fn(&TaskResult) -> bool| ok.iter().filter(|r| f(r)).count() as f64 / n;
            let mut impact = Vec::new();
            for (i, d) in DEPTHS.iter().enumerate() {
                let (mut f, mut fm, mut p, mut pm) = (0, 0, 0, 0);
                let mut sel = Vec::new();
                for r in &ok {
                    f += r.impact[i].f2p_found;
                    fm += r.f2p_mapped;
                    p += r.impact[i].p2p_found;
                    pm += r.p2p_mapped;
                    sel.push(r.impact[i].tests * 10_000 / r.tests_total.max(1));
                }
                let name = d.map_or("all".to_string(), |d| d.to_string());
                impact.push((
                    name,
                    f as f64 / fm.max(1) as f64,
                    p as f64 / pm.max(1) as f64,
                    median(sel) as f64 / 10_000.0,
                ));
            }
            let programs: usize = ok.iter().map(|r| r.f2p_program).sum();
            let impact_program = DEPTHS
                .iter()
                .enumerate()
                .map(|(i, d)| {
                    let reached: usize = ok
                        .iter()
                        .filter(|r| r.impact[i].reaches_main)
                        .map(|r| r.f2p_program)
                        .sum();
                    (
                        d.map_or("all".to_string(), |d| d.to_string()),
                        reached as f64 / programs.max(1) as f64,
                    )
                })
                .collect();
            let (f2p, f2pm): (usize, usize) = ok
                .iter()
                .fold((0, 0), |a, r| (a.0 + r.f2p, a.1 + r.f2p_mapped));
            Summary {
                split: s.to_string(),
                tasks: all.len(),
                skipped: all.len() - ok.len(),
                top1: share(&|r| first(r) <= 1),
                top5: share(&|r| first(r) <= 5),
                top10: share(&|r| first(r) <= 10),
                all_top10: share(&|r| r.ranks.iter().all(|&k| k > 0 && k <= 10)),
                impact,
                f2p_mapped: f2pm as f64 / f2p.max(1) as f64,
                f2p_program: programs,
                impact_program,
                median_tokens_gold_files: median(ok.iter().map(|r| r.tokens_gold_files).collect()),
                median_tokens_outline: median(ok.iter().map(|r| r.tokens_outline).collect()),
                median_tokens_changed: median(ok.iter().map(|r| r.tokens_changed).collect()),
                median_lift_ms: median(ok.iter().map(|r| r.lift_ms).collect()),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn diff_lines_and_test_names() {
        let diff = "diff --git a/p/m.py b/p/m.py\n--- a/p/m.py\n+++ b/p/m.py\n@@ -10,3 +10,4 @@ def f():\n     a\n-    b\n+    c\n+    d\n     e\n";
        let lines = changed_lines(diff);
        assert_eq!(
            lines["p/m.py"].iter().copied().collect::<Vec<_>>(),
            [11, 12]
        );
        let files = [
            ("p/__init__.py", ""),
            ("p/tests/__init__.py", ""),
            (
                "p/tests/test_m.py",
                "class T:\n    def test_a(self):\n        pass\n\ndef test_b():\n    pass\n",
            ),
        ];
        let sources: Vec<(String, String)> = files
            .iter()
            .map(|(a, b)| (a.to_string(), b.to_string()))
            .collect();
        let g = Graph::from_python_sources(Path::new("/nonexistent"), &sources);
        let tf: BTreeSet<String> = ["p/tests/test_m.py".to_string()].into();
        assert_eq!(
            test_concept(&g, "p/tests/test_m.py::T::test_a[x-1]", &tf).as_deref(),
            Some("p.tests.test_m.T.test_a")
        );
        assert_eq!(
            test_concept(&g, "test_a (tests.test_m.T)", &tf).as_deref(),
            Some("p.tests.test_m.T.test_a")
        );
        assert_eq!(
            test_concept(&g, "test_b", &tf).as_deref(),
            Some("p.tests.test_m.test_b")
        );
        assert_eq!(test_concept(&g, "Checks that a thing works.", &tf), None);
        assert!(["dev", "test"].contains(&split("django__django-11099")));
    }
}
