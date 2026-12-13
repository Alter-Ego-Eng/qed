//! Every ```tuml example in README.md and docs/ must parse and already be in
//! canonical form, and every ```tpatch example must apply to the shop model
//! (`model/domain/shop.tuml`), so the documentation can never drift from the
//! language.

use std::path::{Path, PathBuf};

use qed_model::tuml;

fn markdown_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let mut entries: Vec<_> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    entries.sort();
    for p in entries {
        if p.is_dir() {
            if p.file_name().is_some_and(|n| n != "book") {
                markdown_files(&p, out);
            }
        } else if p.extension().is_some_and(|e| e == "md") {
            out.push(p);
        }
    }
}

/// Every code block of language `lang`, with its location.
fn blocks(lang: &str) -> Vec<(String, String)> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut files = vec![root.join("README.md")];
    markdown_files(&root.join("docs"), &mut files);
    let fence = format!("```{lang}");
    let mut out = Vec::new();
    for file in files {
        let text = std::fs::read_to_string(&file).unwrap();
        let mut lines = text.lines().enumerate();
        // Blocks nested in a ```` fence are examples of output, not models.
        let mut nested = false;
        while let Some((start, line)) = lines.next() {
            if line.trim().starts_with("````") {
                nested = !nested;
                continue;
            }
            if nested || line.trim() != fence {
                continue;
            }
            let mut block = String::new();
            for (_, l) in lines.by_ref() {
                if l.trim() == "```" {
                    break;
                }
                block.push_str(l);
                block.push('\n');
            }
            out.push((format!("{}:{}", file.display(), start + 1), block));
        }
    }
    out
}

#[test]
fn documented_models_parse_and_are_canonical() {
    let examples = blocks("tuml");
    for (at, block) in &examples {
        let printed = if tuml::target::is_target(block) {
            let target = tuml::target::parse(block).unwrap_or_else(|e| panic!("{at}: {e}"));
            tuml::target::print(&target)
        } else if tuml::transformation::is_transformation(block) {
            let t = tuml::transformation::parse(block).unwrap_or_else(|e| panic!("{at}: {e}"));
            tuml::transformation::print(&t)
        } else {
            let model = tuml::parse(block).unwrap_or_else(|e| panic!("{at}: {e}"));
            tuml::print(&model).unwrap()
        };
        // Accepted phrases are kept as written (step 29c); the layout and
        // every other phrase are canonical.
        assert_eq!(
            printed,
            tuml::with_canonical_phrases(block, false),
            "{at}: example is not in canonical form"
        );
    }
    assert!(examples.len() >= 5, "expected documented examples");
}

#[test]
fn documented_patches_apply_to_the_shop_model() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let shop = std::fs::read_to_string(root.join("model/domain/shop.tuml")).unwrap();
    let examples = blocks("tpatch");
    for (at, block) in &examples {
        tuml::apply(&shop, block).unwrap_or_else(|e| panic!("{at}: {e}"));
    }
    assert!(!examples.is_empty(), "expected documented patches");
}
