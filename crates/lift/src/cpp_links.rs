//! C++ declarations linked to their definitions across files.

use super::*;

impl Graph {
    /// The C++ index: qualified names of the concepts of C++ files.
    pub(super) fn index_cpp(&mut self) {
        for c in self.concepts.values() {
            if !self.cpp_files.contains(&c.file) || c.kind == Kind::Module && c.parent.is_none() {
                continue;
            }
            let Some(m) = self.modules.get(&c.file) else {
                continue;
            };
            let Some(key) =
                c.id.strip_prefix(m.as_str())
                    .and_then(|k| k.strip_prefix('.'))
            else {
                continue;
            };
            self.cpp_keys
                .entry(key.to_string())
                .or_default()
                .push(c.id.clone());
        }
        for (key, ids) in self.cpp_keys.iter_mut() {
            // Definitions (outside headers) first, then by id.
            ids.sort_by_key(|id| (cpp::is_header(&self.concepts[id].file), id.clone()));
            let last = key.rsplit('.').next().unwrap_or(key).to_string();
            self.cpp_tails.entry(last).or_default().push(key.clone());
        }
    }

    /// A C++ declaration and its definition (a header and a source file,
    /// one qualified name) reach each other.
    pub(super) fn link_cpp(&mut self) {
        let groups: Vec<Vec<String>> = self
            .cpp_keys
            .values()
            .filter(|v| v.len() > 1)
            .cloned()
            .collect();
        for ids in groups {
            for a in &ids {
                for b in &ids {
                    if a != b
                        && self
                            .concepts
                            .get_mut(a)
                            .is_some_and(|c| c.depends.insert(b.clone()))
                    {
                        self.users.entry(b.clone()).or_default().insert(a.clone());
                    }
                }
            }
        }
    }

    /// A name used in C++: members of the enclosing classes (and their
    /// bases) and namespaces, `using` declarations, then qualified names,
    /// innermost namespace first, then a unique qualified name ending so.
    pub(super) fn lookup_cpp(&self, from: &str, name: &str) -> Option<Target> {
        if self.cpp_depth.get() > 8 {
            return None;
        }
        self.cpp_depth.set(self.cpp_depth.get() + 1);
        let found = self.lookup_cpp_inner(from, name);
        self.cpp_depth.set(self.cpp_depth.get() - 1);
        found
    }

    pub(super) fn lookup_cpp_inner(&self, from: &str, name: &str) -> Option<Target> {
        let segs: Vec<&str> = name.split('.').collect();
        let (head, rest) = (segs[0], &segs[1..]);
        let me = &self.concepts[from];
        let module = self.modules.get(&me.file)?;
        let mut cur = Some(me);
        while let Some(c) = cur {
            if c.id != from || c.kind != Kind::Function {
                let child = format!("{}.{}", c.id, head);
                if self.concepts.contains_key(&child) {
                    return Some(Target::Concept(self.walk(child, rest, 0)));
                }
                if c.kind == Kind::Class
                    && c.id != from
                    && let Some(m) = self.member(&c.id, head, 0)
                {
                    return Some(Target::Concept(self.walk(m, rest, 0)));
                }
                for (local, path) in c.imports.iter().rev() {
                    if local == head {
                        let full = std::iter::once(path.as_str())
                            .chain(rest.iter().copied())
                            .collect::<Vec<_>>()
                            .join(".");
                        return self.cpp_key(&full, "");
                    }
                }
            }
            cur = c.parent.as_ref().and_then(|p| self.concepts.get(p));
        }
        // The namespaces around `from`, innermost first.
        let key = from
            .strip_prefix(module.as_str())
            .and_then(|k| k.strip_prefix('.'))
            .unwrap_or("");
        self.cpp_key(name, key)
    }

    pub(super) fn cpp_key(&self, name: &str, around: &str) -> Option<Target> {
        let mut prefix: Vec<&str> = if around.is_empty() {
            vec![]
        } else {
            around.split('.').collect()
        };
        loop {
            let key = if prefix.is_empty() {
                name.to_string()
            } else {
                format!("{}.{name}", prefix.join("."))
            };
            if let Some(ids) = self.cpp_keys.get(&key) {
                return Some(Target::Concept(ids[0].clone()));
            }
            if prefix.pop().is_none() {
                break;
            }
        }
        let last = name.rsplit('.').next().unwrap_or(name);
        let suffix = format!(".{name}");
        let found: Vec<&String> = self
            .cpp_tails
            .get(last)?
            .iter()
            .filter(|k| k.as_str() == name || k.ends_with(&suffix))
            .collect();
        match found.as_slice() {
            [one] => Some(Target::Concept(self.cpp_keys[*one][0].clone())),
            _ => None,
        }
    }
}
