# Packaging and releases (planned)

Goal: one command to install, on Linux, macOS and Windows.

| Channel | Content |
| --- | --- |
| GitHub Releases | Prebuilt `qed` plus the compiled Lean gate `qed-check`, per platform, with checksums, built by `cargo-dist` |
| `cargo install` | The `qed` command, with the Lean gate fetched or built on first use |
| Homebrew, winget | Thin wrappers around the release binaries |
| Container image | `qed` with Lean preinstalled, for CI |

Releases are reproducible: the manifest records the versions of the tool, the
cartridges and the Lean toolchain. The crate name on crates.io is still to be
chosen, because `qed` may already be taken.
