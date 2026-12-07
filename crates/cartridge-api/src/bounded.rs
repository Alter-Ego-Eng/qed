//! The bounded view of a model, shared by cartridges for fixed-size targets
//! (embedded C, hardware): every value has a fixed width and an initial value,
//! every integer a range within 32 bits, and there is no heap, so no
//! references, associations or class hierarchies.
//!
//! The checks run once here, and refusals name the element at fault, so every
//! fixed-size target refuses the same models for the same reasons.

use qed_model::ir::{
    AttrKind, Attribute, Class, Expr, Model, Parameter, PrimType, Range, StateMachine, Transition,
    TypeRef,
};

use crate::CartridgeError;

pub const INT32_MIN: i64 = -2_147_483_648;
pub const INT32_MAX: i64 = 2_147_483_647;

/// What a value holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Kind {
    /// An integer within its range (inside 32-bit integers).
    Int(Range),
    Bool,
    /// An enumeration, by its model id.
    Enum(String),
}

/// A stored attribute.
pub struct Value<'a> {
    pub attr: &'a Attribute,
    pub kind: Kind,
    pub initial: &'a Expr,
}

/// An event: every transition on it, with the parameters they share.
pub struct Event<'a> {
    pub name: String,
    pub params: &'a [Parameter],
    /// The kind of each parameter, in order.
    pub kinds: Vec<Kind>,
    pub transitions: Vec<&'a Transition>,
}

pub struct BoundedClass<'a> {
    pub class: &'a Class,
    pub values: Vec<Value<'a>>,
    pub machine: Option<&'a StateMachine>,
    pub events: Vec<Event<'a>>,
}

pub fn unsupported(element: &str, reason: impl Into<String>) -> CartridgeError {
    CartridgeError::Unsupported {
        element: element.to_string(),
        reason: reason.into(),
    }
}

/// The classes of a model, checked for a fixed-size target. `target` names it
/// in refusals: `embedded`, `hardware`.
pub fn classes<'a>(
    model: &'a Model,
    target: &str,
) -> Result<Vec<BoundedClass<'a>>, CartridgeError> {
    if let Some(a) = model.associations.first() {
        return Err(unsupported(
            &a.id,
            format!(
                "associations need storage for links between objects; not supported on {target} targets yet"
            ),
        ));
    }
    model.classes.iter().map(|c| class(c, target)).collect()
}

fn class<'a>(c: &'a Class, target: &str) -> Result<BoundedClass<'a>, CartridgeError> {
    if c.superclass.is_some() || c.r#abstract {
        return Err(unsupported(
            &c.id,
            format!("class hierarchies are not supported on {target} targets yet"),
        ));
    }
    let mut values = Vec::new();
    for a in &c.attrs {
        let what = format!("the {}", words(&a.name));
        if a.kind != AttrKind::Value {
            return Err(unsupported(&a.id, format!("{what} is a reference")));
        }
        if (a.multiplicity.lower, a.multiplicity.upper) != (1, Some(1)) {
            return Err(unsupported(
                &a.id,
                format!(
                    "{what} is optional or holds several values: {target} objects hold exactly one value per attribute"
                ),
            ));
        }
        let Some(initial) = &a.initial else {
            return Err(unsupported(
                &a.id,
                format!(
                    "{what} needs an initial value (`, initially ...`): {target} objects never hold undefined values"
                ),
            ));
        };
        let kind = kind(&a.id, &what, &a.r#type, a.range.as_ref(), target)?;
        values.push(Value {
            attr: a,
            kind,
            initial,
        });
    }
    let machine = c.statemachine.as_ref();
    let mut events: Vec<Event<'a>> = Vec::new();
    if let Some(m) = machine {
        for t in &m.transitions {
            match events.iter_mut().find(|e| e.name == t.event.name) {
                Some(e) if e.params != t.event.params.as_slice() => {
                    return Err(unsupported(
                        &t.id,
                        format!(
                            "the event `{}` has other parameters (or ranges) in another transition",
                            e.name
                        ),
                    ));
                }
                Some(e) => e.transitions.push(t),
                None => {
                    let mut kinds = Vec::new();
                    for p in &t.event.params {
                        let what = format!("the parameter {}", words(&p.name));
                        kinds.push(kind(&t.id, &what, &p.r#type, p.range.as_ref(), target)?);
                    }
                    events.push(Event {
                        name: t.event.name.clone(),
                        params: &t.event.params,
                        kinds,
                        transitions: vec![t],
                    });
                }
            }
        }
    }
    Ok(BoundedClass {
        class: c,
        values,
        machine,
        events,
    })
}

/// The kind of a value (attribute or parameter), or why it cannot be stored.
fn kind(
    element: &str,
    what: &str,
    t: &TypeRef,
    range: Option<&Range>,
    target: &str,
) -> Result<Kind, CartridgeError> {
    match t {
        TypeRef::PrimTypeRef {
            prim: PrimType::Int,
        } => {
            let r = range.ok_or_else(|| {
                unsupported(
                    element,
                    format!(
                        "{what} needs a range (`integer from ... to ...`): {target} types have a fixed width"
                    ),
                )
            })?;
            if r.min < INT32_MIN || r.max > INT32_MAX {
                return Err(unsupported(
                    element,
                    format!("the range of {what} does not fit 32-bit integers"),
                ));
            }
            Ok(Kind::Int(r.clone()))
        }
        TypeRef::PrimTypeRef {
            prim: PrimType::Bool,
        } => Ok(Kind::Bool),
        TypeRef::EnumTypeRef { target: e } => Ok(Kind::Enum(e.clone())),
        TypeRef::PrimTypeRef {
            prim: PrimType::Decimal,
        } => Err(unsupported(
            element,
            format!(
                "{what} is a decimal: use an integer with a range, in the unit you need (for example tenths)"
            ),
        )),
        TypeRef::PrimTypeRef { prim } => Err(unsupported(
            element,
            format!("{what} has type {prim:?}, which {target} targets do not store yet"),
        )),
        TypeRef::ClassTypeRef { .. } => Err(unsupported(
            element,
            format!("{what} refers to an object: not supported on {target} targets yet"),
        )),
    }
}

impl Event<'_> {
    /// Whether some state has transitions on this event that all have
    /// conditions: then the event can be refused.
    pub fn refusable(&self) -> bool {
        self.transitions.iter().any(|t| {
            t.guard.is_some()
                && !self
                    .transitions
                    .iter()
                    .any(|u| u.source == t.source && u.guard.is_none())
        })
    }

    /// Whether a parameter is read by a condition or an effect (or checked
    /// against its range).
    pub fn uses(&self, p: &Parameter) -> bool {
        p.range.is_some()
            || self.transitions.iter().any(|t| {
                t.guard.as_ref().is_some_and(|g| uses_param(g, &p.name))
                    || t.effect.iter().any(|a| uses_param(&a.value, &p.name))
            })
    }
}

impl BoundedClass<'_> {
    /// The name of a state of the class's machine, by its id.
    pub fn state_name<'s>(&'s self, id: &'s str) -> &'s str {
        self.machine
            .and_then(|m| m.states.iter().find(|st| st.id == id))
            .map_or(id, |st| st.name.as_str())
    }
}

pub fn uses_param(e: &Expr, name: &str) -> bool {
    match e {
        Expr::ParamRef { name: n } => n == name,
        Expr::Unary { operand, .. } => uses_param(operand, name),
        Expr::Binary { lhs, rhs, .. } => uses_param(lhs, name) || uses_param(rhs, name),
        _ => false,
    }
}

/// IR name back to model words: `alarmCount` becomes `alarm count`.
pub fn words(name: &str) -> String {
    let mut s = String::new();
    for c in name.chars() {
        if c.is_uppercase() {
            s.push(' ');
            s.extend(c.to_lowercase());
        } else {
            s.push(c);
        }
    }
    s
}

/// A number as the model writes it: `negative 40`.
pub fn words_num(v: i64) -> String {
    if v < 0 {
        format!("negative {}", v.unsigned_abs())
    } else {
        v.to_string()
    }
}
