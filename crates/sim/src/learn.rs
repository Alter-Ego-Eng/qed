//! Active automata learning of an implementation, with the model as its
//! mapper and as its equivalence oracle (roadmap step 18d).
//!
//! The implementation is a black box that answers words: from `init`, a
//! sequence of inputs, each an event with arguments; it answers each step
//! with what it observes: the outcome and the state the object is then in,
//! not the values of its attributes. Inputs come from the model, as a mapper
//! would give them: each event with the ends of its parameters' ranges and
//! the values around each number a condition compares that parameter with.
//!
//! L* (Angluin 1987) learns a Mealy machine from these answers, with the
//! counterexample analysis of Rivest and Schapire (1993): one suffix per
//! counterexample, so the rows of the access sequences stay distinct and
//! the table needs no consistency check. Queries are batched, one run of the
//! program per batch, and answered from a prefix tree when they were asked
//! before.
//!
//! Equivalence is checked against the model itself: a breadth-first search
//! over the hypothesis and the model's objects together finds the shortest
//! word they answer differently. The implementation then answers that word:
//! if it agrees with the model, the hypothesis was wrong and learning goes
//! on; otherwise the implementation does not conform, and the word says
//! where. When the hypothesis equals the model, the queries of the final
//! table are a complete test suite (the W-method, Chow 1978, with the table's
//! suffixes as the characterising set): an implementation with at most as
//! many states as the hypothesis (plus `extra`, which adds that many inputs
//! in the middle of each test) that answers them all as the model does is
//! equivalent to it on every word of the alphabet. That is the verdict, at
//! its real strength.

use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::process::Command;

use qed_cartridge_api::bounded::{self, Kind};
use qed_model::ir::{BinaryOp, Expr, UnaryOp};

use crate::process::{RUN_LIMIT, run_within};
use crate::{Object, Sim, Step, combinations};

/// What a program answers to words: each step's line.
pub trait Teacher {
    /// The lines the program prints for each word, `init` excluded.
    fn answer(&mut self, words: &[Vec<Step>]) -> Result<Vec<Vec<String>>, String>;
}

/// A program that reads tests on its standard input, as conformance
/// drivers do: `init`, then one line per event.
pub struct Program<'a> {
    pub command: Box<dyn Fn() -> Command + 'a>,
    pub names: Vec<String>,
    /// Runs of the program so far.
    pub runs: usize,
}

/// The most steps of one run, so that its output stays within the bounds
/// a run may print.
const STEPS_PER_RUN: usize = 100_000;

impl Teacher for Program<'_> {
    fn answer(&mut self, words: &[Vec<Step>]) -> Result<Vec<Vec<String>>, String> {
        let mut out = Vec::with_capacity(words.len());
        let mut start = 0;
        while start < words.len() {
            let mut end = start;
            let mut steps = 0;
            while end < words.len() && (end == start || steps + words[end].len() < STEPS_PER_RUN) {
                steps += words[end].len() + 1;
                end += 1;
            }
            let mut input = String::new();
            for w in &words[start..end] {
                input.push_str("init\n");
                for s in w {
                    input.push_str(&crate::line(&self.names, s));
                }
            }
            self.runs += 1;
            let run = run_within((self.command)(), Some(input), RUN_LIMIT, "the program")?;
            let text = String::from_utf8_lossy(&run.stdout);
            let mut lines = text.lines();
            for w in &words[start..end] {
                if lines.next().is_none() {
                    return Err("the program stopped before answering every word".into());
                }
                let mut got = Vec::with_capacity(w.len());
                for _ in w {
                    got.push(
                        lines
                            .next()
                            .ok_or("the program stopped before answering every word")?
                            .to_string(),
                    );
                }
                out.push(got);
            }
            start = end;
        }
        Ok(out)
    }
}

/// What learning found.
pub struct Learned {
    /// The inputs, as `event(arguments)`.
    pub inputs: Vec<String>,
    /// Each learned state's label: the model's state its access sequence
    /// reaches in the implementation, numbered within it.
    pub states: Vec<String>,
    /// `(from, input, output, to)`.
    pub transitions: Vec<(usize, usize, String, usize)>,
    /// Words the implementation answered, and their steps.
    pub queries: usize,
    pub steps: usize,
    pub verdict: Verdict,
}

pub enum Verdict {
    /// The learned machine is the model's: the final table, as a test suite,
    /// is complete for implementations with at most this many states.
    Equivalent { complete_up_to: usize },
    /// The implementation answers this word differently from the model.
    Differs {
        events: Vec<String>,
        model: String,
        code: String,
    },
    /// Learning stopped before the machines were compared in full.
    Unknown(String),
}

/// Limits of learning.
#[derive(Debug, Clone, Copy)]
pub struct LearnLimits {
    /// States of the hypothesis.
    pub states: usize,
    /// Objects of the model the comparison explores.
    pub pairs: usize,
    /// Inputs inserted in the middle of each test of the final suite.
    pub extra: usize,
}

impl Default for LearnLimits {
    fn default() -> Self {
        LearnLimits {
            states: 5000,
            pairs: 1_000_000,
            extra: 0,
        }
    }
}

/// The numbers a condition of the event compares its parameter `p` with.
fn thresholds(e: &Expr, p: &str, out: &mut Vec<i64>) {
    let lit = |x: &Expr| match x {
        Expr::IntLit { value } => Some(*value),
        Expr::Unary {
            op: UnaryOp::Neg,
            operand,
        } => match &**operand {
            Expr::IntLit { value } => Some(-value),
            _ => None,
        },
        _ => None,
    };
    let is_p = |x: &Expr| matches!(x, Expr::ParamRef { name } if name == p);
    match e {
        Expr::Binary { op, lhs, rhs } => {
            if matches!(
                op,
                BinaryOp::Eq
                    | BinaryOp::Ne
                    | BinaryOp::Lt
                    | BinaryOp::Le
                    | BinaryOp::Gt
                    | BinaryOp::Ge
            ) {
                if let (true, Some(c)) = (is_p(lhs), lit(rhs)) {
                    out.push(c);
                }
                if let (Some(c), true) = (lit(lhs), is_p(rhs)) {
                    out.push(c);
                }
            }
            thresholds(lhs, p, out);
            thresholds(rhs, p, out);
        }
        Expr::Unary { operand, .. } => thresholds(operand, p, out),
        _ => {}
    }
}

/// The inputs: each event with, for each parameter, the ends of its range
/// and the values around each number its conditions compare it with
/// (every literal of an enumeration, both truth values).
pub fn alphabet(sim: &Sim<'_>, cap: usize) -> Result<Vec<Step>, String> {
    if !sim.externals().is_empty() {
        return Err("a class that calls operations of the integrator: not learned yet".into());
    }
    let mut out = Vec::new();
    for (i, e) in sim.class().events.iter().enumerate() {
        let mut params = Vec::new();
        for (p, k) in e.params.iter().zip(&e.kinds) {
            let values = match k {
                Kind::IntKind { .. } => {
                    let r = bounded::range(k).ok_or("an integer parameter without a range")?;
                    let mut cs = Vec::new();
                    for t in &e.transitions {
                        if let Some(g) = &t.guard {
                            thresholds(g, &p.name, &mut cs);
                        }
                    }
                    let mut v: Vec<i64> = cs
                        .into_iter()
                        .flat_map(|c| [c - 1, c, c + 1])
                        .chain([r.min, r.max])
                        .filter(|x| r.min <= *x && *x <= r.max)
                        .collect();
                    v.sort_unstable();
                    v.dedup();
                    v
                }
                Kind::BoolKind => vec![0, 1],
                Kind::EnumKind { .. } => sim.candidates(k),
            };
            params.push(values);
        }
        for args in combinations(&params, cap) {
            out.push(Step {
                event: i,
                args,
                results: Vec::new(),
            });
        }
    }
    Ok(out)
}

/// What a line says for learning: its first two words, the outcome and
/// the state.
fn observed(line: &str) -> String {
    line.split(' ').take(2).collect::<Vec<_>>().join(" ")
}

/// Answers as numbers, each distinct answer once.
#[derive(Default)]
struct Answers {
    index: HashMap<String, u32>,
    text: Vec<String>,
}

impl Answers {
    fn id(&mut self, a: String) -> u32 {
        if let Some(i) = self.index.get(&a) {
            return *i;
        }
        let i = self.text.len() as u32;
        self.index.insert(a.clone(), i);
        self.text.push(a);
        i
    }
}

/// Answers already known, as a prefix tree of inputs.
struct Cache {
    /// Each node's children by input, and the answer of the step into it.
    next: Vec<HashMap<usize, usize>>,
    out: Vec<u32>,
}

impl Cache {
    fn new() -> Self {
        Cache {
            next: vec![HashMap::new()],
            out: vec![0],
        }
    }
    fn get(&self, w: &[usize]) -> Option<Vec<u32>> {
        let mut n = 0;
        let mut v = Vec::with_capacity(w.len());
        for a in w {
            n = *self.next[n].get(a)?;
            v.push(self.out[n]);
        }
        Some(v)
    }
    fn known(&self, w: &[usize]) -> bool {
        let mut n = 0;
        for a in w {
            match self.next[n].get(a) {
                Some(m) => n = *m,
                None => return false,
            }
        }
        true
    }
    fn put(&mut self, w: &[usize], outs: &[u32]) {
        let mut n = 0;
        for (a, o) in w.iter().zip(outs) {
            n = match self.next[n].get(a) {
                Some(m) => *m,
                None => {
                    self.next.push(HashMap::new());
                    self.out.push(*o);
                    let m = self.out.len() - 1;
                    self.next[n].insert(*a, m);
                    m
                }
            };
        }
    }
}

/// The model's objects reachable with the inputs, as tables: the object
/// each input leads to, and what it answers.
struct ModelGraph {
    next: Vec<Vec<u32>>,
    out: Vec<Vec<u32>>,
}

impl ModelGraph {
    /// `None` when there are more objects than `limit`.
    fn explore(
        sim: &Sim<'_>,
        inputs: &[Step],
        coarse: &dyn Fn(&str) -> String,
        answers: &mut Answers,
        limit: usize,
    ) -> Option<ModelGraph> {
        let (_, start) = sim.init();
        let mut index: HashMap<Object, u32> = HashMap::from([(start.clone(), 0)]);
        let mut objects = vec![start];
        let mut g = ModelGraph {
            next: Vec::new(),
            out: Vec::new(),
        };
        let mut k = 0;
        while k < objects.len() {
            let obj = objects[k].clone();
            let mut next = Vec::with_capacity(inputs.len());
            let mut out = Vec::with_capacity(inputs.len());
            for step in inputs {
                let (o, after, _) = sim.fire(&obj, step);
                out.push(answers.id(observed(&coarse(&sim.show(o, &after)))));
                let n = match index.get(&after) {
                    Some(n) => *n,
                    None => {
                        if objects.len() >= limit {
                            return None;
                        }
                        let n = objects.len() as u32;
                        index.insert(after.clone(), n);
                        objects.push(after);
                        n
                    }
                };
                next.push(n);
            }
            g.next.push(next);
            g.out.push(out);
            k += 1;
        }
        Some(g)
    }

    fn answers(&self, w: &[usize]) -> Vec<u32> {
        let mut m = 0;
        w.iter()
            .map(|a| {
                let o = self.out[m][*a];
                m = self.next[m][*a] as usize;
                o
            })
            .collect()
    }
}

struct Learner<'a, 't> {
    inputs: &'a [Step],
    teacher: &'t mut dyn Teacher,
    cache: Cache,
    answers: Answers,
    queries: usize,
    steps: usize,
}

impl Learner<'_, '_> {
    /// The answers to words, asking the program only what is not known,
    /// and no word that is the prefix of another asked with it.
    fn ask(&mut self, words: &[Vec<usize>]) -> Result<Vec<Vec<u32>>, String> {
        let mut todo: Vec<&Vec<usize>> = words.iter().filter(|w| !self.cache.known(w)).collect();
        todo.sort_by_key(|w| std::cmp::Reverse(w.len()));
        let mut pending = Cache::new();
        let mut asked: Vec<Vec<usize>> = Vec::new();
        for w in todo {
            if !pending.known(w) {
                pending.put(w, &vec![0; w.len()]);
                asked.push(w.clone());
            }
        }
        if !asked.is_empty() {
            let steps: Vec<Vec<Step>> = asked
                .iter()
                .map(|w| w.iter().map(|a| self.inputs[*a].clone()).collect())
                .collect();
            let got = self.teacher.answer(&steps)?;
            for (w, a) in asked.iter().zip(got) {
                let a: Vec<u32> = a.iter().map(|l| self.answers.id(observed(l))).collect();
                self.queries += 1;
                self.steps += w.len();
                self.cache.put(w, &a);
            }
        }
        words
            .iter()
            .map(|w| {
                self.cache
                    .get(w)
                    .ok_or_else(|| "an answer is missing".to_string())
            })
            .collect()
    }
}

/// A hypothesis: transitions and outputs of each state.
struct Hypothesis {
    next: Vec<Vec<usize>>,
    out: Vec<Vec<u32>>,
}

/// The shortest word on which the hypothesis and the model answer
/// differently.
fn compare(g: &ModelGraph, h: &Hypothesis, n_in: usize) -> Option<Vec<usize>> {
    let mut seen: HashSet<(usize, u32)> = HashSet::from([(0, 0)]);
    let mut parent: Vec<(usize, usize)> = vec![(usize::MAX, usize::MAX)];
    let mut queue: VecDeque<(usize, u32, usize)> = VecDeque::from([(0, 0, 0)]);
    while let Some((q, m, node)) = queue.pop_front() {
        for a in 0..n_in {
            parent.push((node, a));
            let here = parent.len() - 1;
            if g.out[m as usize][a] != h.out[q][a] {
                let mut w = Vec::new();
                let mut at = here;
                while at != 0 {
                    let (p, a) = parent[at];
                    w.push(a);
                    at = p;
                }
                w.reverse();
                return Some(w);
            }
            let key = (h.next[q][a], g.next[m as usize][a]);
            if seen.insert(key) {
                queue.push_back((key.0, key.1, here));
            }
        }
    }
    None
}

/// Learn the implementation behind `teacher`, comparing it with the model.
pub fn learn(
    sim: &Sim<'_>,
    teacher: &mut dyn Teacher,
    coarse: &dyn Fn(&str) -> String,
    limits: LearnLimits,
) -> Result<Learned, String> {
    let inputs = alphabet(sim, 64)?;
    if inputs.is_empty() {
        return Err("the class has no events".into());
    }
    let names: Vec<String> = sim.events().into_iter().map(|(n, _)| n).collect();
    let label = |a: usize| {
        let s = &inputs[a];
        format!(
            "{}({})",
            names[s.event],
            s.args
                .iter()
                .map(i64::to_string)
                .collect::<Vec<_>>()
                .join(", ")
        )
    };
    let n_in = inputs.len();
    let mut l = Learner {
        inputs: &inputs,
        teacher,
        cache: Cache::new(),
        answers: Answers::default(),
        queries: 0,
        steps: 0,
    };
    let Some(graph) = ModelGraph::explore(sim, &inputs, coarse, &mut l.answers, limits.pairs)
    else {
        return Ok(finish(
            sim,
            &label,
            n_in,
            &[Vec::new()],
            None,
            &l,
            Verdict::Unknown(format!(
                "the model has more than {} objects reachable with these inputs, the limit",
                limits.pairs
            )),
        ));
    };
    let differs = |w: &[usize], code: &[u32], l: &Learner<'_, '_>| {
        let model = graph.answers(w);
        (0..w.len())
            .find(|k| code[*k] != model[*k])
            .map(|k| Verdict::Differs {
                events: w[..=k].iter().map(|a| label(*a)).collect(),
                model: l.answers.text[model[k] as usize].clone(),
                code: l.answers.text[code[k] as usize].clone(),
            })
    };
    let mut access: Vec<Vec<usize>> = vec![Vec::new()];
    let mut suffixes: Vec<Vec<usize>> = (0..n_in).map(|a| vec![a]).collect();
    // Each prefix's row: the answers to the suffixes it has been asked so
    // far, in order; extended when suffixes are added.
    let mut rows: HashMap<Vec<usize>, Vec<u32>> = HashMap::new();
    let mut columns: HashMap<Vec<usize>, usize> = HashMap::new();
    let (h, verdict) = loop {
        // Close the table: every successor's row is a state's row.
        let h = loop {
            let mut prefixes = access.clone();
            for u in &access {
                for a in 0..n_in {
                    prefixes.push([u.as_slice(), &[a]].concat());
                }
            }
            // An access sequence is often also a successor: once each.
            let mut stale: Vec<&Vec<usize>> = Vec::new();
            let mut once = HashSet::new();
            for u in &prefixes {
                if columns.get(u).copied().unwrap_or(0) < suffixes.len() && once.insert(u) {
                    stale.push(u);
                }
            }
            let mut words = Vec::new();
            for u in &stale {
                let done = columns.get(*u).copied().unwrap_or(0);
                for e in &suffixes[done..] {
                    words.push([u.as_slice(), e].concat());
                }
            }
            let got = l.ask(&words)?;
            let mut k = 0;
            for u in stale {
                let done = columns.get(u).copied().unwrap_or(0);
                let r = rows.entry(u.clone()).or_default();
                for _ in done..suffixes.len() {
                    r.extend_from_slice(&got[k][u.len()..]);
                    k += 1;
                }
                columns.insert(u.clone(), suffixes.len());
            }
            let mut index: HashMap<&Vec<u32>, usize> = HashMap::new();
            for (q, u) in access.iter().enumerate() {
                index.entry(&rows[u]).or_insert(q);
            }
            let mut added: Vec<Vec<usize>> = Vec::new();
            for u in &prefixes[access.len()..] {
                if !index.contains_key(&rows[u]) {
                    index.insert(&rows[u], access.len() + added.len());
                    added.push(u.clone());
                }
            }
            if added.is_empty() {
                let n = access.len();
                let mut next = vec![vec![0; n_in]; n];
                let mut out = vec![vec![0; n_in]; n];
                for (q, u) in access.iter().enumerate() {
                    for a in 0..n_in {
                        let ua = [u.as_slice(), &[a]].concat();
                        next[q][a] = index[&rows[&ua]];
                        // The suffix `a` comes first in every row.
                        out[q][a] = rows[u][a];
                    }
                }
                break Hypothesis { next, out };
            }
            access.extend(added);
            if access.len() > limits.states {
                return Ok(finish(
                    sim,
                    &label,
                    n_in,
                    &access,
                    None,
                    &l,
                    Verdict::Unknown(format!(
                        "learning stopped at {} states, the limit",
                        limits.states
                    )),
                ));
            }
        };
        let Some(w) = compare(&graph, &h, n_in) else {
            break (
                h,
                Verdict::Equivalent {
                    complete_up_to: access.len() + limits.extra,
                },
            );
        };
        let code = l.ask(std::slice::from_ref(&w))?.remove(0);
        if let Some(v) = differs(&w, &code, &l) {
            break (h, v);
        }
        // The hypothesis was wrong: Rivest and Schapire's suffix.
        let state_after = |u: &[usize]| u.iter().fold(0, |q, a| h.next[q][*a]);
        let agrees = |l: &mut Learner<'_, '_>, i: usize| -> Result<bool, String> {
            let q = state_after(&w[..i]);
            let word = [access[q].as_slice(), &w[i..]].concat();
            let got = l.ask(&[word])?.remove(0);
            let mut p = q;
            for (j, a) in w[i..].iter().enumerate() {
                if got[access[q].len() + j] != h.out[p][*a] {
                    return Ok(false);
                }
                p = h.next[p][*a];
            }
            Ok(true)
        };
        let (mut lo, mut hi) = (0, w.len());
        while hi - lo > 1 {
            let mid = (lo + hi) / 2;
            if agrees(&mut l, mid)? {
                hi = mid;
            } else {
                lo = mid;
            }
        }
        let v = w[hi..].to_vec();
        if v.is_empty() || suffixes.contains(&v) {
            return Err("learning found no new suffix in a counterexample".into());
        }
        suffixes.push(v);
    };
    // The final suite with `extra` inputs in the middle of each test.
    let verdict = match verdict {
        Verdict::Equivalent { .. } if limits.extra > 0 => {
            let mut middles: Vec<Vec<usize>> = vec![Vec::new()];
            let mut all = Vec::new();
            for _ in 0..limits.extra {
                middles = middles
                    .iter()
                    .flat_map(|m| (0..n_in).map(move |a| [m.as_slice(), &[a]].concat()))
                    .collect();
                all.extend(middles.iter().cloned());
            }
            let mut words = Vec::new();
            for u in &access {
                for a in 0..n_in {
                    for m in &all {
                        for e in &suffixes {
                            words.push([u.as_slice(), &[a], m, e].concat());
                        }
                    }
                }
            }
            let got = l.ask(&words)?;
            words
                .iter()
                .zip(&got)
                .find_map(|(w, code)| differs(w, code, &l))
                .unwrap_or(verdict)
        }
        v => v,
    };
    Ok(finish(sim, &label, n_in, &access, Some(&h), &l, verdict))
}

fn finish(
    sim: &Sim<'_>,
    label: &dyn Fn(usize) -> String,
    n_in: usize,
    access: &[Vec<usize>],
    h: Option<&Hypothesis>,
    l: &Learner<'_, '_>,
    verdict: Verdict,
) -> Learned {
    // Each state named by the model's state the implementation is in after
    // its access sequence, numbered within it.
    let mut count: BTreeMap<String, usize> = BTreeMap::new();
    let state_names: Vec<String> = sim
        .machine()
        .states
        .iter()
        .map(|s| s.name.clone())
        .collect();
    let states = access
        .iter()
        .map(|u| {
            let name = match l.cache.get(u).and_then(|a| a.last().copied()) {
                Some(o) => l.answers.text[o as usize]
                    .split(' ')
                    .nth(1)
                    .and_then(|s| s.parse::<usize>().ok())
                    .and_then(|i| state_names.get(i).cloned())
                    .unwrap_or_else(|| "?".into()),
                None => state_names.first().cloned().unwrap_or_default(),
            };
            let k = count.entry(name.clone()).or_insert(0);
            *k += 1;
            format!("{name} {k}")
        })
        .collect();
    let mut transitions = Vec::new();
    if let Some(h) = h {
        for (q, next) in h.next.iter().enumerate() {
            for (a, to) in next.iter().enumerate() {
                transitions.push((q, a, l.answers.text[h.out[q][a] as usize].clone(), *to));
            }
        }
    }
    Learned {
        inputs: (0..n_in).map(label).collect(),
        states,
        transitions,
        queries: l.queries,
        steps: l.steps,
        verdict,
    }
}

impl Learned {
    /// The learned machine as a Mermaid state diagram: each state with the
    /// inputs it takes (outcome `ok`), grouped by target.
    pub fn mermaid(&self) -> String {
        let mut s = String::from("stateDiagram-v2\n");
        let id = |q: usize| format!("s{q}");
        for (q, name) in self.states.iter().enumerate() {
            s.push_str(&format!("    {}: {name}\n", id(q)));
        }
        s.push_str("    [*] --> s0\n");
        let mut edges: BTreeMap<(usize, usize), Vec<String>> = BTreeMap::new();
        for (q, a, out, to) in &self.transitions {
            if q != to || out.starts_with("ok") {
                edges.entry((*q, *to)).or_default().push(format!(
                    "{} / {}",
                    self.inputs[*a],
                    out.split(' ').next().unwrap_or("")
                ));
            }
        }
        for ((q, to), labels) in edges {
            s.push_str(&format!(
                "    {} --> {}: {}\n",
                id(q),
                id(to),
                labels.join(", ")
            ));
        }
        s
    }
}
