//! Declarations: classes and their members, types, aliases, variables and CommonJS exports.

use super::*;

impl<'a> Scan<'a> {
    /// `class Name<T> extends A implements B { … }`.
    pub(super) fn class(
        &mut self,
        k: usize,
        s: usize,
        to: usize,
        owner: usize,
        doc: &str,
        default: bool,
    ) -> Option<usize> {
        let (n, mut j) = match self
            .name_at(k + 1)
            .filter(|n| !matches!(*n, "extends" | "implements"))
        {
            Some(n) => (n.to_string(), k + 2),
            None if default => ("default".to_string(), k + 1),
            None => return None,
        };
        let open = (j..to).find(|&i| self.op(i, '{'))?;
        let end = close(self.toks, open);
        let mut c = self.concept(self.child(owner, &n), Kind::Class, s, end, owner, doc);
        c.signature = format!("class {n}");
        let mut collecting = false;
        while j < open {
            if self.op(j, '<') {
                j = self.angles(j, open) + 1;
                continue;
            }
            match self.name_at(j) {
                Some("extends" | "implements") => collecting = true,
                Some(_) if collecting => {
                    let (b, next) = self.dotted(j);
                    c.bases.push(b);
                    j = next;
                    continue;
                }
                _ => {}
            }
            j += 1;
        }
        self.push(c);
        let i = self.out.len() - 1;
        self.members(open + 1, end, i);
        Some(end + 1)
    }

    /// The members of a class body.
    pub(super) fn members(&mut self, from: usize, to: usize, owner: usize) {
        let mut k = from;
        let mut doc = String::new();
        let mut start = None;
        while k < to {
            if let T::Doc(d) = &self.toks[k].t {
                doc = first_paragraph(d);
                k += 1;
                continue;
            }
            if self.op(k, '@') {
                start.get_or_insert(k);
                k += 2;
                if self.op(k, '(') {
                    k = close(self.toks, k) + 1;
                }
                continue;
            }
            if self.op(k, ';') || self.op(k, ',') {
                k += 1;
                continue;
            }
            if self.op(k, '{') {
                k = close(self.toks, k) + 1; // a static block
                continue;
            }
            let w = self.name_at(k);
            let is_modifier = w
                .is_some_and(|w| MODIFIERS.contains(&w) || matches!(w, "get" | "set"))
                && (self.name_at(k + 1).is_some() || self.op(k + 1, '#') || self.op(k + 1, '['));
            if is_modifier || self.op(k, '#') || self.op(k, '*') {
                start.get_or_insert(k);
                k += 1;
                continue;
            }
            let s = start.take().unwrap_or(k);
            let Some(n) = w else {
                // A computed name `[Symbol.iterator]`: skip the member.
                k = self.member_end(k, to) + 1;
                continue;
            };
            let mut j = k + 1;
            if self.op(j, '?') || self.op(j, '!') {
                j += 1;
            }
            if self.op(j, '(') || self.op(j, '<') {
                let body = self.after_params(j, to);
                let end = match body {
                    Some(b) if self.op(b, '{') => close(self.toks, b),
                    Some(b) => b,
                    None => self.member_end(j, to),
                };
                let mut c = self.concept(self.child(owner, n), Kind::Method, s, end, owner, &doc);
                c.signature = format!("{n}(…)");
                c.self_name = Some("this".into());
                c.uses = self.names(j, end + 1);
                self.push(c);
                k = end + 1;
            } else {
                // A property: `name: T = value;`, `name = () => {…}`.
                let end = self.member_end(j, to);
                let arrow = (j..end).any(|i| self.op(i, '=') && self.op(i + 1, '>'));
                let kind = if arrow { Kind::Method } else { Kind::Attribute };
                let mut c = self.concept(self.child(owner, n), kind, s, end, owner, &doc);
                c.self_name = Some("this".into());
                c.uses = self.names(j, end + 1);
                self.push(c);
                k = end + 1;
            }
            doc.clear();
        }
    }

    /// The last token of a class member from `k`: `;`, or the line's end
    /// when the next member starts on a new line (no semicolons).
    pub(super) fn member_end(&self, k: usize, to: usize) -> usize {
        let mut j = k;
        while j < to {
            match self.toks[j].t {
                T::Op('(') | T::Op('[') => j = close(self.toks, j),
                T::Op('{') => {
                    j = close(self.toks, j);
                    if self.line(j + 1) > self.line(j) && !self.continues(j + 1) {
                        return j;
                    }
                }
                T::Op('<') => j = self.angles(j, to),
                T::Op(';') => return j,
                _ => {
                    if j + 1 < to
                        && self.line(j + 1) > self.line(j)
                        && !self.continues(j)
                        && !self.continues(j + 1)
                    {
                        return j;
                    }
                }
            }
            j += 1;
        }
        to.saturating_sub(1)
    }

    /// Whether the expression goes on across the line break at token `j`.
    pub(super) fn continues(&self, j: usize) -> bool {
        matches!(
            self.toks.get(j).map(|t| &t.t),
            Some(T::Op(
                '=' | '+' | '-' | '*' | '/' | '|' | '&' | '?' | ':' | ',' | '.' | '(' | '<' | '>'
            ))
        )
    }

    /// `interface`, `enum`, `namespace` and `declare module '…'`.
    pub(super) fn type_decl(
        &mut self,
        k: usize,
        s: usize,
        to: usize,
        owner: usize,
        doc: &str,
    ) -> Option<usize> {
        let kw = self.name_at(k)?;
        let n = self
            .name_at(k + 1)
            .map(String::from)
            .or_else(|| self.lit(k + 1).map(ident))?;
        let open = (k + 2..to).find(|&i| self.op(i, '{') || self.op(i, ';'))?;
        if !self.op(open, '{') {
            return Some(open + 1);
        }
        let end = close(self.toks, open);
        let kind = if matches!(kw, "namespace" | "module") {
            Kind::Module
        } else {
            Kind::Class
        };
        let mut c = self.concept(self.child(owner, &n), kind, s, end, owner, doc);
        c.signature = format!("{kw} {n}");
        let mut j = k + 2;
        let mut collecting = false;
        while j < open {
            if self.op(j, '<') {
                j = self.angles(j, open) + 1;
                continue;
            }
            match self.name_at(j) {
                Some("extends") => collecting = true,
                Some(_) if collecting => {
                    let (b, next) = self.dotted(j);
                    c.bases.push(b);
                    j = next;
                    continue;
                }
                _ => {}
            }
            j += 1;
        }
        c.uses = self.names(open + 1, end);
        self.push(c);
        let i = self.out.len() - 1;
        match kw {
            "namespace" | "module" => self.body(open + 1, end, i),
            "enum" => {
                let mut j = open + 1;
                while j < end {
                    if let Some(m) = self
                        .name_at(j)
                        .filter(|_| self.op(j - 1, '{') || self.op(j - 1, ','))
                    {
                        let mc = self.concept(self.child(i, m), Kind::Attribute, j, j, i, "");
                        self.push(mc);
                    }
                    if self.op(j, '(') || self.op(j, '{') || self.op(j, '[') {
                        j = close(self.toks, j);
                    }
                    j += 1;
                }
            }
            _ => {}
        }
        Some(end + 1)
    }

    /// `type Name<T> = …;`
    pub(super) fn alias(
        &mut self,
        k: usize,
        s: usize,
        to: usize,
        owner: usize,
        doc: &str,
    ) -> Option<usize> {
        let n = self.name_at(k + 1)?;
        let end = self.statement_end(k, to);
        let mut c = self.concept(self.child(owner, n), Kind::Class, s, end, owner, doc);
        c.signature = format!("type {n}");
        c.uses = self.names(k + 2, end);
        self.push(c);
        Some(end + 1)
    }

    /// `const name = …`: a function when the value is one, an attribute
    /// otherwise. Destructuring binds nothing.
    pub(super) fn variable(
        &mut self,
        k: usize,
        s: usize,
        to: usize,
        owner: usize,
        doc: &str,
    ) -> Option<usize> {
        let n = self.name_at(k + 1)?;
        let end = self.statement_end(k, to);
        let mut j = k + 2;
        while j < end && !self.op(j, '=') {
            match self.toks[j].t {
                T::Op('<') => j = self.angles(j, end),
                T::Op('(' | '[' | '{') => j = close(self.toks, j),
                _ => {}
            }
            j += 1;
        }
        if j >= end {
            // `let x;` or `let x: T;`: no value.
            let c = self.concept(self.child(owner, n), Kind::Attribute, s, end, owner, doc);
            self.push(c);
            return Some(end + 1);
        }
        let v = j + 1;
        if (v..end).any(|i| self.name_at(i) == Some("require") && self.op(i + 1, '(')) {
            return Some(end + 1); // an import (`read_imports`)
        }
        let v = if self.name_at(v) == Some("async") {
            v + 1
        } else {
            v
        };
        let function = self.name_at(v) == Some("function")
            || (self.op(v, '(') && {
                let c = close(self.toks, v);
                self.op(c + 1, '=') && self.op(c + 2, '>')
                    || (self.op(c + 1, ':')
                        && (c + 1..end).any(|i| self.op(i, '=') && self.op(i + 1, '>')))
            })
            || (self.name_at(v).is_some() && self.op(v + 1, '=') && self.op(v + 2, '>'));
        let kind = if function {
            Kind::Function
        } else {
            Kind::Attribute
        };
        let mut c = self.concept(self.child(owner, n), kind, s, end, owner, doc);
        if function {
            c.signature = format!("function {n}(…)");
        }
        c.uses = self.names(k + 2, end + 1);
        self.push(c);
        // A class expression or an object literal of functions is read
        // through: its members belong to the variable.
        Some(end + 1)
    }

    /// `exports.name = …`, `module.exports.name = …`, `module.exports = …`.
    pub(super) fn commonjs(
        &mut self,
        k: usize,
        s: usize,
        to: usize,
        owner: usize,
        doc: &str,
    ) -> Option<usize> {
        let mut j = k;
        if self.name_at(j) == Some("module") {
            if self.name_at(j + 2) != Some("exports") {
                return None;
            }
            j += 2;
        } else if self.name_at(j) != Some("exports") {
            return None;
        }
        let end = self.statement_end(k, to);
        let n = if self.op(j + 1, '.') && self.op(j + 3, '=') {
            self.name_at(j + 2)?.to_string()
        } else if self.op(j + 1, '=') {
            // `module.exports = name;` binds the default export.
            if let Some(v) = self
                .name_at(j + 2)
                .filter(|_| self.op(j + 3, ';') || j + 3 > end)
            {
                let id = format!("{}.{v}", self.module);
                self.imports.push(("default".into(), id));
                return Some(end + 1);
            }
            "default".to_string()
        } else {
            return None;
        };
        let v = self
            .toks
            .iter()
            .skip(j)
            .position(|t| t.t == T::Op('='))
            .map_or(end, |p| j + p + 1);
        let function = self.name_at(v) == Some("function")
            || (self.op(v, '(') && self.op(close(self.toks, v) + 1, '='));
        let kind = if function {
            Kind::Function
        } else {
            Kind::Attribute
        };
        let mut c = self.concept(self.child(owner, &n), kind, s, end, owner, doc);
        c.uses = self.names(v, end + 1);
        self.push(c);
        Some(end + 1)
    }
}
