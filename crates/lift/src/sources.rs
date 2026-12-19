//! Collecting source files and the resolvers of each language.

use super::*;

pub(super) enum Target {
    Concept(String),
    External(String),
}

/// Fortran text in a file named like a C header: its first line that is not
/// blank or a preprocessor line is a `!` comment, or it has an `interface`
/// line. C and C++ never start a line with `!`.
pub(super) fn fortran(src: &str) -> bool {
    let mut lines = src
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'));
    lines.next().is_some_and(|l| l.starts_with('!'))
        || src
            .lines()
            .any(|l| l.trim().eq_ignore_ascii_case("interface"))
}

pub(super) fn collect(root: &Path, dir: &Path, out: &mut Vec<String>) -> std::io::Result<()> {
    collect_with(root, dir, out, &|n| n.ends_with(".py"))
}

/// Resolves TypeScript and JavaScript import specifiers to module ids, as
/// Node and bundlers do: a relative path (`./util`, `../x.js` for `x.ts`),
/// a file or a directory's `index`; a workspace package by the name in its
/// `package.json` (`@scope/pkg/sub`), under the package or its `src/`.
pub(super) fn ts_resolver(sources: &[(String, String)]) -> impl Fn(&str, &str) -> Option<String> {
    let stems: BTreeMap<String, String> = sources
        .iter()
        .filter(|(p, _)| ts::is_source(p))
        .map(|(p, _)| (ts::stem(p).to_string(), ts::module_name(p)))
        .collect();
    let mut packages: Vec<(String, String)> = sources
        .iter()
        .filter(|(p, _)| p == "package.json" || p.ends_with("/package.json"))
        .filter_map(|(p, s)| {
            let v: serde_json::Value = serde_json::from_str(s).ok()?;
            let name = v.get("name")?.as_str()?.to_string();
            let dir = p
                .strip_suffix("package.json")
                .unwrap_or("")
                .trim_end_matches('/');
            Some((name, dir.to_string()))
        })
        .collect();
    packages.sort_by_key(|(n, _)| std::cmp::Reverse(n.len()));
    move |from: &str, spec: &str| {
        let find = |base: &str| -> Option<String> {
            let base = ts::stem(base);
            [base.to_string(), format!("{base}/index")]
                .iter()
                .find_map(|c| stems.get(c.trim_start_matches('/')).cloned())
        };
        if spec.starts_with('.') {
            let mut parts: Vec<&str> = from.split('/').collect();
            parts.pop();
            for seg in spec.split('/') {
                match seg {
                    "." | "" => {}
                    ".." => {
                        parts.pop();
                    }
                    s => parts.push(s),
                }
            }
            return find(&parts.join("/"));
        }
        // A path from the root (`baseUrl: "."` in `tsconfig.json`).
        if let Some(m) = find(spec) {
            return Some(m);
        }
        let (name, dir) = packages
            .iter()
            .find(|(n, _)| spec == n || spec.starts_with(&format!("{n}/")))?;
        let rest = spec[name.len()..].trim_start_matches('/');
        let join = |a: &str, b: &str| {
            [a, b]
                .iter()
                .filter(|s| !s.is_empty())
                .copied()
                .collect::<Vec<_>>()
                .join("/")
        };
        find(&join(dir, rest)).or_else(|| find(&join(&join(dir, "src"), rest)))
    }
}

pub(super) fn collect_with(
    root: &Path,
    dir: &Path,
    out: &mut Vec<String>,
    keep: &dyn Fn(&str) -> bool,
) -> std::io::Result<()> {
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        let ft = entry.file_type()?;
        if ft.is_dir() {
            let at_root = dir == root;
            if !SKIP.contains(&name.as_str())
                && !(at_root && SKIP_AT_ROOT.contains(&name.as_str()))
                && !name.starts_with('.')
                // A CMake build tree (sources it fetched, generated files).
                && !path.join("CMakeCache.txt").exists()
            {
                collect_with(root, &path, out, keep)?;
            }
        } else if ft.is_file()
            && keep(&name)
            && let Ok(rel) = path.strip_prefix(root)
        {
            out.push(rel.to_string_lossy().replace('\\', "/"));
        }
    }
    Ok(())
}

/// The dotted module name of a file and the package its relative imports
/// start from: directories count while they hold an `__init__.py`; a file
/// outside any package is named by its path below the first directory
/// without one.
pub(super) fn module_name(rel: &str, paths: &BTreeSet<&str>, root: &Path) -> (String, String) {
    let parts: Vec<&str> = rel.trim_end_matches(".py").split('/').collect();
    let dirs = &parts[..parts.len() - 1];
    let has_init = |n: usize| {
        let p = format!("{}/__init__.py", dirs[..n].join("/"));
        paths.contains(p.as_str()) || root.join(&p).is_file()
    };
    let mut first = dirs.len();
    while first > 0 && has_init(first) {
        first -= 1;
    }
    let mut segs: Vec<&str> = parts[first..].to_vec();
    let is_init = segs.last() == Some(&"__init__");
    if is_init {
        segs.pop();
    }
    let module = segs.join(".");
    let package = if is_init {
        module.clone()
    } else {
        segs[..segs.len().saturating_sub(1)].join(".")
    };
    (module, package)
}
