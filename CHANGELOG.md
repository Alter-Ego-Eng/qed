# Changelog

All notable changes to qed. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/);
versions follow [Semantic Versioning](https://semver.org/).

## [Unreleased]

### Added
- Workspace scaffolding: `qed` command, cartridge API, Lean project, CI.
- Self-hosting seed: IR generated from `model/self/qed.tuml` (Rust, Lean).
- Canonical IR JSON, identical in Rust and Lean; JSON Schema (`qed schema`).
- `.tuml` controlled natural language: deterministic parser, canonical printer,
  error messages with positions (`qed parse`, `qed fmt`).
- Documentation: user guide, tutorial, reference, research bibliography, paper notes.
