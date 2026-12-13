//! `Move State, Transition and StateMachine to Machines.` (step 32b): moves
//! classes, enumerations and associations from a model to another model of
//! the same directory, created when it does not exist. The model then uses
//! the other one; the moved declarations name the classes that stay by
//! forward declaration (`A Class is defined in Qed.`), never by value, so no
//! cycle appears. The move changes no element: the model composed with the
//! models it uses declares the same enumerations, classes and associations
//! before and after, which [`apply`] checks.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use super::syntax::Op;
use super::{Error, lexer, syntax, workspace};
use crate::ir::{AttrKind, CodeElement, CodeKind, Model, TypeRef};

/// A `Move` operation, read from a patch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Move {
    /// The model the patch is for, and its version.
    pub model: String,
    pub version: i64,
    /// The classes, enumerations and associations to move.
    pub names: Vec<String>,
    /// The model they go to.
    pub to: String,
    /// The description of the model they go to, when it is new.
    pub description: Option<String>,
}

/// The `Move` of a patch, if it has one. A patch with a `Move` has nothing
/// else: the move changes two models.
pub fn of_patch(patch_text: &str) -> Result<Option<Move>, Error> {
    let patch = syntax::parse_patch(&lexer::tokenize_in(patch_text, true)?)?;
    let moves: Vec<&Op> = patch
        .ops
        .iter()
        .filter(|o| matches!(o, Op::Move { .. }))
        .collect();
    let Some(Op::Move {
        names,
        to,
        description,
    }) = moves.first()
    else {
        return Ok(None);
    };
    if patch.ops.len() > 1 {
        return Err(Error::at(
            names[0].pos,
            "a Move changes two models: give it in a patch of its own",
        ));
    }
    Ok(Some(Move {
        model: patch.model.text,
        version: patch.version,
        names: names.iter().map(|n| n.text.clone()).collect(),
        to: to.text.clone(),
        description: description.clone(),
    }))
}

/// The two models after a move, as text, and where the second one goes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Moved {
    /// The model the declarations left, and the models it uses after.
    pub source: Model,
    pub source_text: String,
    pub source_used: Vec<Model>,
    /// The model they went to, and the models it uses.
    pub target: Model,
    pub target_text: String,
    pub target_used: Vec<Model>,
    pub target_file: PathBuf,
    /// Whether the move created the target model.
    pub created: bool,
}

/// The file of a new model: its name in lower case, words joined by `-`
/// (`StateMachines` gives `state-machines.tuml`).
pub fn file_name(model: &str) -> String {
    let mut out = String::new();
    for (i, c) in model.chars().enumerate() {
        if c.is_ascii_uppercase() && i > 0 {
            out.push('-');
        }
        out.push(c.to_ascii_lowercase());
    }
    format!("{out}.tuml")
}

/// Apply a move to the model in `file` (whose text is `text`).
pub fn apply(file: &Path, text: &str, mv: &Move) -> Result<Moved, String> {
    let used = workspace::used_models(file)?;
    let source = super::parse_with(text, &used).map_err(|e| format!("{}: {e}", file.display()))?;
    if mv.model != source.name {
        return Err(format!(
            "this patch is for {}, but {} declares the model {}",
            mv.model,
            file.display(),
            source.name
        ));
    }
    if mv.version != source.version {
        return Err(format!(
            "this patch is for version {} of {}, but the model is at version {}",
            mv.version, source.name, source.version
        ));
    }
    if mv.to == source.name {
        return Err(format!(
            "{} cannot move declarations to itself",
            source.name
        ));
    }
    let dir = file.parent().unwrap_or(Path::new("."));
    let directory = workspace::models_in(dir);
    if let Some(e) = directory.ambiguous.get(&mv.to) {
        return Err(e.clone());
    }
    let (mut target, target_file, created) = match directory.models.get(&mv.to) {
        Some(p) => {
            if mv.description.is_some() {
                return Err(format!(
                    "{} exists: a description after a Move is for a new model",
                    mv.to
                ));
            }
            let t = workspace::parse_file(p)?;
            (t, p.clone(), false)
        }
        None => (
            Model {
                ir_version: source.ir_version,
                name: mv.to.clone(),
                version: 1,
                description: mv.description.clone(),
                enums: Vec::new(),
                classes: Vec::new(),
                associations: Vec::new(),
                operations: Vec::new(),
                uses: Vec::new(),
                libraries: Vec::new(),
                declared: Vec::new(),
                queries: Vec::new(),
                requirements: Vec::new(),
            },
            dir.join(file_name(&mv.to)),
            true,
        ),
    };
    if !created && target_file.exists() && target.uses.contains(&source.name) {
        return Err(format!(
            "{} uses {}: moving declarations to it would make a cycle",
            target.name, source.name
        ));
    }
    let moved = chosen(&source, &mv.names)?;
    let mut after = source.clone();
    after.enums.retain(|e| !moved.contains(&e.id));
    after.classes.retain(|c| !moved.contains(&c.id));
    after.associations.retain(|a| !moved.contains(&a.id));
    if !after.uses.contains(&target.name) {
        after.uses.push(target.name.clone());
    }
    // What stays and is named by what moves: by reference only.
    for c in source.classes.iter().filter(|c| moved.contains(&c.id)) {
        if let Some(s) = &c.superclass
            && !moved.contains(s)
            && source.classes.iter().any(|o| o.id == *s)
        {
            return Err(format!("{} is a kind of {s}: move {s} too", c.name));
        }
        for a in &c.attrs {
            if let TypeRef::ClassTypeRef { target: t } = &a.r#type
                && a.kind == AttrKind::Value
                && !moved.contains(t)
                && source.classes.iter().any(|o| o.id == *t)
            {
                return Err(format!(
                    "{} holds a {t} by value, and {t} stays in {}: move {t} too, or make it a reference",
                    a.id, source.name
                ));
            }
        }
    }
    let leaves = strings(&source, &moved);
    let stays: BTreeSet<&str> = source
        .classes
        .iter()
        .filter(|c| !moved.contains(&c.id))
        .map(|c| c.id.as_str())
        .collect();
    let mut forward: Vec<CodeElement> = Vec::new();
    for t in &leaves.class_refs {
        if stays.contains(t.as_str()) && !target.declared.iter().any(|d| d.code == *t) {
            forward.push(CodeElement {
                id: super::resolve::code_id(syntax::CodeDeclKind::Type, t),
                name: super::resolve::code_id(syntax::CodeDeclKind::Type, t),
                kind: CodeKind::Type,
                code: t.clone(),
                description: None,
                model: Some(source.name.clone()),
            });
        }
    }
    // Forward declarations the moved classes now satisfy.
    target
        .declared
        .retain(|d| d.model.is_none() || !moved.contains(&d.code));
    target.declared.extend(forward);
    // The models the moved declarations name, which the target uses.
    for u in &used {
        let ids: Vec<&str> = u
            .enums
            .iter()
            .map(|e| e.id.as_str())
            .chain(u.classes.iter().map(|c| c.id.as_str()))
            .collect();
        let named = leaves.all.iter().any(|s| {
            ids.iter()
                .any(|id| s == id || s.strip_prefix(id).is_some_and(|r| r.starts_with('.')))
        });
        if named && u.name != target.name && !target.uses.contains(&u.name) {
            target.uses.push(u.name.clone());
        }
    }
    target.enums.extend(
        source
            .enums
            .iter()
            .filter(|e| moved.contains(&e.id))
            .cloned(),
    );
    target.classes.extend(
        source
            .classes
            .iter()
            .filter(|c| moved.contains(&c.id))
            .cloned(),
    );
    target.associations.extend(
        source
            .associations
            .iter()
            .filter(|a| moved.contains(&a.id))
            .cloned(),
    );
    // Other models that say a moved class is defined in the source.
    for (name, p) in &directory.models {
        if *name == source.name || *name == target.name {
            continue;
        }
        if let Ok(m) = workspace::parse_file(p)
            && let Some(d) = m
                .declared
                .iter()
                .find(|d| d.model.as_deref() == Some(&source.name) && moved.contains(&d.code))
        {
            return Err(format!(
                "{name} says {} is defined in {}: move it in {name} first",
                d.code, source.name
            ));
        }
    }
    // The texts: the blocks as written where they are unchanged.
    let written = Written::of(text, &source);
    let target_used: Vec<Model> = used
        .iter()
        .filter(|u| u.name != target.name)
        .cloned()
        .collect();
    let target_written = if created {
        Written::default()
    } else {
        let t = std::fs::read_to_string(&target_file).map_err(|e| e.to_string())?;
        Written::of(&t, &target)
    };
    let target_text = kept(
        &written.keep(&target_written.keep(&print(&target)?)),
        &print(&target)?,
        &target_used,
    );
    let target_back = super::parse_with(&target_text, &target_used).map_err(|e| {
        format!(
            "{} after the move: {e} (move what it names too)",
            target_file.display()
        )
    })?;
    let mut source_used: Vec<Model> = used
        .iter()
        .filter(|u| u.name != target.name)
        .cloned()
        .collect();
    source_used.push(target_back.clone());
    let source_text = kept(
        &written.keep(&print(&after)?),
        &print(&after)?,
        &source_used,
    );
    let source_back = super::parse_with(&source_text, &source_used)
        .map_err(|e| format!("{} after the move: {e}", file.display()))?;
    workspace::forward_declarations_hold(&target_back, &target_used)?;
    // The same elements before and after.
    let before = workspace::compose(&source, &used);
    let now = workspace::compose(&source_back, &source_used);
    if elements(&before) != elements(&now) {
        return Err(format!(
            "the move would change the elements of {} (a qed bug: please report it)",
            source.name
        ));
    }
    Ok(Moved {
        source: source_back,
        source_text,
        source_used,
        target: target_back,
        target_text,
        target_used,
        target_file,
        created,
    })
}

/// The ids of what moves: the names given, and the associations whose ends
/// all move.
fn chosen(source: &Model, names: &[String]) -> Result<BTreeSet<String>, String> {
    let mut moved = BTreeSet::new();
    for n in names {
        let known = source.enums.iter().any(|e| e.id == *n)
            || source.classes.iter().any(|c| c.id == *n)
            || source.associations.iter().any(|a| a.id == *n);
        if !known {
            return Err(format!(
                "{} declares no class, enumeration or association {n}",
                source.name
            ));
        }
        if !moved.insert(n.clone()) {
            return Err(format!("{n} is named twice"));
        }
    }
    for a in &source.associations {
        if a.ends.iter().all(|e| moved.contains(&e.participant)) {
            moved.insert(a.id.clone());
        }
    }
    Ok(moved)
}

/// The strings of what moves, and the classes it names as types.
struct Leaves {
    all: BTreeSet<String>,
    class_refs: BTreeSet<String>,
}

fn strings(source: &Model, moved: &BTreeSet<String>) -> Leaves {
    fn walk(v: &serde_json::Value, out: &mut Leaves) {
        match v {
            serde_json::Value::String(s) => {
                out.all.insert(s.clone());
            }
            serde_json::Value::Array(a) => a.iter().for_each(|x| walk(x, out)),
            serde_json::Value::Object(o) => {
                if let Some(serde_json::Value::Object(r)) = o.get("ClassTypeRef")
                    && let Some(serde_json::Value::String(t)) = r.get("target")
                {
                    out.class_refs.insert(t.clone());
                }
                if let Some(serde_json::Value::String(p)) = o.get("participant") {
                    out.class_refs.insert(p.clone());
                }
                o.values().for_each(|x| walk(x, out));
            }
            _ => {}
        }
    }
    let mut out = Leaves {
        all: BTreeSet::new(),
        class_refs: BTreeSet::new(),
    };
    let values = source
        .enums
        .iter()
        .filter(|e| moved.contains(&e.id))
        .map(serde_json::to_value)
        .chain(
            source
                .classes
                .iter()
                .filter(|c| moved.contains(&c.id))
                .map(serde_json::to_value),
        )
        .chain(
            source
                .associations
                .iter()
                .filter(|a| moved.contains(&a.id))
                .map(serde_json::to_value),
        );
    for v in values.flatten() {
        walk(&v, &mut out);
    }
    out
}

/// The text with the blocks as written if it means the canonical one, else
/// the canonical one (blocks written out of the canonical order pair wrongly).
fn kept(text: &str, canonical: &str, used: &[Model]) -> String {
    let same = super::parse_with(text, used)
        .ok()
        .and_then(|m| super::print(&m).ok())
        .as_deref()
        == Some(canonical);
    if same { text } else { canonical }.to_string()
}

fn print(model: &Model) -> Result<String, String> {
    super::print(model).map_err(|e| e.to_string())
}

/// The enumerations, classes and associations of a model, by id.
fn elements(m: &Model) -> BTreeMap<String, String> {
    fn json<T: serde::Serialize>(v: &T) -> String {
        crate::canonical::to_string(v).unwrap_or_default()
    }
    m.enums
        .iter()
        .map(|e| (format!("enum {}", e.id), json(e)))
        .chain(
            m.classes
                .iter()
                .map(|c| (format!("class {}", c.id), json(c))),
        )
        .chain(
            m.associations
                .iter()
                .map(|a| (format!("association {}", a.id), json(a))),
        )
        .collect()
}

/// The blocks of a model as written, by their canonical form, so a moved or
/// unchanged block keeps the author's phrases.
#[derive(Default)]
struct Written {
    blocks: BTreeMap<String, String>,
}

impl Written {
    fn of(text: &str, model: &Model) -> Written {
        let mut blocks = BTreeMap::new();
        if let Ok(printed) = super::print(model) {
            let (w, p) = (super::blocks(text), super::blocks(&printed));
            if w.len() == p.len() {
                for (p, w) in p.iter().zip(&w) {
                    blocks.insert((*p).to_string(), (*w).to_string());
                }
            }
        }
        Written { blocks }
    }

    fn keep(&self, canonical: &str) -> String {
        let out: Vec<String> = super::blocks(canonical)
            .into_iter()
            .map(|b| self.blocks.get(b).cloned().unwrap_or_else(|| b.to_string()))
            .collect();
        super::join(&out)
    }
}
