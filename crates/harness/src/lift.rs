//! `qed lift`: the structure level of an existing codebase (Python, Rust,
//! C), deterministically.

use qed_lift::{Graph, Kind};
use qed_model::ir::{CodeElement, CodeKind, Model};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

/// `qed lift DIR [--outline FILE | --impact FILE:LINE... [--depth N] | --rank TEXTFILE [--top N]]`
pub fn run(dir: &str, args: &[&str]) -> Result<()> {
    let g = Graph::lift(Path::new(dir))?;
    match args {
        [] => print!("{}", g.to_json()),
        ["--outline", file] => print!("{}", g.outline(file)),
        ["--tuml", out] => {
            let n = write_models(&g, Path::new(out))?;
            eprintln!("qed lift: {n} models written to {out}");
        }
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
            return Err("usage: qed lift DIR [--tuml OUTDIR | --outline FILE | --impact FILE:LINE... [--depth N] | --rank TEXTFILE [--top N]]".into());
        }
    }
    Ok(())
}

/// A model name for a module: its dotted path in UpperCamelCase
/// (`django.db.models.query`: `DjangoDbModelsQuery`).
fn model_name(module: &str) -> String {
    let mut s = String::new();
    for part in module.split(['.', '_', '-']) {
        let mut cs = part.chars().filter(char::is_ascii_alphanumeric);
        if let Some(c) = cs.next() {
            s.push(c.to_ascii_uppercase());
            s.extend(cs);
        }
    }
    if !s.starts_with(|c: char| c.is_ascii_uppercase()) {
        s.insert(0, 'M');
    }
    s
}

/// The first paragraph of a docstring, wrapped for a description.
fn describe(doc: &str) -> Option<String> {
    if doc.is_empty() {
        return None;
    }
    let mut lines = vec![String::new()];
    for w in doc.split_whitespace() {
        let last = lines.last_mut().unwrap();
        if !last.is_empty() && last.len() + 1 + w.len() > 76 {
            lines.push(w.to_string());
        } else {
            if !last.is_empty() {
                last.push(' ');
            }
            last.push_str(w);
        }
    }
    Some(lines.join("\n"))
}

/// One structure-level model per module of the codebase (test files left
/// out), written to `out/<path>.tuml`: the models it uses, the libraries it
/// uses, and its public top-level classes and functions as elements
/// defined in code. Returns the number of models.
fn write_models(g: &Graph, out: &Path) -> Result<usize> {
    // Model names, unique (a numeric suffix in the rare case of a clash).
    let mut names: BTreeMap<String, String> = BTreeMap::new();
    let mut taken: BTreeSet<String> = BTreeSet::new();
    for (file, module) in &g.modules {
        if Graph::is_test_file(file) {
            continue;
        }
        let base = model_name(module);
        let mut name = base.clone();
        let mut k = 2;
        while !taken.insert(name.clone()) {
            name = format!("{base}{k}");
            k += 1;
        }
        names.insert(module.clone(), name);
    }
    let module_of = |id: &str| -> Option<&String> {
        let c = g.concepts.get(id)?;
        g.modules.get(&c.file)
    };
    let mut n = 0;
    for (file, module) in &g.modules {
        let Some(name) = names.get(module) else {
            continue;
        };
        let mut uses = BTreeSet::new();
        let mut libraries = BTreeSet::new();
        let mut declared = Vec::new();
        for c in g.in_file(file) {
            for d in &c.depends {
                if let Some(top) = d.strip_prefix('<').and_then(|d| d.strip_suffix('>')) {
                    libraries.insert(model_name(top));
                } else if let Some(m) = module_of(d) {
                    if m != module {
                        if let Some(other) = names.get(m) {
                            uses.insert(other.clone());
                        }
                    }
                }
            }
            let top_level = c.parent.as_deref() == Some(module.as_str());
            let symbol = c.id.rsplit('.').next().unwrap_or("");
            if !top_level || !c.public {
                continue;
            }
            let kind = match c.kind {
                Kind::Class => CodeKind::Type,
                Kind::Function => CodeKind::Operation,
                _ => continue,
            };
            let id = match kind {
                CodeKind::Type => symbol.to_string(),
                CodeKind::Operation => match qed_model::tuml::code_words(symbol) {
                    Some(w) => qed_model::tuml::names::camel(&w),
                    None => symbol.to_string(),
                },
            };
            // An alias whose identifier another symbol already has
            // (`currentThread` beside `current_thread`) stays in the graph only.
            if declared
                .iter()
                .any(|d: &CodeElement| d.id == id && d.kind == kind)
            {
                continue;
            }
            declared.push(CodeElement {
                id: id.clone(),
                name: id,
                kind,
                code: symbol.to_string(),
                description: describe(&c.doc),
            });
        }
        let model = Model {
            ir_version: qed_model::IR_VERSION,
            name: name.clone(),
            version: 1,
            description: g.concepts.get(module).and_then(|m| describe(&m.doc)),
            enums: vec![],
            classes: vec![],
            associations: vec![],
            operations: vec![],
            uses: uses.into_iter().collect(),
            libraries: libraries
                .into_iter()
                .filter(|l| !names.values().any(|n| n == l))
                .collect(),
            declared,
        };
        let text = qed_model::tuml::print(&model).map_err(|e| format!("{file}: {e:?}"))?;
        // `x.py` gives `x.tuml`; `x.rs`, `x.c` and `x.h` keep their extension
        // in the name (`x.h.tuml`) so a header and its source stay apart.
        let stem = file.strip_suffix(".py").unwrap_or(file);
        let path = out.join(stem.to_string() + ".tuml");
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::write(&path, text)?;
        n += 1;
    }
    Ok(n)
}
