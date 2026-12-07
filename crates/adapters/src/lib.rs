//! Patch sources for the harness loop. Milestone 0: files and stdin/JSON for
//! agents. LLM provider adapters implement the same trait later.

use std::io;
use std::path::PathBuf;

/// Something that proposes `.qpatch` text to the harness.
pub trait PatchSource {
    /// Next patch text, or `None` when the source is exhausted.
    fn next_patch(&mut self) -> io::Result<Option<String>>;
}

/// Reads one patch from a file.
pub struct FileSource {
    path: Option<PathBuf>,
}

impl FileSource {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self {
            path: Some(path.into()),
        }
    }
}

impl PatchSource for FileSource {
    fn next_patch(&mut self) -> io::Result<Option<String>> {
        self.path.take().map(std::fs::read_to_string).transpose()
    }
}
