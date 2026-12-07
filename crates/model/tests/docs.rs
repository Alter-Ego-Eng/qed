//! Every ```tuml example in README.md and docs/ must parse and already be in
//! canonical form, so the documentation can never drift from the language.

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

#[test]
fn documented_models_parse_and_are_canonical() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut files = vec![root.join("README.md")];
    markdown_files(&root.join("docs"), &mut files);
    let mut count = 0;
    for file in files {
        let text = std::fs::read_to_string(&file).unwrap();
        let mut lines = text.lines().enumerate();
        while let Some((start, line)) = lines.next() {
            if line.trim() != "```tuml" {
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
            let at = format!("{}:{}", file.display(), start + 1);
            let model = tuml::parse(&block).unwrap_or_else(|e| panic!("{at}: {e}"));
            assert_eq!(
                tuml::print(&model).unwrap(),
                block,
                "{at}: example is not in canonical form"
            );
            count += 1;
        }
    }
    assert!(count >= 5, "expected documented examples, found {count}");
}
