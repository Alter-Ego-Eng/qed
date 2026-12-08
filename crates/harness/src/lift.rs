//! `qed lift`: the structure level of an existing codebase, deterministically.

use qed_lift::Graph;
use std::collections::BTreeSet;
use std::path::Path;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

/// `qed lift DIR [--outline FILE | --impact FILE:LINE... [--depth N] | --rank TEXTFILE [--top N]]`
pub fn run(dir: &str, args: &[&str]) -> Result<()> {
    let g = Graph::lift_python(Path::new(dir))?;
    match args {
        [] => print!("{}", g.to_json()),
        ["--outline", file] => print!("{}", g.outline(file)),
        ["--rank", text, rest @ ..] => {
            let top = match rest {
                [] => 10,
                ["--top", n] => n.parse()?,
                _ => return Err("usage: qed lift DIR --rank TEXTFILE [--top N]".into()),
            };
            let text = std::fs::read_to_string(text)?;
            for (file, score) in g.rank_files(&text).into_iter().take(top) {
                println!("{score:8.3}  {file}");
            }
        }
        ["--impact", rest @ ..] => {
            let mut depth = None;
            let mut changed = BTreeSet::new();
            let mut it = rest.iter();
            while let Some(a) = it.next() {
                if *a == "--depth" {
                    depth = Some(it.next().ok_or("--depth needs a value")?.parse()?);
                    continue;
                }
                let (file, line) = a
                    .rsplit_once(':')
                    .ok_or_else(|| format!("expected FILE:LINE, found {a:?}"))?;
                let c = g
                    .at(file, line.parse()?)
                    .ok_or_else(|| format!("no concept at {a}"))?;
                changed.insert(c.id.clone());
            }
            let all = g.impact(&changed, depth);
            for id in &changed {
                println!("changed  {id}");
            }
            for id in all.iter().filter(|id| !changed.contains(*id)) {
                let what = if g.is_test(id) { "test" } else { "impact" };
                println!("{what:<7}  {id}");
            }
        }
        _ => {
            return Err("usage: qed lift DIR [--outline FILE | --impact FILE:LINE... [--depth N] | --rank TEXTFILE [--top N]]".into());
        }
    }
    Ok(())
}
