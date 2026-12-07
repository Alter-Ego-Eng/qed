# Packaging and releases (planned)

Goal: one command to install, on Linux, macOS and Windows.

| Channel | Content |
| --- | --- |
| GitHub Releases | Prebuilt `qed` plus the compiled Lean gate `qed-check`, per platform, with checksums, built by `cargo-dist` |
| `cargo install` | The `qed` command, with the Lean gate fetched or built on first use |
| Homebrew, winget | Thin wrappers around the release binaries |
| Container image | `qed` with Lean preinstalled, for CI |

Releases are reproducible: the manifest records the versions of the tool, the
cartridges and the Lean toolchain. ## Names on crates.io

`qed` is taken: it is a compile-time assertion crate, last updated in 2023.
Proposed scheme, all free as of 2026-12-07:

| Package | Installs |
| --- | --- |
| `qed-cli` | the `qed` command (`cargo install qed-cli`) |
| `qed-model`, `qed-mda`, `qed-core`, `qed-cartridge-api` | libraries |

The workspace crates will be renamed to this scheme before the first release.
