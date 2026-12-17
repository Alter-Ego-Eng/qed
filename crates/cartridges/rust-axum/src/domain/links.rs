//! Objects reached through associations (step 28d): which ones an event or
//! the rules of a class read, and how the handler loads them.

use qed_cartridge_api::{CartridgeError, rust};
use qed_model::ir::{Expr, Model, Parameter};

use super::{ClassView, Event, View, tuml_words, unsupported};

/// An object an event reads values of, reached through associations (step
/// 28d): the handler loads it by its foreign key before the event, and the
/// event's method takes it as an argument.
pub struct Link {
    /// The far ends followed from the object of the event.
    pub path: Vec<String>,
    /// The Rust variable, from the ends' names: `customer`, `customer_country`.
    pub var: String,
    /// The variable it is reached from (`None`: the object of the event).
    pub from: Option<String>,
    /// The field of that object holding the foreign key, and its column.
    pub key: String,
    pub column: String,
    /// The store prefix and the type of the object loaded.
    pub store: String,
    pub ty: String,
    /// The objects of an end holding a list (`the orders`): loaded by the
    /// foreign key `key` of their table, which refers to this object.
    pub list: bool,
}

impl Link {
    /// The argument of a method that reads it: `customer: &Customer`,
    /// `orders: &[Order]`.
    pub fn param(&self) -> String {
        if self.list {
            format!("{}: &[{}]", self.var, self.ty)
        } else {
            format!("{}: &{}", self.var, self.ty)
        }
    }

    /// How a handler loads it, from the object `from` (the object of the
    /// handler, or the one it is reached from); `lock` holds a single object
    /// until the transaction ends.
    pub fn load(&self, from: &str, lock: bool) -> String {
        if self.list {
            format!(
                "let {} = store::{}_by_{}(&*tx, {from}.id).await?;",
                self.var, self.store, self.key
            )
        } else {
            format!(
                "let {} = store::{}_get(&*tx, {from}.{}, {lock}).await?;",
                self.var, self.store, self.key
            )
        }
    }
}

/// The objects an event reads values of, in the order to load them.
pub fn event_links(
    view: &View<'_>,
    c: &ClassView<'_>,
    e: &Event<'_>,
) -> Result<Vec<Link>, CartridgeError> {
    let values: Vec<&Expr> = e
        .transitions
        .iter()
        .flat_map(|t| {
            t.guard
                .iter()
                .chain(t.effect.iter().map(|a| &a.value))
                .chain(t.updates.iter().filter_map(|u| u.value.as_ref()))
        })
        .collect();
    let element = e.transitions.first().map_or("", |t| t.id.as_str());
    links_of(view, c, &values, e.params, element)
}

/// Whether a rule reads values of another object (step 28d): it is checked
/// apart, once the handler has loaded that object.
pub fn reads_linked(e: &Expr) -> bool {
    let mut paths = Vec::new();
    qed_cartridge_api::procedure::linked_paths(e, &mut paths);
    let mut ends = Vec::new();
    qed_cartridge_api::procedure::list_ends(e, &mut ends);
    !paths.is_empty() || !ends.is_empty()
}

/// The objects the rules of a class that read other objects need.
pub fn rule_links(view: &View<'_>, c: &ClassView<'_>) -> Result<Vec<Link>, CartridgeError> {
    let values: Vec<&Expr> = c
        .rules
        .iter()
        .map(|r| &r.expr)
        .filter(|e| reads_linked(e))
        .collect();
    let element = c
        .rules
        .iter()
        .find(|r| reads_linked(&r.expr))
        .map_or("", |r| r.id.as_str());
    let links = links_of(view, c, &values, &[], element)?;
    // A rule is checked again when an object it reads changes: the handler
    // of that object finds the objects whose rules read it by their foreign
    // key, which one association away is a column of their table.
    if links.iter().any(|l| l.from.is_some()) {
        return Err(unsupported(
            element,
            "a rule that reads through more than one association (\"the code of the country of the customer\") is not checked by services yet",
        ));
    }
    for (i, l) in links.iter().enumerate() {
        if l.ty == c.name || links[..i].iter().any(|m| m.ty == l.ty) {
            return Err(unsupported(
                element,
                format!(
                    "the rules of {} read two objects of the class {}, or one of their own class: not checked by services yet",
                    c.class.name, l.ty
                ),
            ));
        }
    }
    Ok(links)
}

/// The objects the values read, through associations, in the order to load
/// them (prefixes first).
pub fn links_of(
    view: &View<'_>,
    c: &ClassView<'_>,
    values: &[&Expr],
    params: &[Parameter],
    element: &str,
) -> Result<Vec<Link>, CartridgeError> {
    use qed_cartridge_api::procedure::linked_paths;
    let mut paths = Vec::new();
    for v in values {
        linked_paths(v, &mut paths);
    }
    let mut links: Vec<Link> = Vec::new();
    for path in paths {
        let (near, from) = match &path[..path.len() - 1] {
            [] => (c.class.id.clone(), None),
            before => {
                let prev = links
                    .iter()
                    .find(|l| l.path == before)
                    .expect("prefixes come first");
                (
                    participant(view.model, &before[before.len() - 1]),
                    Some(prev.var.clone()),
                )
            }
        };
        let end = path.last().expect("a path has an end");
        let name = |id: &str| id.rsplit_once('.').map_or(id, |(_, n)| n).to_string();
        let words: Vec<String> = path.iter().map(|p| rust::snake(&name(p))).collect();
        let var = rust::ident(&words.join("_"));
        let near_view = view
            .classes
            .iter()
            .find(|v| v.class.id == near)
            .ok_or_else(|| unsupported(element, format!("{near} is not stored")))?;
        if near_view
            .fields
            .iter()
            .any(|f| f.column.source.as_deref() == Some(end.as_str()) && f.column.nullable)
        {
            return Err(unsupported(
                element,
                format!(
                    "the {} may be absent: services do not read an end that may be empty yet (optional values are not generated for services)",
                    tuml_words(&name(end))
                ),
            ));
        }
        let key = near_view
            .fields
            .iter()
            .find(|f| f.column.source.as_deref() == Some(end.as_str()) && !f.column.nullable)
            .ok_or_else(|| {
                unsupported(
                    element,
                    format!(
                        "{near} does not hold the key of its {}: services follow an association from the class that refers to the other (its table has the foreign key)",
                        tuml_words(&name(end))
                    ),
                )
            })?;
        let target = participant(view.model, end);
        let target_view = view
            .classes
            .iter()
            .find(|v| v.class.id == target)
            .ok_or_else(|| unsupported(element, format!("{target} is not stored")))?;
        if params
            .iter()
            .any(|p| rust::ident(&rust::snake(&p.name)) == var)
            || RESERVED.contains(&var.as_str())
        {
            return Err(unsupported(
                element,
                format!(
                    "the {} has the name of a parameter of the event or of the handler",
                    words.join(" ")
                ),
            ));
        }
        links.push(Link {
            path,
            var,
            from,
            key: key.ident.clone(),
            column: key.column.name.clone(),
            store: target_view.var.clone(),
            ty: target_view.name.clone(),
            list: false,
        });
    }
    // The objects of ends holding a list: the far class refers to this one.
    let mut ends = Vec::new();
    for v in values {
        qed_cartridge_api::procedure::list_ends(v, &mut ends);
    }
    for end in ends {
        let name = end.rsplit_once('.').map_or(end.as_str(), |(_, n)| n);
        let var = rust::ident(&rust::snake(name));
        let near_end = view
            .model
            .associations
            .iter()
            .find(|a| a.ends.iter().any(|e| e.id == end))
            .and_then(|a| a.ends.iter().find(|e| e.id != end))
            .map(|e| e.id.clone())
            .unwrap_or_default();
        let target = participant(view.model, &end);
        let target_view = view
            .classes
            .iter()
            .find(|v| v.class.id == target)
            .ok_or_else(|| unsupported(element, format!("{target} is not stored")))?;
        let key = target_view
            .fields
            .iter()
            .find(|f| f.column.source.as_deref() == Some(near_end.as_str()))
            .ok_or_else(|| {
                unsupported(
                    element,
                    format!(
                        "{target} does not hold the key of the association to {}: services read a list of objects that refer to this one",
                        c.class.name
                    ),
                )
            })?;
        if key.column.nullable {
            return Err(unsupported(
                element,
                format!(
                    "an object of the {} may have no {}: services do not read such a list yet (optional values are not generated for services)",
                    tuml_words(name),
                    tuml_words(near_end.rsplit_once('.').map_or("", |(_, n)| n))
                ),
            ));
        }
        if params
            .iter()
            .any(|p| rust::ident(&rust::snake(&p.name)) == var)
            || RESERVED.contains(&var.as_str())
            || links.iter().any(|l| l.var == var)
        {
            return Err(unsupported(
                element,
                format!(
                    "the {} has the name of a parameter of the event or of the handler",
                    tuml_words(name)
                ),
            ));
        }
        links.push(Link {
            path: vec![end.clone()],
            var,
            from: None,
            key: key.ident.clone(),
            column: key.column.name.clone(),
            store: target_view.var.clone(),
            ty: target_view.name.clone(),
            list: true,
        });
    }
    Ok(links)
}

/// Names of the handlers' own variables, which an object cannot take.
const RESERVED: [&str; 10] = [
    "item", "db", "tx", "id", "app", "params", "new", "changes", "other", "owner",
];

fn participant(model: &Model, end: &str) -> String {
    model
        .associations
        .iter()
        .flat_map(|a| &a.ends)
        .find(|e| e.id == end)
        .map(|e| e.participant.clone())
        .unwrap_or_default()
}
