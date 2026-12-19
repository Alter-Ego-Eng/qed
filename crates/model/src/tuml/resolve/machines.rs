//! State machines: states, transitions, guards, effects and calls.

use super::*;

impl Resolver {
    pub(super) fn statemachine(
        &self,
        model: &Model,
        class: usize,
        name: &Ident,
        states: &[syntax::StateDecl],
        transitions: &[syntax::TransitionDecl],
    ) -> Option<StateMachine> {
        let class_name = &model.classes[class].name;
        let sm_id = format!("{class_name}.{}", name.text);
        let mut out_states = Vec::new();
        let mut initial = None;
        for s in states {
            if out_states.iter().any(|o: &State| o.name == s.name.text) {
                self.note(Error::at(
                    s.name.pos,
                    format!("state {} is listed twice", s.name.text),
                ));
                continue;
            }
            let id = format!("{sm_id}.{}", s.name.text);
            if s.initial {
                if initial.is_some() {
                    self.note(Error::at(s.name.pos, "only one state can be initial"));
                } else {
                    initial = Some(id.clone());
                }
            }
            out_states.push(State {
                id,
                name: s.name.text.clone(),
                r#final: s.is_final,
                description: s.description.clone(),
                synonyms: s.synonyms.iter().map(|i| i.text.clone()).collect(),
            });
        }
        if initial.is_none() {
            self.note(Error::at(name.pos, "mark one state as (initial)"));
        }
        let state_id = |s: &Ident| -> Result<String, Error> {
            // A state by its name, or by another name (step 37a).
            if let Some(o) = out_states
                .iter()
                .find(|o| o.name == s.text)
                .or_else(|| out_states.iter().find(|o| o.synonyms.contains(&s.text)))
            {
                Ok(format!("{sm_id}.{}", o.name))
            } else {
                Err(Error::at(s.pos, format!("unknown state {}", s.text))
                    .about(&s.text, out_states.iter().map(|o| o.name.clone())))
            }
        };
        let mut out_transitions: Vec<Transition> = Vec::new();
        for t in transitions {
            if let Some(tr) = self.transition(model, class, &sm_id, t, &state_id) {
                if out_transitions.iter().any(|o| o.id == tr.id) {
                    self.note(Error::at(t.pos, "this transition is declared twice"));
                    continue;
                }
                out_transitions.push(tr);
            }
        }
        Some(StateMachine {
            id: sm_id,
            name: name.text.clone(),
            initial: initial?,
            states: out_states,
            transitions: out_transitions,
            description: None,
        })
    }

    /// One transition; every problem in it is noted (it is then skipped).
    pub(super) fn transition(
        &self,
        model: &Model,
        class: usize,
        sm_id: &str,
        t: &syntax::TransitionDecl,
        state_id: &dyn Fn(&Ident) -> Result<String, Error>,
    ) -> Option<Transition> {
        let class_name = &model.classes[class].name;
        let before = self.errors.borrow().len();
        let source = self.ok(state_id(&t.source));
        let target = self.ok(state_id(&t.target));
        let event = self.ok(self.name(&t.event));
        if t.after.is_none() && event.as_deref() == Some(super::super::names::TICK) {
            self.note(Error::at(
                t.event.pos,
                "\"time passes\" is the event of timed transitions (\"after 30 seconds, …\"): give this event another name",
            ));
        }
        if t.after.is_some()
            && self
                .find_attr(model, Some(class), crate::time::COUNTER)
                .is_some()
        {
            self.note(Error::at(
                t.event.pos,
                "a class with timed transitions keeps its time in the state in \"time in state\": rename that attribute",
            ));
        }
        let mut params = Vec::new();
        for decl in &t.params {
            let p = &decl.name;
            let Some(pname) = self.ok(self.name(p)) else {
                continue;
            };
            if params.iter().any(|q: &Parameter| q.name == pname) {
                self.note(Error::at(p.pos, "parameter declared twice"));
                continue;
            }
            if self.find_attr(model, Some(class), &pname).is_some() {
                self.note(Error::at(
                    p.pos,
                    format!(
                        "parameter \"{}\" has the same name as an attribute",
                        p.words.join(" ")
                    ),
                ));
                continue;
            }
            if let Some(q) = self.ok(self.param(decl)) {
                params.push(q);
            }
        }
        let scope = Scope {
            model,
            class: Some(class),
            params: &params,
            post: false,
            bound: None,
        };
        let guard = self.ok(t.guard.as_ref().map(|g| self.expr(&scope, g)).transpose());
        let post_scope = Scope {
            post: true,
            bound: scope.bound.clone(),
            ..scope
        };
        let afterwards = self.ok(t
            .afterwards
            .as_ref()
            .map(|g| self.expr(&post_scope, g))
            .transpose());
        let mut effect = Vec::new();
        for (target, value) in &t.effects {
            let attr = self.name(target).and_then(|tname| {
                self.find_attr(model, Some(class), &tname).ok_or_else(|| {
                    self.missing_attr(
                        model,
                        Some(class),
                        &tname,
                        Error::at(
                            target.pos,
                            format!(
                                "{class_name} has no attribute \"{}\"",
                                target.words.join(" ")
                            ),
                        )
                        .about(
                            target.words.join(" "),
                            self.attr_names(model, Some(class), false),
                        ),
                    )
                })
            });
            let attr = self.ok(attr);
            let value = self.ok(self.expr(&scope, value));
            if let (Some(attr), Some(value)) = (attr, value) {
                effect.push(Assignment {
                    target: attr.id.clone(),
                    value,
                });
            }
        }
        let mut updates = Vec::new();
        for (target, value) in &t.updates {
            let attr = self.ok(self.list_attr(&scope, target));
            let value = self.ok(value.as_ref().map(|v| self.expr(&scope, v)).transpose());
            if let (Some(attr), Some(value)) = (attr, value) {
                updates.push(ListUpdate {
                    target: attr.id.clone(),
                    op: if value.is_some() {
                        ListOp::Append
                    } else {
                        ListOp::Clear
                    },
                    value,
                });
            }
        }
        let mut calls = Vec::new();
        for c in &t.calls {
            let attr = self.name(&c.target).and_then(|tname| {
                self.find_attr(model, Some(class), &tname).ok_or_else(|| {
                    self.missing_attr(
                        model,
                        Some(class),
                        &tname,
                        Error::at(
                            c.target.pos,
                            format!(
                                "{class_name} has no attribute \"{}\"",
                                c.target.words.join(" ")
                            ),
                        )
                        .about(
                            c.target.words.join(" "),
                            self.attr_names(model, Some(class), false),
                        ),
                    )
                })
            });
            let attr = self.ok(attr);
            let op = self.name(&c.operation).and_then(|oname| {
                model
                    .operations
                    .iter()
                    .find(|o| o.id == oname)
                    .ok_or_else(|| {
                        Error::at(
                            c.operation.pos,
                            format!("there is no operation \"{}\"", c.operation.words.join(" ")),
                        )
                        .about(
                            c.operation.words.join(" "),
                            model.operations.iter().map(|o| words(&o.name)),
                        )
                    })
            });
            let op = self.ok(op);
            let args: Vec<Option<Expr>> = c
                .args
                .iter()
                .map(|a| self.ok(self.expr(&scope, a)))
                .collect();
            if let (Some(attr), Some(op)) = (attr, op)
                && args.iter().all(Option::is_some)
            {
                calls.push(Call {
                    target: attr.id.clone(),
                    operation: op.id.clone(),
                    args: args.into_iter().flatten().collect(),
                    refuse: c.refuse,
                });
            }
        }
        if self.errors.borrow().len() > before {
            return None;
        }
        let (source, target, event, guard, afterwards) =
            (source?, target?, event?, guard?, afterwards?);
        Some(Transition {
            id: transition_id(sm_id, &t.source.text, &t.target.text, &event, t.after),
            after: t.after,
            source,
            target,
            event: Event {
                name: event,
                params: params.clone(),
            },
            guard,
            effect,
            updates,
            calls,
            afterwards,
            description: t.description.clone(),
        })
    }

    /// A reference to an attribute that does not resolve: a follow-on
    /// problem when the attribute (in the class or a superclass) was skipped.
    pub(super) fn missing_attr(
        &self,
        model: &Model,
        class: Option<usize>,
        name: &str,
        e: Error,
    ) -> Error {
        // Looked up as an attribute only where values are set or listed.
        if self.find_derived(model, class, name).is_some() {
            return Error::at(
                e.pos,
                format!(
                    "the {} is a derived value: it is computed from the others, never set",
                    words(name)
                ),
            );
        }
        // An end of an association skipped for its own problem (step 28d).
        let any = format!("*.{name}");
        if class.is_some() && self.failed.borrow().contains(&any) {
            return self.missing(&any, e);
        }
        let mut cur = class;
        while let Some(i) = cur {
            let c = &model.classes[i];
            let key = format!("{}.{name}", c.name);
            if self.failed.borrow().contains(&key) {
                return self.missing(&key, e);
            }
            if self.derived.contains(&key) {
                return Error::at(
                    e.pos,
                    format!(
                        "the {} is a derived value written later: write each derived value before the ones that use it; none may use itself",
                        words(name)
                    ),
                );
            }
            cur = c
                .superclass
                .as_ref()
                .and_then(|s| self.classes.get(s).copied());
        }
        e
    }
}
