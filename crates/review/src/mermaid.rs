//! Mermaid diagrams: a class diagram of the whole model and one state diagram
//! per state machine. Changed elements can be highlighted.

use std::collections::BTreeMap;

use qed_model::ir::{AttrKind, Class, Model, Multiplicity, StateMachine, TypeRef};
use qed_model::tuml::{self, PrintError};

/// How an element is highlighted in a review diagram.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mark {
    Added,
    Changed,
    /// Only renamed or moved members.
    Renamed,
    Removed,
}

impl Mark {
    fn class(self) -> &'static str {
        match self {
            Mark::Added => "added",
            Mark::Changed => "changed",
            Mark::Renamed => "renamed",
            Mark::Removed => "removed",
        }
    }

    fn style(self) -> &'static str {
        match self {
            Mark::Added => "fill:#e6f4ea,stroke:#1e8e3e,stroke-width:2px",
            Mark::Changed => "fill:#fef7e0,stroke:#b06000,stroke-width:2px",
            Mark::Renamed => "fill:#e8f0fe,stroke:#1a73e8,stroke-width:2px",
            Mark::Removed => "fill:#fce8e6,stroke:#c5221f,stroke-width:2px,stroke-dasharray:4",
        }
    }
}

/// Highlights, keyed by class or enumeration name (class diagrams) or by
/// state identifier (state diagrams).
pub type Marks = BTreeMap<String, Mark>;

/// Text for a Mermaid label or tooltip. Characters with a meaning in Mermaid
/// become entity codes, so model text (rules can quote any string) cannot
/// change the diagram's structure; line breaks become spaces.
pub fn text(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        match c {
            '"' => out.push_str("#quot;"),
            '#' => out.push_str("#35;"),
            ';' => out.push_str("#59;"),
            '<' => out.push_str("#lt;"),
            '>' => out.push_str("#gt;"),
            '%' => out.push_str("#37;"),
            '`' => out.push_str("#96;"),
            '{' => out.push_str("#123;"),
            '}' => out.push_str("#125;"),
            '\n' | '\r' | '\t' => out.push(' '),
            c => out.push(c),
        }
    }
    out
}

fn cardinality(m: &Multiplicity) -> String {
    match (m.lower, m.upper) {
        (l, Some(u)) if l == u => l.to_string(),
        (l, Some(u)) => format!("{l}..{u}"),
        (0, None) => "*".into(),
        (l, None) => format!("{l}..*"),
    }
}

/// The anchor of a top-level element's section in a documentation page.
pub fn anchor(name: &str) -> String {
    name.to_ascii_lowercase()
}

/// The class diagram of a model: enumerations, classes with their value
/// attributes, inheritance, containment, references and associations.
/// Descriptions become tooltips.
pub fn class_diagram(model: &Model, marks: &Marks) -> Result<String, PrintError> {
    let mut s = String::from("classDiagram\n");
    let mut edges = String::new();
    let mut tips = String::new();
    let mut tip = |name: &str, d: &Option<String>| {
        if let Some(d) = d {
            tips.push_str(&format!(
                "  click {name} href \"#{}\" \"{}\"\n",
                anchor(name),
                text(&tuml::summary(d))
            ));
        }
    };
    for e in &model.enums {
        s.push_str(&format!("  class {} {{\n    <<enumeration>>\n", e.name));
        for l in &e.literals {
            s.push_str(&format!("    {}\n", l.name));
        }
        s.push_str("  }\n");
        tip(&e.name, &e.description);
    }
    for c in &model.classes {
        let members: Vec<String> = c
            .attrs
            .iter()
            .filter(|a| !matches!(a.r#type, TypeRef::ClassTypeRef { .. }))
            .map(|a| {
                Ok(format!(
                    "{}: {}",
                    tuml::names::words(&a.name),
                    tuml::attribute_type(a)?
                ))
            })
            .collect::<Result<_, PrintError>>()?;
        if members.is_empty() && !c.r#abstract {
            s.push_str(&format!("  class {}\n", c.name));
        } else {
            s.push_str(&format!("  class {} {{\n", c.name));
            if c.r#abstract {
                s.push_str("    <<abstract>>\n");
            }
            for m in &members {
                s.push_str(&format!("    {m}\n"));
            }
            s.push_str("  }\n");
        }
        tip(&c.name, &c.description);
        if let Some(sup) = &c.superclass {
            edges.push_str(&format!("  {sup} <|-- {}\n", c.name));
        }
        for a in &c.attrs {
            if let TypeRef::ClassTypeRef { target } = &a.r#type {
                let arrow = match a.kind {
                    AttrKind::Value => "*--",
                    AttrKind::Ref => "-->",
                };
                edges.push_str(&format!(
                    "  {} {arrow} \"{}\" {target} : {}\n",
                    c.name,
                    cardinality(&a.multiplicity),
                    text(&tuml::names::words(&a.name))
                ));
            }
        }
    }
    for a in &model.associations {
        if let [x, y] = a.ends.as_slice() {
            edges.push_str(&format!(
                "  {} \"{}\" -- \"{}\" {} : {}\n",
                x.participant,
                cardinality(&x.multiplicity),
                cardinality(&y.multiplicity),
                y.participant,
                a.name
            ));
        } else {
            s.push_str(&format!(
                "  class {} {{\n    <<association>>\n  }}\n",
                a.name
            ));
            for e in &a.ends {
                edges.push_str(&format!(
                    "  {} -- \"{}\" {} : {}\n",
                    a.name,
                    cardinality(&e.multiplicity),
                    e.participant,
                    text(&tuml::names::words(&e.name))
                ));
            }
        }
        tip(&a.name, &a.description);
    }
    s.push_str(&edges);
    s.push_str(&tips);
    for (name, mark) in marks {
        s.push_str(&format!("  style {name} {}\n", mark.style()));
    }
    Ok(s)
}

fn state_node(name: &str) -> String {
    format!("S_{name}")
}

/// The state diagram of one state machine. State descriptions are shown in
/// the states (first sentence), transitions carry their event, guard and
/// effects.
pub fn state_diagram(
    class: &Class,
    sm: &StateMachine,
    marks: &Marks,
) -> Result<String, PrintError> {
    state_diagram_with(class, sm, marks, &Marks::new())
}

/// A state diagram whose transitions are marked too (keyed by transition
/// identifier): their labels start with the sign of the change, `+`, `~` or
/// `−`, as Mermaid cannot colour one transition of a state diagram.
pub fn state_diagram_with(
    _class: &Class,
    sm: &StateMachine,
    marks: &Marks,
    edges: &Marks,
) -> Result<String, PrintError> {
    let mut s = String::from("stateDiagram-v2\n  direction LR\n");
    for st in &sm.states {
        s.push_str(&format!(
            "  state \"{}\" as {}\n",
            text(&st.name),
            state_node(&st.name)
        ));
        if let Some(d) = &st.description {
            s.push_str(&format!(
                "  {} : {}\n",
                state_node(&st.name),
                text(&tuml::summary(d))
            ));
        }
    }
    let name_of = |id: &str| tuml::names::last_segment(id).to_string();
    s.push_str(&format!(
        "  [*] --> {}\n",
        state_node(&name_of(&sm.initial))
    ));
    for t in &sm.transitions {
        let sign = match edges.get(&t.id) {
            Some(Mark::Added) => "+ ",
            Some(Mark::Changed | Mark::Renamed) => "~ ",
            Some(Mark::Removed) => "− ",
            None => "",
        };
        s.push_str(&format!(
            "  {} --> {} : {sign}{}\n",
            state_node(&name_of(&t.source)),
            state_node(&name_of(&t.target)),
            text(&tuml::transition_label(t)?)
        ));
    }
    for st in sm.states.iter().filter(|st| st.r#final) {
        s.push_str(&format!("  {} --> [*]\n", state_node(&st.name)));
    }
    let used: Vec<Mark> = [Mark::Added, Mark::Changed, Mark::Renamed, Mark::Removed]
        .into_iter()
        .filter(|m| marks.values().any(|v| v == m))
        .collect();
    for m in &used {
        s.push_str(&format!("  classDef {} {}\n", m.class(), m.style()));
    }
    for st in &sm.states {
        if let Some(m) = marks.get(&st.id) {
            s.push_str(&format!("  class {} {}\n", state_node(&st.name), m.class()));
        }
    }
    Ok(s)
}
