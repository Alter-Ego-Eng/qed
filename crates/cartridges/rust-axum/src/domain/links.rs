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
    /// The end may be empty (`assignee: optional Person`): the key is an
    /// `Option`.
    pub nullable: bool,
    /// The object may be missing: its end, or one before it on the path,
    /// may be empty. Methods take it as an `Option<&T>`.
    pub optional: bool,
}

impl Link {
    /// The argument of a method that reads it: `customer: &Customer`,
    /// `orders: &[Order]`, `assignee: Option<&Person>`.
    pub fn param(&self) -> String {
        if self.list {
            format!("{}: &[{}]", self.var, self.ty)
        } else if self.optional {
            format!("{}: Option<&{}>", self.var, self.ty)
        } else {
            format!("{}: &{}", self.var, self.ty)
        }
    }

    /// The argument passing its variable, loaded from the object of the
    /// handler: an `Option` when the object may be missing.
    pub fn arg(&self) -> String {
        if self.optional {
            format!("{}.as_ref()", self.var)
        } else {
            format!("&{}", self.var)
        }
    }

    /// The argument passing the variable `var` (an `Option` when it is in
    /// `optional`) to a method that reads this object.
    pub fn arg_of(&self, var: &str, optional: &[String]) -> String {
        match (self.optional, optional.iter().any(|v| v == var)) {
            (true, true) => format!("{var}.as_ref()"),
            (true, false) => format!("Some(&{var})"),
            (false, _) => format!("&{var}"),
        }
    }

    /// How a handler loads it, from the object `from` (the object of the
    /// handler, or the one it is reached from) with the client `db` (`&*tx`,
    /// or `&**db` outside a transaction); `lock` holds a single object until
    /// the transaction ends; `from_optional`: `from` is an `Option`. The variable is
    /// an `Option` when that object may be missing.
    pub fn load_in(&self, db: &str, from: &str, from_optional: bool, lock: bool) -> String {
        if self.list {
            return format!(
                "let {} = store::{}_by_{}({db}, {from}.id).await?;",
                self.var, self.store, self.key
            );
        }
        let key = match (from_optional, self.nullable) {
            (false, false) => {
                return format!(
                    "let {} = store::{}_get({db}, {from}.{}, {lock}).await?;",
                    self.var, self.store, self.key
                );
            }
            (false, true) => format!("{from}.{}", self.key),
            (true, false) => format!("{from}.as_ref().map(|o| o.{})", self.key),
            (true, true) => format!("{from}.as_ref().and_then(|o| o.{})", self.key),
        };
        format!(
            "let {} = match {key} {{\n    Some(key) => Some(store::{}_get({db}, key, {lock}).await?),\n    None => None,\n}};",
            self.var, self.store
        )
    }

    /// Whether the variable `load_in` gives is an `Option`.
    pub fn loads_optional(&self, from_optional: bool) -> bool {
        !self.list && (from_optional || self.nullable)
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
    // A rule is checked again when an object it reads changes: the handler
    // of that object walks back the associations followed, finding the
    // objects at each step by the foreign key they hold (`reverse_checks`).
    // Two objects of one class, or one of the rule's own class, are found
    // the same way, once per association.
    links_of(view, c, &values, &[], element)
}

/// How a handler loads `links`, each from the object `from_of` names (a
/// variable: `item`, `other` or another link's), locking those `lock_of`
/// says. The single objects of one class it locks (`the origin`, `the
/// border`, `the country of the customer`) are locked together in the order
/// of their ids, once the objects they are reached from are loaded, so two
/// handlers that lock several of them do not wait on each other (objects
/// that may be missing are locked one by one). Lines at `indent`;
/// `optional`: the variables holding an `Option`, extended with those
/// loaded so.
pub fn loads(
    links: &[&Link],
    from_of: impl Fn(&Link) -> String,
    lock_of: impl Fn(&Link) -> bool,
    indent: usize,
    optional: &mut Vec<String>,
) -> String {
    let pad = " ".repeat(indent);
    let mut order: Vec<&Link> = links.to_vec();
    // The first link of each group, and the group's keys.
    let mut blocks: Vec<(String, String, Vec<String>)> = Vec::new();
    let mut stores: Vec<&str> = Vec::new();
    for l in links {
        if !l.list && lock_of(l) && !stores.contains(&l.store.as_str()) {
            stores.push(&l.store);
        }
    }
    for store in stores {
        let members: Vec<&Link> = order
            .iter()
            .copied()
            .filter(|m| !m.list && !m.optional && lock_of(m) && m.store == store)
            .collect();
        if members.len() < 2
            || members
                .iter()
                .any(|m| members.iter().any(|n| from_of(m) == n.var))
        {
            continue;
        }
        // Where every object they are reached from is loaded.
        let at = members
            .iter()
            .map(|m| {
                let from = from_of(m);
                order
                    .iter()
                    .position(|o| o.var == from)
                    .map_or(0, |k| k + 1)
            })
            .max()
            .unwrap_or(0);
        // The members before it move there, unless a link before it is
        // reached from one of them.
        let early: Vec<&Link> = order[..at]
            .iter()
            .copied()
            .filter(|o| members.iter().any(|m| m.var == o.var))
            .collect();
        if order[..at]
            .iter()
            .any(|o| early.iter().any(|m| from_of(o) == m.var))
        {
            continue;
        }
        let mut rest: Vec<&Link> = order
            .iter()
            .copied()
            .filter(|o| !early.iter().any(|m| m.var == o.var))
            .collect();
        let at = at - early.len();
        rest.splice(at..at, early);
        order = rest;
        let first = order
            .iter()
            .find(|o| members.iter().any(|m| m.var == o.var))
            .expect("a group has members");
        let keys = order
            .iter()
            .filter(|o| members.iter().any(|m| m.var == o.var))
            .map(|m| format!("{}.{}", from_of(m), m.key))
            .collect();
        blocks.push((first.var.clone(), store.to_string(), keys));
    }
    let mut s = String::new();
    for l in order {
        let lock = lock_of(l);
        if let Some((_, store, keys)) = blocks.iter().find(|(v, ..)| *v == l.var) {
            let array = crate::layout::list(
                indent + 4,
                "let mut keys = [",
                keys,
                "];",
                crate::layout::ARRAY,
            );
            s.push_str(&format!(
                "{pad}{{\n{pad}    {array}\n{pad}    keys.sort();\n{pad}    for key in keys {{\n{pad}        store::{store}_get(&*tx, key, true).await?;\n{pad}    }}\n{pad}}}\n"
            ));
        }
        let from = from_of(l);
        let from_optional = optional.contains(&from);
        for line in l.load_in("&*tx", &from, from_optional, lock).lines() {
            s.push_str(&format!("{pad}{line}\n"));
        }
        if l.loads_optional(from_optional) {
            optional.push(l.var.clone());
        }
    }
    s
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
        let (near, from, after_optional) = match &path[..path.len() - 1] {
            [] => (c.class.id.clone(), None, false),
            before => {
                let prev = links
                    .iter()
                    .find(|l| l.path == before)
                    .expect("prefixes come first");
                (
                    participant(view.model, &before[before.len() - 1]),
                    Some(prev.var.clone()),
                    prev.optional,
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
        let key = near_view
            .fields
            .iter()
            .find(|f| f.column.source.as_deref() == Some(end.as_str()))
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
            nullable: key.column.nullable,
            optional: key.column.nullable || after_optional,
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
            nullable: key.column.nullable,
            optional: false,
        });
    }
    Ok(links)
}

/// Names of the handlers' own variables, which an object cannot take.
const RESERVED: [&str; 12] = [
    "item", "db", "tx", "id", "app", "params", "new", "changes", "other", "owner", "broken",
    "given",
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
