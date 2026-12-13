//! Declarations: functions and their names, qualifiers and ends, and classes.

use super::*;

impl Scanner<'_> {
    /// A class, a function, or a variable, from `k`.
    pub(super) fn declaration(
        &mut self,
        k: usize,
        to: usize,
        owner: usize,
        access: Option<bool>,
    ) -> usize {
        let public = access.unwrap_or(true);
        let in_class = access.is_some();
        // Find the shape: the first top-level `(`, a type keyword, the end.
        let mut j = k;
        let mut paren: Option<usize> = None;
        let mut type_kw: Option<usize> = None;
        while j < to {
            match &self.toks[j].t {
                T::Op(';') => break,
                T::Op('{') => break,
                T::Op('=')
                    if paren.is_none()
                        && type_kw.is_none()
                        && !self.toks[k..j].iter().any(|t| name(t) == Some("operator")) =>
                {
                    // A variable with an initialiser (or `= default`): to its `;`.
                    break;
                }
                T::Op('<')
                    if j > k && matches!(self.toks[j - 1].t, T::Name(_)) && paren.is_none() =>
                {
                    let after = self.skip_angles(j, to);
                    if after <= j + 1 || after >= to {
                        j += 1;
                    } else {
                        j = after;
                    }
                    continue;
                }
                T::Op('(') if paren.is_none() => {
                    paren = Some(j);
                    j = close(self.toks, j);
                }
                T::Op('(' | '[') => j = close(self.toks, j),
                T::Name(n)
                    if type_kw.is_none()
                        && paren.is_none()
                        && matches!(n.as_str(), "class" | "struct" | "union" | "enum") =>
                {
                    type_kw = Some(j);
                }
                T::Hash => return j,
                _ => {}
            }
            j += 1;
        }
        if j >= to {
            return to;
        }
        // A type with a body: `class X final : public B {`.
        if let (Some(t), true) = (type_kw, self.op(j, '{') && paren.is_none()) {
            return self.class(k, t, j, owner, public);
        }
        // A function: `… name ( … ) [const] [noexcept] [-> T] [: inits] {` or `;`.
        if let Some(p) = paren {
            if let Some((qual, n)) = self.function_name(k, p, in_class) {
                let pc = close(self.toks, p);
                let (body, end) = self.function_end(pc, to);
                let sig_end = body.unwrap_or(end);
                let mut sig = render(&self.toks[k..sig_end]);
                if body.is_none() {
                    sig.push(';');
                }
                let is_static = self.toks[k..p].iter().any(|t| name(t) == Some("static"));
                let mut cur = owner;
                for q in &qual {
                    cur = self.child(cur, q, Kind::Class, k);
                }
                let kind = if in_class || !qual.is_empty() {
                    Kind::Method
                } else {
                    Kind::Function
                };
                let i = self.push(
                    cur,
                    &n,
                    kind,
                    k,
                    end,
                    sig,
                    public && !(is_static && !in_class),
                );
                let uses = self.paths(k, end);
                self.out[i]
                    .uses
                    .extend(uses.into_iter().filter(|u| *u != n));
                return end + 1;
            }
        }
        // A variable or member: the last name before `=`, `{`, `[` or `;`.
        let end = if self.op(j, '{') {
            let c = close(self.toks, j);
            self.statement_end(c, to)
        } else {
            self.statement_end(j, to)
        };
        let stop = (k..end)
            .find(|&x| matches!(self.toks[x].t, T::Op('=' | '{' | '[' | '(')))
            .unwrap_or(end);
        let words: Vec<&str> = self.toks[k..stop].iter().filter_map(name).collect();
        if let Some(n) = words.last().map(|s| s.to_string()) {
            if words.len() > 1 && !KEYWORDS.contains(&n.as_str()) {
                let sig = render(&self.toks[k..stop]);
                let i = self.push(owner, &n, Kind::Attribute, k, end, sig, public);
                let uses = self.paths(k, end);
                self.out[i]
                    .uses
                    .extend(uses.into_iter().filter(|u| *u != n));
            }
        }
        end + 1
    }

    /// The qualifiers and name of the function whose parameters open at `p`:
    /// `ns::Class::name`, `~Class`, `operator==`.
    pub(super) fn function_name(
        &self,
        k: usize,
        p: usize,
        in_class: bool,
    ) -> Option<(Vec<String>, String)> {
        // `operator…(`: the name is `operator` and the symbols after it.
        if let Some(o) = (k..p).rev().find(|&x| self.name_at(x) == Some("operator")) {
            let mut n = String::from("operator");
            for t in &self.toks[o + 1..p] {
                match &t.t {
                    T::Op(c) => n.push(*c),
                    T::Name(w) => {
                        n.push(' ');
                        n.push_str(w);
                    }
                    _ => {}
                }
            }
            return Some((self.qualifiers(o), n));
        }
        let mut x = p.checked_sub(1)?;
        // `name<T>(` in a specialisation.
        if self.op(x, '>') {
            let mut depth = 0;
            while x > k {
                match self.toks[x].t {
                    T::Op('>') => depth += 1,
                    T::Op('<') => {
                        depth -= 1;
                        if depth == 0 {
                            break;
                        }
                    }
                    _ => {}
                }
                x -= 1;
            }
            x = x.checked_sub(1)?;
        }
        let n = self.name_at(x)?;
        if KEYWORDS.contains(&n) || x < k {
            return None;
        }
        let n = if x > k && self.op(x - 1, '~') {
            format!("~{n}")
        } else {
            n.to_string()
        };
        let start = if n.starts_with('~') { x - 1 } else { x };
        // A macro call at the top (`FMT_BEGIN_NAMESPACE`, `Q_OBJECT(…)`) is not a function:
        // a function has a type before its name, or a qualifier, or is a constructor.
        let quals = self.qualifiers(start);
        if start == k
            && quals.is_empty()
            && !in_class
            && !n.starts_with('~')
            && !self.op(close(self.toks, p) + 1, '{')
        {
            return None;
        }
        Some((quals, n))
    }

    /// `a::b::` before token `x`.
    pub(super) fn qualifiers(&self, x: usize) -> Vec<String> {
        let mut q = Vec::new();
        let mut y = x;
        while y >= 3 && self.op(y - 1, ':') && self.op(y - 2, ':') {
            let mut z = y - 3;
            if self.op(z, '>') {
                // `Class<T>::`
                let mut depth = 0;
                while z > 0 {
                    match self.toks[z].t {
                        T::Op('>') => depth += 1,
                        T::Op('<') => {
                            depth -= 1;
                            if depth == 0 {
                                break;
                            }
                        }
                        _ => {}
                    }
                    z -= 1;
                }
                z = z.saturating_sub(1);
            }
            match self.name_at(z) {
                Some(n) => q.push(n.to_string()),
                None => break,
            }
            y = z;
        }
        q.reverse();
        // `A::A::f` is `A::f` (the class's own name inside it).
        q.dedup();
        q
    }

    /// After a function's `)`: its body (`{`) and last token.
    pub(super) fn function_end(&self, pc: usize, to: usize) -> (Option<usize>, usize) {
        let mut j = pc + 1;
        let mut inits = false;
        while j < to {
            match &self.toks[j].t {
                T::Op(';') => return (None, j),
                T::Op('=') if !inits => {
                    return (None, self.statement_end(j, to)); // `= default;`, `= 0;`
                }
                T::Op(':') if !self.op(j + 1, ':') && !self.op(j.wrapping_sub(1), ':') => {
                    inits = true
                }
                T::Op('(' | '[') => j = close(self.toks, j),
                T::Op('<') => {
                    j = self.skip_angles(j, to);
                    continue;
                }
                T::Op('{') => {
                    // In an initialiser list, `member{…}` initialises.
                    let init =
                        inits && j > 0 && matches!(self.toks[j - 1].t, T::Name(_) | T::Op('>'));
                    let c = close(self.toks, j);
                    if !init {
                        return (Some(j), c);
                    }
                    j = c;
                }
                T::Hash => return (None, j.saturating_sub(1)),
                _ => {}
            }
            j += 1;
        }
        (None, to.saturating_sub(1))
    }

    pub(super) fn class(
        &mut self,
        k: usize,
        t: usize,
        open: usize,
        owner: usize,
        public: bool,
    ) -> usize {
        let kw = self.name_at(t).unwrap_or("class").to_string();
        let end = close(self.toks, open);
        // The name: the first name after the keyword (and `class` of `enum class`)
        // that is not an attribute macro, before `:` or `{`.
        let mut x = t + 1;
        if kw == "enum" && matches!(self.name_at(x), Some("class" | "struct")) {
            x += 1;
        }
        // Outside template arguments (`remove_class<R (C::*)(A...)>`): the
        // last name before the bases' `:` or the body.
        let (mut colon, mut name_at) = (None, None);
        let mut y = x;
        while y < open {
            if self.op(y, '<') {
                y = self.skip_angles(y, open);
                continue;
            }
            if self.op(y, ':') && !self.op(y + 1, ':') && !self.op(y.wrapping_sub(1), ':') {
                colon = Some(y);
                break;
            }
            if self
                .name_at(y)
                .is_some_and(|n| n != "final" && !KEYWORDS.contains(&n))
                && !self.op(y + 1, '(')
            {
                name_at = Some(y);
            }
            y += 1;
        }
        let n = name_at.and_then(|y| self.name_at(y)).map(String::from);
        let after = self.statement_end(end, self.toks.len());
        let Some(n) = n else {
            // An anonymous type: its members belong to the enclosing scope.
            return after + 1;
        };
        let sig = format!("{kw} {n}");
        let i = self.push(owner, &n, Kind::Class, k, end, sig, public);
        if let Some(c) = colon {
            let mut bases = Vec::new();
            let mut seg: Vec<String> = Vec::new();
            let mut y = c + 1;
            while y < open {
                match &self.toks[y].t {
                    T::Name(w)
                        if !matches!(
                            w.as_str(),
                            "public" | "private" | "protected" | "virtual"
                        ) =>
                    {
                        seg.push(w.clone())
                    }
                    T::Op('<') => {
                        y = self.skip_angles(y, open);
                        continue;
                    }
                    T::Op(',') => {
                        if !seg.is_empty() {
                            bases.push(seg.join("."));
                        }
                        seg.clear();
                    }
                    _ => {}
                }
                y += 1;
            }
            if !seg.is_empty() {
                bases.push(seg.join("."));
            }
            if kw != "enum" {
                self.out[i].bases.extend(bases);
            }
        }
        if kw == "enum" {
            // Constants: in the enclosing scope, or in the enum's for `enum class`.
            let scoped = matches!(self.name_at(t + 1), Some("class" | "struct"));
            let holder = if scoped { i } else { owner };
            let mut expect = true;
            let mut y = open + 1;
            while y < end {
                match &self.toks[y].t {
                    T::Name(c) if expect => {
                        let c = c.clone();
                        self.push(
                            holder,
                            &c,
                            Kind::Attribute,
                            y,
                            y,
                            format!("enum constant {c}"),
                            public,
                        );
                        expect = false;
                    }
                    T::Op(',') => expect = true,
                    T::Op('(' | '{' | '[') => {
                        y = close(self.toks, y);
                    }
                    _ => {}
                }
                y += 1;
            }
        } else {
            self.block(open + 1, end, i, Some(kw != "class"));
            let uses = self.paths(t, open);
            self.out[i]
                .uses
                .extend(uses.into_iter().filter(|u| *u != n));
        }
        after + 1
    }
}
