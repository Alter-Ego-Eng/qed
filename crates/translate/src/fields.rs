//! Fields reused for several meanings, split by the values they are given.

use super::*;

/// A number as the model writes it.
pub(super) fn number(v: i64) -> String {
    if v < 0 {
        format!("negative {}", v.unsigned_abs())
    } else {
        v.to_string()
    }
}

/// `A`, `A and B`, `A, B and C`.
pub(super) fn and_list(xs: &[String]) -> String {
    match xs {
        [] => String::new(),
        [x] => x.clone(),
        [init @ .., last] => format!("{} and {last}", init.join(", ")),
    }
}

/// What the C says of a field: its model type and initial value, and the
/// evidence for them.
pub(super) struct FieldFacts {
    pub(super) ty: String,
    pub(super) init_text: String,
    pub(super) range: Option<String>,
    /// The starting function does not set the field.
    pub(super) unset: bool,
}

/// A transition, before it is written: its event (index), source and target
/// states (model names), its conditions (any of these paths; each the
/// conditions met), and its assignments with the values before the event.
pub(super) struct Move {
    pub(super) event: usize,
    pub(super) source: String,
    pub(super) target: String,
    pub(super) guards: Vec<Vec<(Ex, bool, u32)>>,
    pub(super) effects: Vec<(String, Ex, u32)>,
}

/// One meaning of a field: a set of assignments that reach the same reads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Web {
    /// The states the field holds this meaning in: every assignment that
    /// reaches the state belongs to it.
    pub(super) held: Vec<String>,
    /// It contains the starting function's value.
    pub(super) initial: bool,
}

/// The meanings of each field, and for each transition, which meaning each
/// field's reads and assignments are of (indices into `webs[field]`).
pub(super) struct Split {
    pub(super) webs: Vec<Vec<Web>>,
    pub(super) read: Vec<Vec<usize>>,
    pub(super) write: Vec<Vec<usize>>,
}

/// The fields read by an expression.
pub(super) fn reads(e: &Ex, out: &mut BTreeSet<String>) {
    match e {
        Ex::Field(f) => {
            out.insert(f.clone());
        }
        Ex::Un(_, x) => reads(x, out),
        Ex::Bin(_, l, r) => {
            reads(l, out);
            reads(r, out);
        }
        _ => {}
    }
}

/// An expression with the field itself marked, so that `x + 1` reads alike
/// wherever it is written.
pub(super) fn own(e: &Ex, field: &str) -> Ex {
    match e {
        Ex::Field(f) if f == field => Ex::Name("@itself".into()),
        Ex::Un(o, x) => Ex::Un(*o, Box::new(own(x, field))),
        Ex::Bin(o, l, r) => Ex::Bin(o.clone(), Box::new(own(l, field)), Box::new(own(r, field))),
        _ => e.clone(),
    }
}

pub(super) fn root(parent: &mut [usize], mut x: usize) -> usize {
    while parent[x] != x {
        parent[x] = parent[parent[x]];
        x = parent[x];
    }
    x
}

/// Live-range splitting over the state machine (step 20c), as compilers
/// rename variables on the way to static single assignment. Each assignment
/// of a field (and the starting value) is a definition; definitions reach
/// states along transitions until the field is assigned again; the
/// definitions reaching a read are one meaning. Meanings never read join the
/// first one that is.
///
/// Ranges that never meet are not always two meanings: a counter reset in
/// two phases is one. Ranges are told apart by the evidence of the values
/// the C gives them: those whose assignments share a value (the field itself
/// read as such: `x - 1` alike everywhere) are one meaning; booleans, with
/// two values, are never split. Joining ranges is always
/// sound: where every assignment that reaches a state belongs to one
/// attribute, the attribute and the field hold the same value there.
pub(super) fn split_fields(
    fields: &[String],
    starts: &[Ex],
    states: &[String],
    initial: &str,
    moves: &[Move],
) -> Split {
    let nf = fields.len();
    let ns = states.len();
    let si = |s: &str| states.iter().position(|x| x == s).expect("a state");
    // Definitions: 0..nf are the starting values; then each assignment.
    let mut def_field: Vec<usize> = (0..nf).collect();
    let mut def_at: Vec<Vec<Option<usize>>> = vec![vec![None; nf]; moves.len()];
    for (k, m) in moves.iter().enumerate() {
        for (f, _, _) in &m.effects {
            let i = fields.iter().position(|x| x == f).expect("a field");
            def_at[k][i] = Some(def_field.len());
            def_field.push(i);
        }
    }
    // Reaching definitions at each state, to a fixed point.
    let mut reach: Vec<Vec<BTreeSet<usize>>> = vec![vec![BTreeSet::new(); nf]; ns];
    for (i, r) in reach[si(initial)].iter_mut().enumerate() {
        r.insert(i);
    }
    loop {
        let mut changed = false;
        for (k, m) in moves.iter().enumerate() {
            let (s, t) = (si(&m.source), si(&m.target));
            for i in 0..nf {
                let out: BTreeSet<usize> = match def_at[k][i] {
                    Some(d) => std::iter::once(d).collect(),
                    None => reach[s][i].clone(),
                };
                for d in out {
                    changed |= reach[t][i].insert(d);
                }
            }
        }
        if !changed {
            break;
        }
    }
    // The definitions reaching a read are one meaning.
    let nd = def_field.len();
    let mut parent: Vec<usize> = (0..nd).collect();
    let mut read_any = vec![false; nd];
    for m in moves {
        let mut rs = BTreeSet::new();
        for g in &m.guards {
            for (e, _, _) in g {
                reads(e, &mut rs);
            }
        }
        for (_, e, _) in &m.effects {
            reads(e, &mut rs);
        }
        let s = si(&m.source);
        for f in &rs {
            let Some(i) = fields.iter().position(|x| x == f) else {
                continue;
            };
            let ds: Vec<usize> = reach[s][i].iter().copied().collect();
            for d in &ds {
                read_any[*d] = true;
            }
            for w in ds.windows(2) {
                let (a, b) = (root(&mut parent, w[0]), root(&mut parent, w[1]));
                parent[b.max(a)] = a.min(b);
            }
        }
    }
    // Per field: its meanings, in order of their first definition; those
    // never read join the first that is (or the starting value's).
    let mut web_of = vec![0usize; nd];
    let mut webs: Vec<Vec<Web>> = Vec::new();
    for i in 0..nf {
        let defs: Vec<usize> = (0..nd).filter(|d| def_field[*d] == i).collect();
        let mut roots: Vec<usize> = Vec::new();
        for d in &defs {
            let r = root(&mut parent, *d);
            if !roots.contains(&r) {
                roots.push(r);
            }
        }
        let read_roots: Vec<usize> = roots
            .iter()
            .copied()
            .filter(|r| {
                defs.iter()
                    .any(|d| read_any[*d] && root(&mut parent.clone(), *d) == *r)
            })
            .collect();
        let main = read_roots.first().copied().unwrap_or(roots[0]);
        let mut kept: Vec<usize> = Vec::new();
        for d in &defs {
            let r = root(&mut parent, *d);
            let r = if read_roots.contains(&r) { r } else { main };
            let k = match kept.iter().position(|x| *x == r) {
                Some(k) => k,
                None => {
                    kept.push(r);
                    kept.len() - 1
                }
            };
            web_of[*d] = k;
        }
        // Ranges given a common value are one meaning (and booleans, whose
        // two values are no evidence of two meanings, are never split).
        let value = |d: usize| -> String {
            let e = if d < nf {
                starts[d].clone()
            } else {
                let (k, _) = def_at
                    .iter()
                    .enumerate()
                    .find(|(_, row)| row[i] == Some(d))
                    .expect("a definition");
                moves[k]
                    .effects
                    .iter()
                    .find(|(f, _, _)| *f == fields[i])
                    .expect("an assignment")
                    .1
                    .clone()
            };
            format!("{:?}", own(&e, &fields[i]))
        };
        let signatures: Vec<BTreeSet<String>> = (0..kept.len())
            .map(|k| {
                defs.iter()
                    .filter(|d| web_of[**d] == k)
                    .map(|d| value(*d))
                    .collect()
            })
            .collect();
        let boolean = matches!(starts[i], Ex::Bool(_));
        let mut group: Vec<usize> = (0..kept.len()).collect();
        for a in 0..kept.len() {
            for b in 0..a {
                if boolean || !signatures[a].is_disjoint(&signatures[b]) {
                    let (ra, rb) = (root(&mut group, a), root(&mut group, b));
                    group[ra.max(rb)] = ra.min(rb);
                }
            }
        }
        let same: Vec<usize> = (0..kept.len()).map(|k| root(&mut group, k)).collect();
        let mut renumber: Vec<usize> = Vec::new();
        for k in &same {
            if !renumber.contains(k) {
                renumber.push(*k);
            }
        }
        let kept: Vec<usize> = renumber.clone();
        for d in &defs {
            web_of[*d] = renumber
                .iter()
                .position(|x| *x == same[web_of[*d]])
                .expect("a group");
        }
        let mut ws = Vec::new();
        for k in 0..kept.len() {
            let held: Vec<String> = (0..ns)
                .filter(|s| {
                    !reach[*s][i].is_empty() && reach[*s][i].iter().all(|d| web_of[*d] == k)
                })
                .map(|s| states[s].clone())
                .collect();
            ws.push(Web {
                held,
                initial: web_of[i] == k,
            });
        }
        webs.push(ws);
    }
    let mut read = Vec::new();
    let mut write = Vec::new();
    for (k, m) in moves.iter().enumerate() {
        let s = si(&m.source);
        read.push(
            (0..nf)
                .map(|i| reach[s][i].iter().next().map_or(web_of[i], |d| web_of[*d]))
                .collect(),
        );
        write.push(
            (0..nf)
                .map(|i| def_at[k][i].map_or(0, |d| web_of[d]))
                .collect(),
        );
    }
    Split { webs, read, write }
}
