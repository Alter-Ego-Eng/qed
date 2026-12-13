//! An interpreter of a model's state machines, and conformance tests derived
//! from it (roadmap step 18d, the first rungs of the conformance ladder).
//!
//! The interpreter runs a class as the generated embedded code does: an event
//! whose parameters leave their ranges is `out of range`; otherwise the first
//! transition from the current state whose condition holds fires, with every
//! effect, list update and operation call computed from the values before the
//! event, on a copy; the copy replaces the object only if every range and rule
//! holds (`rule broken` otherwise). No transition from the state is `not
//! allowed`; transitions that all have conditions, none holding, `refused`.
//!
//! [`suite`] derives event sequences from the model: a breadth-first search
//! over the reachable objects with boundary values of every parameter (one
//! below, at and one above each end of its range, and the middle), keeping a
//! sequence whenever it reaches a new (state, event, outcome, transition,
//! values) combination, then seeded random walks. Running each sequence on the
//! model and on an implementation and comparing every step is back-to-back
//! testing: an implementation that differs on any sequence does not conform.

pub mod c;
pub mod process;
pub mod python;
pub mod rust;

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, BinaryHeap, VecDeque};

use qed_cartridge_api::bounded::{self, BoundedClass, Kind};
use qed_cartridge_api::procedure::{self, Branch, Fold, Operator, Procedure, Value};
use qed_cartridge_api::rewrite;
use qed_cartridge_api::targets::{self, Outcome};
use qed_model::ir::{BinaryOp, Expr, ListOp, Model, Operation, PrimType, TypeRef, UnaryOp};

/// A value of an attribute: a whole number, a truth value, the index of an
/// enumeration's literal, or a list.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Val {
    Int(i64),
    Bool(bool),
    Enum(usize),
    List(Vec<Val>),
}

/// An object of the class: the index of its state, and its values in the
/// order of the class's attributes.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Object {
    pub state: usize,
    pub values: Vec<Val>,
}

/// One event of a test: its index in [`Sim::events`], its arguments
/// (whole numbers; 0 or 1 for a truth value; a literal's index), and what
/// the integrator's functions it calls return, in the order of the calls
/// (`None`: the function refuses). An integrator's function is an input of
/// the test: the model says only what it may return.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Step {
    pub event: usize,
    pub args: Vec<i64>,
    pub results: Vec<Option<i64>>,
}

/// The words of an outcome, as test drivers print them.
pub fn outcome_word(o: Outcome) -> &'static str {
    match o {
        Outcome::Ok => "ok",
        Outcome::InvalidArgument => "invalid_argument",
        Outcome::OutOfRange => "out_of_range",
        Outcome::NotAllowed => "not_allowed",
        Outcome::Refused => "refused",
        Outcome::RuleBroken => "rule_broken",
    }
}

/// The interpreter of one class with a state machine.
pub struct Sim<'a> {
    model: &'a Model,
    class: BoundedClass<'a>,
    /// The queries of the class's lists (step 24).
    queries: Vec<bounded::BoundedQuery<'a>>,
}

/// Values in scope while evaluating: parameters and quantified elements.
type Scope = Vec<(String, Val)>;

impl<'a> Sim<'a> {
    /// The classes of a model that have a state machine, as the embedded
    /// targets see them.
    pub fn classes(model: &'a Model) -> Result<Vec<Sim<'a>>, String> {
        let classes = bounded::classes(model, targets::c()).map_err(|e| e.to_string())?;
        let mut queries = bounded::queries(model, targets::c()).map_err(|e| e.to_string())?;
        Ok(classes
            .into_iter()
            .filter(|c| c.machine.is_some())
            .map(|class| {
                let (mine, rest) = queries.drain(..).partition(|q| q.class == class.class.id);
                queries = rest;
                Sim {
                    model,
                    class,
                    queries: mine,
                }
            })
            .collect())
    }

    pub fn name(&self) -> &str {
        &self.class.class.name
    }

    /// The class as the bounded view gives it.
    pub fn class(&self) -> &BoundedClass<'a> {
        &self.class
    }

    /// Whether an expression of the model holds of an object, with no names
    /// in scope: a rule, as the model states it.
    pub fn holds_expr(&self, obj: &Object, e: &Expr) -> Option<bool> {
        match self.eval(obj, &Vec::new(), e)? {
            Val::Bool(b) => Some(b),
            _ => None,
        }
    }

    /// The events, in the order of the class's functions: name and the
    /// candidate values of each parameter.
    pub fn events(&self) -> Vec<(String, Vec<Vec<i64>>)> {
        self.class
            .events
            .iter()
            .map(|e| {
                (
                    e.name.clone(),
                    e.kinds.iter().map(|k| self.candidates(k)).collect(),
                )
            })
            .collect()
    }

    /// Boundary values of a parameter's type: around both ends of a range
    /// and its middle, and around every number the model's conditions,
    /// effects, rules and operations compare with; both truth values; every
    /// literal.
    fn candidates(&self, k: &Kind) -> Vec<i64> {
        match k {
            Kind::IntKind { .. } => {
                let r = bounded::range(k).expect("embedded integers have ranges");
                let mut v: Vec<i64> = self
                    .constants()
                    .into_iter()
                    .flat_map(|c| [c - 1, c, c + 1])
                    .filter(|x| r.min <= *x && *x <= r.max)
                    .collect();
                v.extend([
                    r.min - 1,
                    r.min,
                    r.min + 1,
                    r.min + (r.max - r.min) / 2,
                    r.max - 1,
                    r.max,
                    r.max + 1,
                ]);
                v.retain(|x| (i64::from(i32::MIN)..=i64::from(i32::MAX)).contains(x));
                v.sort_unstable();
                v.dedup();
                v
            }
            Kind::BoolKind => vec![0, 1],
            Kind::EnumKind { enumeration } => {
                let n = self
                    .enumeration(enumeration)
                    .map_or(1, |e| e.literals.len());
                (0..n as i64).collect()
            }
        }
    }

    /// The whole numbers written in the class's conditions, effects and
    /// rules, and in the cases of the operations it calls.
    fn constants(&self) -> Vec<i64> {
        let mut out = Vec::new();
        let mut walk = |e: &Expr| collect_ints(e, &mut out);
        for t in &self.machine().transitions {
            t.guard.iter().for_each(&mut walk);
            t.effect.iter().for_each(|a| walk(&a.value));
            t.updates
                .iter()
                .filter_map(|u| u.value.as_ref())
                .for_each(&mut walk);
            for c in &t.calls {
                c.args.iter().for_each(&mut walk);
                if let Some(op) = self.operation(&c.operation) {
                    for case in &op.cases {
                        case.condition.iter().for_each(&mut walk);
                        case.result.iter().for_each(&mut walk);
                    }
                }
            }
        }
        self.class
            .class
            .invariants
            .iter()
            .for_each(|i| walk(&i.expr));
        self.queries
            .iter()
            .filter_map(|q| q.query.condition.as_ref())
            .for_each(&mut walk);
        out.sort_unstable();
        out.dedup();
        out
    }

    fn enumeration(&self, id: &str) -> Option<&'a qed_model::ir::Enum> {
        self.model.enums.iter().find(|e| e.id == id)
    }

    /// The index of an enumeration literal within its enumeration.
    fn literal(&self, id: &str) -> Option<usize> {
        self.model
            .enums
            .iter()
            .find_map(|e| e.literals.iter().position(|l| l.id == id))
    }

    /// The operations the integrator provides (no cases in the model)
    /// that the class calls, by name.
    pub fn externals(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for t in &self.machine().transitions {
            for c in &t.calls {
                if let Some(op) = self.operation(&c.operation)
                    && op.cases.is_empty()
                    && !out.contains(&op.name)
                {
                    out.push(op.name.clone());
                }
            }
        }
        out
    }

    /// The candidate results of the integrator's functions an event calls,
    /// one list per call, in order: around both ends of the result's range
    /// (one outside each end: a broken contract) and its middle; `None`
    /// when the function may refuse.
    fn result_slots(&self, event: usize) -> Vec<Vec<Option<i64>>> {
        let mut slots: Vec<Vec<Option<i64>>> = Vec::new();
        for t in &self.class.events[event].transitions {
            let externals = t
                .calls
                .iter()
                .filter_map(|c| self.operation(&c.operation))
                .filter(|op| op.cases.is_empty());
            for (k, op) in externals.enumerate() {
                let mut v: Vec<Option<i64>> = match (&op.result.r#type, &op.result.range) {
                    (_, Some(r)) => {
                        let mut v: Vec<i64> = self
                            .constants()
                            .into_iter()
                            .flat_map(|c| [c - 1, c, c + 1])
                            .filter(|x| r.min <= *x && *x <= r.max)
                            .collect();
                        v.extend([
                            r.min - 1,
                            r.min,
                            r.min + (r.max - r.min) / 2,
                            r.max,
                            r.max + 1,
                        ]);
                        v.sort_unstable();
                        v.dedup();
                        v.into_iter().map(Some).collect()
                    }
                    (
                        TypeRef::PrimTypeRef {
                            prim: PrimType::Bool,
                        },
                        None,
                    ) => vec![Some(0), Some(1)],
                    (TypeRef::EnumTypeRef { target }, None) => {
                        let n = self.enumeration(target).map_or(1, |e| e.literals.len());
                        (0..n as i64).map(Some).collect()
                    }
                    _ => vec![Some(0)],
                };
                if op.refuses {
                    v.push(None);
                }
                if slots.len() <= k {
                    slots.push(Vec::new());
                }
                for x in v {
                    if !slots[k].contains(&x) {
                        slots[k].push(x);
                    }
                }
            }
        }
        slots
    }

    fn operation(&self, id: &str) -> Option<&'a Operation> {
        self.model.operations.iter().find(|o| o.id == id)
    }

    fn machine(&self) -> &'a qed_model::ir::StateMachine {
        self.class.machine.expect("a class with a machine")
    }

    fn state_index(&self, id: &str) -> usize {
        self.machine()
            .states
            .iter()
            .position(|s| s.id == id)
            .unwrap_or(0)
    }

    /// The name of the state machine.
    pub fn machine_name(&self) -> &str {
        &self.machine().name
    }

    /// The attributes, in order: name, and whether it is a list.
    pub fn values(&self) -> Vec<(String, bool)> {
        self.class
            .values
            .iter()
            .map(|v| (v.attr.name.clone(), v.capacity.is_some()))
            .collect()
    }

    /// Every transition id of the machine.
    pub fn transitions(&self) -> Vec<String> {
        self.machine()
            .transitions
            .iter()
            .map(|t| t.id.clone())
            .collect()
    }

    /// The object after `init`.
    pub fn init(&self) -> (Outcome, Object) {
        let values = self
            .class
            .values
            .iter()
            .map(|v| match (v.capacity, v.initial) {
                (Some(_), _) => Val::List(Vec::new()),
                (None, Some(e)) => self
                    .eval(
                        &Object {
                            state: 0,
                            values: Vec::new(),
                        },
                        &Vec::new(),
                        e,
                    )
                    .unwrap_or(Val::Int(0)),
                (None, None) => Val::Int(0),
            })
            .collect();
        let obj = Object {
            state: self.state_index(&self.machine().initial),
            values,
        };
        if self.rules_hold(&obj) {
            (Outcome::Ok, obj)
        } else {
            (Outcome::RuleBroken, obj)
        }
    }

    /// Run one event: its outcome, the object after it, and the transition
    /// that fired.
    pub fn fire(&self, obj: &Object, step: &Step) -> (Outcome, Object, Option<String>) {
        let e = &self.class.events[step.event];
        for (k, a) in e.kinds.iter().zip(&step.args) {
            if let Some(r) = bounded::range(k)
                && (*a < r.min || *a > r.max)
            {
                return (Outcome::OutOfRange, obj.clone(), None);
            }
        }
        let scope: Scope = e
            .params
            .iter()
            .zip(e.kinds.iter().zip(&step.args))
            .map(|(p, (k, a))| (p.name.clone(), arg(k, *a)))
            .collect();
        let mut guarded = BTreeSet::new();
        let mut unguarded = BTreeSet::new();
        for t in &e.transitions {
            if self.state_index(&t.source) != obj.state {
                continue;
            }
            match &t.guard {
                Some(g) => {
                    guarded.insert(&t.source);
                    if self.eval(obj, &scope, g) != Some(Val::Bool(true)) {
                        continue;
                    }
                }
                None => {
                    unguarded.insert(&t.source);
                }
            }
            let (outcome, next) = self.run(obj, &scope, t, &mut step.results.iter());
            if outcome == Outcome::Ok
                && (!self.rules_hold(&next) || !self.post_holds(obj, &next, &scope, t))
            {
                return (Outcome::RuleBroken, obj.clone(), Some(t.id.clone()));
            }
            let after = if outcome == Outcome::Ok {
                next
            } else {
                obj.clone()
            };
            return (outcome, after, Some(t.id.clone()));
        }
        let refused = !guarded.is_empty() && unguarded.is_empty();
        let o = if refused {
            Outcome::Refused
        } else {
            Outcome::NotAllowed
        };
        (o, obj.clone(), None)
    }

    /// Run one event as its procedure says (`qed_cartridge_api::procedure`),
    /// not as the machine does: the arguments' ranges, the branches in order,
    /// the refused states. Back to back with [`Sim::fire`], this validates the
    /// transformation from the bounded view to procedures.
    pub fn perform(
        &self,
        p: &Procedure,
        obj: &Object,
        step: &Step,
    ) -> (Outcome, Object, Option<String>) {
        let e = &self.class.events[step.event];
        for (a, v) in p.arguments.iter().zip(&step.args) {
            if let Some(r) = &a.range
                && (*v < r.min || *v > r.max)
            {
                return (Outcome::OutOfRange, obj.clone(), None);
            }
        }
        let scope: Scope = e
            .params
            .iter()
            .zip(e.kinds.iter().zip(&step.args))
            .map(|(p, (k, a))| (p.name.clone(), arg(k, *a)))
            .collect();
        for b in &p.branches {
            if self.state_index(&b.source) != obj.state {
                continue;
            }
            if b.guarded
                && b.condition
                    .as_ref()
                    .and_then(|g| self.value(obj, None, &scope, g))
                    != Some(Val::Bool(true))
            {
                continue;
            }
            // What the branch does, as the procedure states it: nothing is
            // read from the model's transition.
            let (outcome, next) = self.execute(obj, &scope, b, &mut step.results.iter());
            let post = b.afterwards.as_ref().is_none_or(|post| {
                self.value(&next, Some(obj), &scope, post) == Some(Val::Bool(true))
            });
            if outcome == Outcome::Ok && (!self.rules_hold(&next) || !post) {
                return (Outcome::RuleBroken, obj.clone(), Some(b.transition.clone()));
            }
            let after = if outcome == Outcome::Ok {
                next
            } else {
                obj.clone()
            };
            return (outcome, after, Some(b.transition.clone()));
        }
        let state = &self.machine().states[obj.state].id;
        let o = if p.refused.contains(state) {
            Outcome::Refused
        } else {
            Outcome::NotAllowed
        };
        (o, obj.clone(), None)
    }

    /// Whether a transition's postcondition (`afterwards …`) holds of the
    /// object after it, reading `the X before the event` from `before`.
    /// The gate proves it; checking it here makes every derived test and
    /// every simulation check it too.
    pub fn post_holds(
        &self,
        before: &Object,
        after: &Object,
        scope: &Scope,
        t: &qed_model::ir::Transition,
    ) -> bool {
        let Some(post) = &t.afterwards else {
            return true;
        };
        let mut scope = scope.clone();
        for v in &self.class.values {
            if let Some(x) = self.index(&v.attr.id).and_then(|i| before.values.get(i)) {
                scope.push((format!("@pre {}", v.attr.id), x.clone()));
            }
        }
        self.eval(after, &scope, post) == Some(Val::Bool(true))
    }

    /// The procedures of this class's events with their lists unrolled
    /// (step 21d), as the hardware target prints them.
    pub fn unrolled(&self) -> Result<Vec<Procedure>, String> {
        let p = procedure::transformed(self.model, targets::c()).map_err(|e| e.to_string())?;
        Ok(rewrite::unrolled(self.model, p)
            .map_err(|e| e.to_string())?
            .machines
            .into_iter()
            .find(|m| m.class == self.class.class.id)
            .map(|m| m.procedures)
            .unwrap_or_default())
    }

    /// Whether a value of procedures holds of an object, with no names in
    /// scope: a rule, as a target prints it.
    pub fn holds(&self, obj: &Object, v: &Value) -> Option<bool> {
        match self.value(obj, None, &Vec::new(), v)? {
            Val::Bool(b) => Some(b),
            _ => None,
        }
    }

    /// The procedures of this class's events, as the transformation
    /// written in qed gives them.
    pub fn procedures(&self) -> Result<Vec<Procedure>, String> {
        Ok(procedure::machine(self.model, targets::c(), &self.class)
            .map_err(|e| e.to_string())?
            .map(|m| m.procedures)
            .unwrap_or_default())
    }

    /// The effects of a transition on a copy of the object.
    /// What a branch of a procedure does: its writes, list updates and
    /// calls, each reading the object as it was before the event.
    fn execute(
        &self,
        obj: &Object,
        scope: &Scope,
        b: &Branch,
        results: &mut std::slice::Iter<'_, Option<i64>>,
    ) -> (Outcome, Object) {
        let mut next = obj.clone();
        let mut outcome = Outcome::Ok;
        for w in &b.writes {
            match (
                self.index(&w.attribute),
                self.value(obj, None, scope, &w.value),
            ) {
                (Some(i), Some(v)) => next.values[i] = v,
                _ => outcome = Outcome::RuleBroken,
            }
        }
        next.state = self.state_index(&b.target);
        for u in &b.updates {
            let Some(i) = self.index(&u.list) else {
                outcome = Outcome::RuleBroken;
                continue;
            };
            let cap = self.class.values[i].capacity.unwrap_or(0) as usize;
            if let Val::List(items) = &mut next.values[i] {
                match &u.value {
                    None => items.clear(),
                    Some(x) => match self.value(obj, None, scope, x) {
                        Some(v) if items.len() < cap => items.push(v),
                        _ => outcome = Outcome::RuleBroken,
                    },
                }
            }
        }
        // Stores of unrolled lists (step 21d): positions first, then the
        // count, which keeps the positions below it.
        for s in &b.stores {
            let when = s
                .when
                .as_ref()
                .map_or(Some(Val::Bool(true)), |w| self.value(obj, None, scope, w));
            let (Some(i), Some(when), Some(v)) = (
                self.index(&s.list),
                when,
                self.value(obj, None, scope, &s.value),
            ) else {
                outcome = Outcome::RuleBroken;
                continue;
            };
            if when != Val::Bool(true) {
                continue;
            }
            let Val::List(items) = &mut next.values[i] else {
                outcome = Outcome::RuleBroken;
                continue;
            };
            match (s.position.and_then(|p| usize::try_from(p).ok()), v) {
                (Some(p), v) if p < items.len() => items[p] = v,
                (Some(p), v) if p == items.len() => items.push(v),
                (None, Val::Int(n)) => match usize::try_from(n) {
                    Ok(n) if n <= items.len() => items.truncate(n),
                    _ => outcome = Outcome::RuleBroken,
                },
                _ => outcome = Outcome::RuleBroken,
            }
        }
        for c in &b.calls {
            let (Some(op), Some(i)) = (self.operation(&c.operation), self.index(&c.attribute))
            else {
                outcome = Outcome::RuleBroken;
                continue;
            };
            let args: Option<Scope> = op
                .params
                .iter()
                .zip(&c.arguments)
                .map(|(p, a)| self.value(obj, None, scope, a).map(|v| (p.name.clone(), v)))
                .collect();
            let result = if op.cases.is_empty() {
                match results.next().copied().flatten() {
                    None if op.refuses => Some(None),
                    None => None,
                    Some(v) => {
                        let in_range = op
                            .result
                            .range
                            .as_ref()
                            .is_none_or(|r| r.min <= v && v <= r.max);
                        in_range.then(|| Some(self.result_val(op, v)))
                    }
                }
            } else {
                args.and_then(|args| self.cases(op, &args))
            };
            match result {
                Some(Some(v)) => next.values[i] = v,
                Some(None) => {
                    if outcome == Outcome::Ok {
                        outcome = Outcome::Refused;
                    }
                }
                None => outcome = Outcome::RuleBroken,
            }
        }
        (outcome, next)
    }

    /// Evaluate a value of a procedure on an object; `before`, in a
    /// postcondition, is the object before the event. `None` when it reads
    /// something the interpreter does not have.
    fn value(
        &self,
        obj: &Object,
        before: Option<&Object>,
        scope: &Scope,
        v: &Value,
    ) -> Option<Val> {
        let int = |v: Val| match v {
            Val::Int(n) => Some(n),
            _ => None,
        };
        let list = |id: &str| match self.index(id).and_then(|i| obj.values.get(i)) {
            Some(Val::List(items)) => Some(items.clone()),
            _ => None,
        };
        let go = |x: &Value| self.value(obj, before, scope, x);
        Some(match v {
            Value::Truth { value } => Val::Bool(*value),
            Value::Constant { value } => Val::Int(*value),
            Value::Literal { literal } => Val::Enum(self.literal(literal)?),
            Value::Field { attribute } => obj.values.get(self.index(attribute)?)?.clone(),
            Value::Earlier { attribute } => before?.values.get(self.index(attribute)?)?.clone(),
            Value::Name { name } => scope.iter().rev().find(|(n, _)| n == name)?.1.clone(),
            Value::Unary { operator, operand } => match (operator, go(operand)?) {
                (Operator::Not, Val::Bool(b)) => Val::Bool(!b),
                (Operator::Neg, Val::Int(n)) => Val::Int(-n),
                _ => return None,
            },
            Value::Binary {
                operator,
                left,
                right,
            } => {
                let l = go(left)?;
                match (operator, &l) {
                    (Operator::And, Val::Bool(false)) => return Some(Val::Bool(false)),
                    (Operator::Or, Val::Bool(true)) => return Some(Val::Bool(true)),
                    _ => {}
                }
                let r = go(right)?;
                match operator {
                    Operator::Add => Val::Int(int(l)? + int(r)?),
                    Operator::Sub => Val::Int(int(l)? - int(r)?),
                    Operator::Mul => Val::Int(int(l)? * int(r)?),
                    Operator::Eq => Val::Bool(l == r),
                    Operator::Ne => Val::Bool(l != r),
                    Operator::Lt => Val::Bool(int(l)? < int(r)?),
                    Operator::Le => Val::Bool(int(l)? <= int(r)?),
                    Operator::Gt => Val::Bool(int(l)? > int(r)?),
                    Operator::Ge => Val::Bool(int(l)? >= int(r)?),
                    Operator::And | Operator::Or => r,
                    Operator::Not | Operator::Neg => return None,
                }
            }
            Value::Count { list: l } => Val::Int(list(l)?.len() as i64),
            Value::Total { list: l } => {
                Val::Int(list(l)?.into_iter().map(int).sum::<Option<i64>>()?)
            }
            Value::Pick {
                list: l,
                largest,
                empty,
            } => Val::Int(extreme(list(l)?, *largest, *empty)?),
            Value::Exists {
                variable,
                list: l,
                condition,
            }
            | Value::ForAll {
                variable,
                list: l,
                condition,
            } => {
                let exists = matches!(v, Value::Exists { .. });
                let mut inner = scope.clone();
                for item in list(l)? {
                    inner.push((variable.clone(), item));
                    let b = self.value(obj, before, &inner, condition)? == Val::Bool(true);
                    inner.pop();
                    if b == exists {
                        return Some(Val::Bool(exists));
                    }
                }
                Val::Bool(!exists)
            }
            // Unrolled lists (step 21d): a position the list does not
            // hold has no value, so a rewrite that reads one unguarded
            // disagrees with the model.
            Value::Element { list: l, position } => {
                list(l)?.get(usize::try_from(*position).ok()?)?.clone()
            }
            Value::Choice {
                condition,
                chosen,
                other,
            } => match go(condition)? {
                Val::Bool(true) => go(chosen)?,
                Val::Bool(false) => go(other)?,
                _ => return None,
            },
            // Quantifiers and sums as loops (step 21d): the captured names
            // are in scope by name already.
            Value::Loop {
                fold: Fold::Sum,
                list: l,
                ..
            } => Val::Int(list(l)?.into_iter().map(int).sum::<Option<i64>>()?),
            Value::Loop {
                fold: fold @ (Fold::Largest | Fold::Smallest),
                list: l,
                start,
                ..
            } => Val::Int(extreme(list(l)?, *fold == Fold::Largest, (*start)?)?),
            Value::Loop {
                fold,
                variable,
                list: l,
                condition,
                ..
            } => {
                let (variable, condition) = (variable.as_ref()?, condition.as_ref()?);
                let any = *fold == Fold::Any;
                let mut inner = scope.clone();
                for item in list(l)? {
                    inner.push((variable.clone(), item));
                    let b = self.value(obj, before, &inner, condition)? == Val::Bool(true);
                    inner.pop();
                    if b == any {
                        return Some(Val::Bool(any));
                    }
                }
                Val::Bool(!any)
            }
            Value::Fraction { .. }
            | Value::Text { .. }
            | Value::Length { .. }
            | Value::Contains { .. } => return None,
        })
    }

    fn run(
        &self,
        obj: &Object,
        scope: &Scope,
        t: &qed_model::ir::Transition,
        results: &mut std::slice::Iter<'_, Option<i64>>,
    ) -> (Outcome, Object) {
        let mut next = obj.clone();
        let mut outcome = Outcome::Ok;
        for a in &t.effect {
            match (self.index(&a.target), self.eval(obj, scope, &a.value)) {
                (Some(i), Some(v)) => next.values[i] = v,
                _ => outcome = Outcome::RuleBroken,
            }
        }
        next.state = self.state_index(&t.target);
        for u in &t.updates {
            let Some(i) = self.index(&u.target) else {
                outcome = Outcome::RuleBroken;
                continue;
            };
            let cap = self.class.values[i].capacity.unwrap_or(0) as usize;
            let value = u.value.as_ref().and_then(|x| self.eval(obj, scope, x));
            if let Val::List(items) = &mut next.values[i] {
                match (u.op.clone(), value) {
                    (ListOp::Clear, _) => items.clear(),
                    (ListOp::Append, Some(v)) if items.len() < cap => items.push(v),
                    _ => outcome = Outcome::RuleBroken,
                }
            }
        }
        for c in &t.calls {
            let (Some(op), Some(i)) = (self.operation(&c.operation), self.index(&c.target)) else {
                outcome = Outcome::RuleBroken;
                continue;
            };
            let args: Option<Scope> = op
                .params
                .iter()
                .zip(&c.args)
                .map(|(p, a)| self.eval(obj, scope, a).map(|v| (p.name.clone(), v)))
                .collect();
            let result = if op.cases.is_empty() {
                // The integrator's function: its result is the test's; one
                // outside its range breaks the contract.
                match results.next().copied().flatten() {
                    None if op.refuses => Some(None),
                    None => None,
                    Some(v) => {
                        let in_range = op
                            .result
                            .range
                            .as_ref()
                            .is_none_or(|r| r.min <= v && v <= r.max);
                        in_range.then(|| Some(self.result_val(op, v)))
                    }
                }
            } else {
                args.and_then(|args| self.cases(op, &args))
            };
            match result {
                Some(Some(v)) => next.values[i] = v,
                Some(None) => {
                    if outcome == Outcome::Ok {
                        outcome = Outcome::Refused;
                    }
                }
                None => outcome = Outcome::RuleBroken,
            }
        }
        (outcome, next)
    }

    /// A library operation's result: the first case whose condition holds;
    /// `Some(None)` when it refuses.
    fn cases(&self, op: &Operation, args: &Scope) -> Option<Option<Val>> {
        let none = Object {
            state: 0,
            values: Vec::new(),
        };
        for case in &op.cases {
            let holds = match &case.condition {
                Some(g) => self.eval(&none, args, g)? == Val::Bool(true),
                None => true,
            };
            if holds {
                return Some(match &case.result {
                    Some(r) => Some(self.eval(&none, args, r)?),
                    None => None,
                });
            }
        }
        Some(None)
    }

    fn result_val(&self, op: &Operation, v: i64) -> Val {
        match &op.result.r#type {
            TypeRef::PrimTypeRef {
                prim: PrimType::Bool,
            } => Val::Bool(v != 0),
            TypeRef::EnumTypeRef { .. } => Val::Enum(v as usize),
            _ => Val::Int(v),
        }
    }

    fn index(&self, attr: &str) -> Option<usize> {
        self.class.values.iter().position(|v| v.attr.id == attr)
    }

    /// Whether every range, list capacity and rule holds.
    pub fn rules_hold(&self, obj: &Object) -> bool {
        for (v, val) in self.class.values.iter().zip(&obj.values) {
            let r = bounded::range(&v.kind);
            let in_range = |x: &Val| match (x, r) {
                (Val::Int(n), Some(r)) => r.min <= *n && *n <= r.max,
                _ => true,
            };
            match val {
                Val::List(items) => {
                    if items.len() as i64 > v.capacity.unwrap_or(0) || !items.iter().all(in_range) {
                        return false;
                    }
                }
                x if !in_range(x) => return false,
                _ => {}
            }
        }
        self.class
            .class
            .invariants
            .iter()
            .all(|inv| self.eval(obj, &Vec::new(), &inv.expr) == Some(Val::Bool(true)))
    }

    /// Evaluate an expression; `None` when it reads something the
    /// interpreter does not have.
    fn eval(&self, obj: &Object, scope: &Scope, e: &Expr) -> Option<Val> {
        let int = |v: Val| match v {
            Val::Int(n) => Some(n),
            _ => None,
        };
        let list = |id: &str| match self.index(id).and_then(|i| obj.values.get(i)) {
            Some(Val::List(items)) => Some(items.clone()),
            _ => None,
        };
        Some(match e {
            Expr::BoolLit { value } => Val::Bool(*value),
            Expr::IntLit { value } => Val::Int(*value),
            Expr::EnumLit { literal } => Val::Enum(self.literal(literal)?),
            Expr::AttrRef { attr } => obj.values.get(self.index(attr)?)?.clone(),
            Expr::ParamRef { name } => scope.iter().rev().find(|(n, _)| n == name)?.1.clone(),
            // In a postcondition: the value bound by `post_holds`.
            Expr::Before { attr } => {
                let key = format!("@pre {attr}");
                scope.iter().rev().find(|(n, _)| *n == key)?.1.clone()
            }
            Expr::Unary { op, operand } => {
                let v = self.eval(obj, scope, operand)?;
                match (op, v) {
                    (UnaryOp::Not, Val::Bool(b)) => Val::Bool(!b),
                    (UnaryOp::Neg, Val::Int(n)) => Val::Int(-n),
                    _ => return None,
                }
            }
            Expr::Binary { op, lhs, rhs } => {
                let l = self.eval(obj, scope, lhs)?;
                // `and` and `or` read their right side only when needed,
                // as C's `&&` and `||` do.
                match (op, &l) {
                    (BinaryOp::And, Val::Bool(false)) => return Some(Val::Bool(false)),
                    (BinaryOp::Or, Val::Bool(true)) => return Some(Val::Bool(true)),
                    _ => {}
                }
                let r = self.eval(obj, scope, rhs)?;
                match op {
                    BinaryOp::Add => Val::Int(int(l)? + int(r)?),
                    BinaryOp::Sub => Val::Int(int(l)? - int(r)?),
                    BinaryOp::Mul => Val::Int(int(l)? * int(r)?),
                    BinaryOp::Eq => Val::Bool(l == r),
                    BinaryOp::Ne => Val::Bool(l != r),
                    BinaryOp::Lt => Val::Bool(int(l)? < int(r)?),
                    BinaryOp::Le => Val::Bool(int(l)? <= int(r)?),
                    BinaryOp::Gt => Val::Bool(int(l)? > int(r)?),
                    BinaryOp::Ge => Val::Bool(int(l)? >= int(r)?),
                    BinaryOp::And | BinaryOp::Or => r,
                }
            }
            Expr::Count { list: l } => Val::Int(list(l)?.len() as i64),
            Expr::Sum { list: l } => Val::Int(list(l)?.into_iter().map(int).sum::<Option<i64>>()?),
            Expr::Extreme {
                list: l,
                extremum,
                empty,
            } => Val::Int(extreme(
                list(l)?,
                *extremum == qed_model::ir::Extremum::Largest,
                *empty,
            )?),
            Expr::Exists { var, list: l, body } | Expr::ForAll { var, list: l, body } => {
                let exists = matches!(e, Expr::Exists { .. });
                let mut inner = scope.clone();
                for item in list(l)? {
                    inner.push((var.clone(), item));
                    let b = self.eval(obj, &inner, body)? == Val::Bool(true);
                    inner.pop();
                    if b == exists {
                        return Some(Val::Bool(exists));
                    }
                }
                Val::Bool(!exists)
            }
            // Only the branch taken is read, as C's `?:` does.
            Expr::Choice {
                condition,
                chosen,
                other,
            } => match self.eval(obj, scope, condition)? {
                Val::Bool(true) => self.eval(obj, scope, chosen)?,
                Val::Bool(false) => self.eval(obj, scope, other)?,
                _ => return None,
            },
            // The harness expands derived values before simulating.
            // Fixed-size objects hold no other objects.
            Expr::DerivedRef { .. }
            | Expr::Member { .. }
            | Expr::Presence { .. }
            | Expr::ElementsOf { .. }
            | Expr::Reachable { .. }
            | Expr::TextTest { .. }
            | Expr::Distinct { .. }
            | Expr::DecimalLit { .. }
            | Expr::StringLit { .. }
            | Expr::Length { .. }
            | Expr::Contains { .. } => return None,
        })
    }

    /// How far an expression is from holding (0 when it holds): the branch
    /// distance of search-based testing, on whole numbers.
    fn distance(&self, obj: &Object, scope: &Scope, e: &Expr) -> i64 {
        const FAR: i64 = 1 << 20;
        let int = |x: &Expr| match self.eval(obj, scope, x) {
            Some(Val::Int(n)) => Some(n),
            _ => None,
        };
        match e {
            Expr::Binary { op, lhs, rhs } => match op {
                BinaryOp::And => self
                    .distance(obj, scope, lhs)
                    .saturating_add(self.distance(obj, scope, rhs)),
                BinaryOp::Or => self
                    .distance(obj, scope, lhs)
                    .min(self.distance(obj, scope, rhs)),
                BinaryOp::Lt | BinaryOp::Le | BinaryOp::Gt | BinaryOp::Ge | BinaryOp::Eq => {
                    let (Some(a), Some(b)) = (int(lhs), int(rhs)) else {
                        return if self.eval(obj, scope, e) == Some(Val::Bool(true)) {
                            0
                        } else {
                            FAR
                        };
                    };
                    match op {
                        BinaryOp::Lt => (a - b + 1).max(0),
                        BinaryOp::Le => (a - b).max(0),
                        BinaryOp::Gt => (b - a + 1).max(0),
                        BinaryOp::Ge => (b - a).max(0),
                        _ => (a - b).abs(),
                    }
                }
                _ => i64::from(self.eval(obj, scope, e) != Some(Val::Bool(true))),
            },
            _ => i64::from(self.eval(obj, scope, e) != Some(Val::Bool(true))),
        }
    }

    /// How far an object is from firing a transition with some step: the
    /// distance of its condition, then whether the state differs.
    fn reach(&self, obj: &Object, t: &qed_model::ir::Transition, steps: &[Step]) -> (i64, bool) {
        let event = self
            .class
            .events
            .iter()
            .position(|e| e.transitions.iter().any(|u| u.id == t.id));
        let d = match (&t.guard, event) {
            (None, _) => 0,
            (Some(g), Some(i)) => steps
                .iter()
                .filter(|s| s.event == i)
                .map(|s| {
                    let e = &self.class.events[i];
                    let scope: Scope = e
                        .params
                        .iter()
                        .zip(e.kinds.iter().zip(&s.args))
                        .map(|(p, (k, a))| (p.name.clone(), arg(k, *a)))
                        .collect();
                    self.distance(obj, &scope, g)
                })
                .min()
                .unwrap_or(0),
            (Some(_), None) => 0,
        };
        (d, self.state_index(&t.source) != obj.state)
    }

    /// The queries of the class, in the order of their functions: name,
    /// the list's attribute name, and the arguments each is called with
    /// after every step (boundary values of its parameters).
    pub fn queries(&self) -> Vec<(String, String, Vec<Vec<i64>>)> {
        self.queries
            .iter()
            .map(|q| {
                let list = self
                    .class
                    .values
                    .iter()
                    .find(|v| v.attr.id == q.list)
                    .map_or(String::new(), |v| v.attr.name.clone());
                let params: Vec<Vec<i64>> = q.kinds.iter().map(|k| self.candidates(k)).collect();
                (q.query.name.clone(), list, combinations(&params, 16))
            })
            .collect()
    }

    /// What a query gives on an object: the elements of its list that meet
    /// its condition, in their order, or the outcome that refuses it.
    pub fn answer(&self, obj: &Object, query: usize, args: &[i64]) -> Result<Vec<Val>, Outcome> {
        let q = &self.queries[query];
        let mut scope: Scope = Vec::new();
        for ((p, k), a) in q.query.params.iter().zip(&q.kinds).zip(args) {
            if let Some(r) = bounded::range(k)
                && !(r.min <= *a && *a <= r.max)
            {
                return Err(Outcome::OutOfRange);
            }
            scope.push((p.name.clone(), arg(k, *a)));
        }
        let i = self
            .class
            .values
            .iter()
            .position(|v| v.attr.id == q.list)
            .expect("the query's list is a value of the class");
        let Val::List(items) = &obj.values[i] else {
            return Ok(Vec::new());
        };
        let element = q.query.element.clone().unwrap_or_default();
        Ok(items
            .iter()
            .filter(|x| match &q.query.condition {
                None => true,
                Some(c) => {
                    let mut sc = scope.clone();
                    sc.push((element.clone(), (*x).clone()));
                    self.eval(obj, &sc, c) == Some(Val::Bool(true))
                }
            })
            .cloned()
            .collect())
    }

    /// The line a test driver prints after an event: the outcome, the
    /// state's index, then every value (a list as `[count v1 v2 ...]`),
    /// then what each query gives for each of its arguments.
    pub fn show(&self, outcome: Outcome, obj: &Object) -> String {
        let mut s = format!("{} {}", outcome_word(outcome), obj.state);
        for v in &obj.values {
            s.push(' ');
            s.push_str(&show_val(v));
        }
        for (k, (_, _, calls)) in self.queries().iter().enumerate() {
            for args in calls {
                s.push_str(" q");
                match self.answer(obj, k, args) {
                    Ok(items) => s.push_str(&show_val(&Val::List(items))),
                    Err(o) => s.push_str(outcome_word(o)),
                }
            }
        }
        s
    }
}

fn collect_ints(e: &Expr, out: &mut Vec<i64>) {
    match e {
        Expr::IntLit { value } => out.push(*value),
        Expr::Unary { op, operand } => {
            if let (UnaryOp::Neg, Expr::IntLit { value }) = (op, &**operand) {
                out.push(-value);
            }
            collect_ints(operand, out);
        }
        Expr::Binary { lhs, rhs, .. } => {
            collect_ints(lhs, out);
            collect_ints(rhs, out);
        }
        Expr::Length { text } => collect_ints(text, out),
        Expr::Contains { text, part } => {
            collect_ints(text, out);
            collect_ints(part, out);
        }
        Expr::Exists { body, .. } | Expr::ForAll { body, .. } => collect_ints(body, out),
        _ => {}
    }
}

fn arg(k: &Kind, a: i64) -> Val {
    match k {
        Kind::IntKind { .. } => Val::Int(a),
        Kind::BoolKind => Val::Bool(a != 0),
        Kind::EnumKind { .. } => Val::Enum(a as usize),
    }
}

fn show_val(v: &Val) -> String {
    match v {
        Val::Int(n) => n.to_string(),
        Val::Bool(b) => u8::from(*b).to_string(),
        Val::Enum(i) => i.to_string(),
        Val::List(items) => {
            let mut s = format!("[{}", items.len());
            for i in items {
                s.push(' ');
                s.push_str(&show_val(i));
            }
            s.push(']');
            s
        }
    }
}

/// Limits of the test derivation.
#[derive(Debug, Clone, Copy)]
pub struct Limits {
    /// Objects explored by the breadth-first search.
    pub states: usize,
    /// Sequences kept from the search.
    pub tests: usize,
    /// Argument combinations tried per event.
    pub combinations: usize,
    /// Objects expanded by the search for each transition not yet fired.
    pub search: usize,
    pub walks: usize,
    pub walk_length: usize,
    pub seed: u64,
}

impl Default for Limits {
    fn default() -> Limits {
        Limits {
            states: 2000,
            tests: 4000,
            combinations: 64,
            search: 20_000,
            walks: 300,
            walk_length: 120,
            seed: 1,
        }
    }
}

/// The derived tests, and the transitions they fire.
pub struct Suite {
    pub tests: Vec<Vec<Step>>,
    pub fired: BTreeSet<String>,
}

/// Argument combinations of an event: every combination when there are
/// few, else each parameter's candidates with the others in the middle.
fn combinations(params: &[Vec<i64>], cap: usize) -> Vec<Vec<i64>> {
    let total: usize = params.iter().map(Vec::len).product();
    if total <= cap {
        let mut out = vec![Vec::new()];
        for p in params {
            out = out
                .into_iter()
                .flat_map(|prefix| {
                    p.iter().map(move |v| {
                        let mut x = prefix.clone();
                        x.push(*v);
                        x
                    })
                })
                .collect();
        }
        return out;
    }
    let mid: Vec<i64> = params.iter().map(|p| p[p.len() / 2]).collect();
    let mut out = Vec::new();
    for (i, p) in params.iter().enumerate() {
        for v in p {
            let mut x = mid.clone();
            x[i] = *v;
            if !out.contains(&x) {
                out.push(x);
            }
        }
    }
    out
}

/// An object ranked by how far it is from firing a transition: the
/// condition's distance, whether the state differs, the test's length.
type Ranked = ((i64, bool, usize), Object);

/// Derive tests from the model: a breadth-first search, then random walks.
pub fn suite(sim: &Sim<'_>, limits: Limits) -> Suite {
    let events = sim.events();
    let steps: Vec<Step> = events
        .iter()
        .enumerate()
        .flat_map(|(i, (_, params))| {
            let slots = sim.result_slots(i);
            let n = params.len();
            let all: Vec<Vec<i64>> = params
                .iter()
                .cloned()
                .chain(slots.iter().map(|s| (0..s.len() as i64).collect()))
                .collect();
            combinations(&all, limits.combinations)
                .into_iter()
                .map(move |x| Step {
                    event: i,
                    args: x[..n].to_vec(),
                    results: x[n..]
                        .iter()
                        .zip(&slots)
                        .map(|(k, s)| s[*k as usize])
                        .collect(),
                })
                .collect::<Vec<_>>()
        })
        .collect();
    let (_, start) = sim.init();
    let mut tests = Vec::new();
    let mut fired = BTreeSet::new();
    let mut seen_keys = BTreeSet::new();
    let mut visited: BTreeMap<Object, Vec<Step>> = BTreeMap::from([(start.clone(), Vec::new())]);
    let mut queue = VecDeque::from([(start, Vec::<Step>::new())]);
    while let Some((obj, path)) = queue.pop_front() {
        for (k, step) in steps.iter().enumerate() {
            let (outcome, next, t) = sim.fire(&obj, step);
            if let Some(t) = &t
                && outcome == Outcome::Ok
            {
                fired.insert(t.clone());
            }
            let key = (obj.state, k, outcome_word(outcome), t);
            let mut seq = path.clone();
            seq.push(step.clone());
            if tests.len() < limits.tests && seen_keys.insert(key) {
                tests.push(seq.clone());
            }
            if visited.len() < limits.states && !visited.contains_key(&next) {
                visited.insert(next.clone(), seq.clone());
                queue.push_back((next, seq));
            }
        }
    }
    // A transition the search did not fire: a best-first search from every
    // object found so far, on how far each is from firing it (the branch
    // distance of its condition, then its source state), e.g. the
    // tenth alarm, many events deep.
    for t in &sim.machine().transitions {
        if fired.contains(&t.id) {
            continue;
        }
        let mut frontier: BinaryHeap<Reverse<Ranked>> = visited
            .iter()
            .map(|(o, p)| {
                let (d, s) = sim.reach(o, t, &steps);
                Reverse(((d, s, p.len()), o.clone()))
            })
            .collect();
        let mut seen: BTreeMap<Object, Vec<Step>> = visited.clone();
        let mut budget = limits.search;
        'search: while let Some(Reverse((_, obj))) = frontier.pop() {
            if budget == 0 {
                break;
            }
            budget -= 1;
            let path = seen[&obj].clone();
            for step in &steps {
                let (outcome, next, id) = sim.fire(&obj, step);
                let mut seq = path.clone();
                seq.push(step.clone());
                if outcome == Outcome::Ok && id.as_deref() == Some(t.id.as_str()) {
                    fired.insert(t.id.clone());
                    tests.push(seq);
                    break 'search;
                }
                if let std::collections::btree_map::Entry::Vacant(v) = seen.entry(next.clone()) {
                    let (d, s) = sim.reach(&next, t, &steps);
                    frontier.push(Reverse(((d, s, seq.len()), next)));
                    v.insert(seq);
                }
            }
        }
    }
    // Random walks (xorshift, from the seed): long sequences the search
    // does not reach within its limits.
    let mut x = limits.seed.max(1);
    let mut next_random = |n: usize| {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        (x % n as u64) as usize
    };
    let mut by_event: Vec<(usize, usize)> = Vec::new();
    for (k, s) in steps.iter().enumerate() {
        match by_event.last_mut() {
            Some((start, n)) if steps[*start].event == s.event => *n += 1,
            _ => by_event.push((k, 1)),
        }
    }
    if !steps.is_empty() {
        for _ in 0..limits.walks {
            let (_, mut obj) = sim.init();
            let mut seq = Vec::new();
            for _ in 0..limits.walk_length {
                // The event first, then its arguments: events with many
                // argument combinations do not crowd out the others.
                let event = by_event[next_random(by_event.len())];
                let step = steps[event.0 + next_random(event.1)].clone();
                let (outcome, after, t) = sim.fire(&obj, &step);
                if let Some(t) = t
                    && outcome == Outcome::Ok
                {
                    fired.insert(t);
                }
                obj = after;
                seq.push(step);
            }
            tests.push(seq);
        }
    }
    Suite { tests, fired }
}

/// The driver input of a test (`init`, then one line per event, named as
/// in `names`) and the lines the model expects.
pub fn script(sim: &Sim<'_>, names: &[String], test: &[Step]) -> (String, Vec<String>) {
    let (o, mut obj) = sim.init();
    let mut input = String::from("init\n");
    let mut expected = vec![sim.show(o, &obj)];
    for step in test {
        input.push_str(&names[step.event]);
        for a in &step.args {
            input.push_str(&format!(" {a}"));
        }
        if !step.results.is_empty() {
            input.push_str(" |");
            for r in &step.results {
                match r {
                    Some(v) => input.push_str(&format!(" {v}")),
                    None => input.push_str(" refuse"),
                }
            }
        }
        input.push('\n');
        let (o, after, _) = sim.fire(&obj, step);
        expected.push(sim.show(o, &after));
        obj = after;
    }
    (input, expected)
}

/// The largest (or smallest) of a list of integers, `empty` when it has
/// none: the model's meaning of `the largest of the readings`.
fn extreme(values: Vec<Val>, largest: bool, empty: i64) -> Option<i64> {
    let ints = values
        .into_iter()
        .map(|v| match v {
            Val::Int(i) => Some(i),
            _ => None,
        })
        .collect::<Option<Vec<i64>>>()?;
    Some(if largest {
        ints.into_iter().max().unwrap_or(empty)
    } else {
        ints.into_iter().min().unwrap_or(empty)
    })
}
