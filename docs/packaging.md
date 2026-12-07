# Packaging and releases

Goal: one command to install, on Linux, macOS and Windows.

| Channel | Content | Status |
| --- | --- | --- |
| GitHub Releases | `qed` and the compiled Lean gate `qed-check`, side by side, per platform (Linux x86-64, macOS arm64, Windows x86-64), with SHA-256 checksums | workflow ready (`.github/workflows/release.yml`) |
| Container image | `qed` with `qed-check`, for CI: `ghcr.io/alter-ego-eng/qed` | workflow ready (`Dockerfile`) |
| `cargo install qed-cli` | the `qed` command; the gate from a release archive or built with `lake` | after the first release to crates.io |
| Homebrew, winget | thin wrappers around the release archives | after the first release |

## How a release is made

1. Update `CHANGELOG.md` (move `[Unreleased]` under the new version) and the
   workspace version in `Cargo.toml`.
2. Push a tag `vX.Y.Z`. The release workflow builds the archives on the three
   platforms, checks that each packaged `qed` finds its packaged gate and
   that the gate passes (`qed language --check`), builds the image and checks
   a model with it, pushes the image to ghcr.io, and creates a **draft**
   release with the archives and their checksums.
3. A maintainer reads the draft and publishes it.

Running the workflow by hand (Actions → release → Run workflow) builds and
tests everything and publishes nothing: the archives are workflow artifacts.

`qed` looks for the gate in this order: `$QED_CHECK`;
`lean/.lake/build/bin/qed-check` under the current directory (a qed
checkout); next to the `qed` executable (a release archive); `qed-check` on
`PATH` (the image).

Releases are reproducible from the tag: `Cargo.lock` and
`lean/lean-toolchain` pin the Rust dependencies and the Lean toolchain, and
the generated code is committed and checked as a fixed point.

## Names on crates.io

`qed` is taken: it is a compile-time assertion crate, last updated in 2023.
The workspace follows this scheme, all free as of 2026-12-07:

| Package | Installs |
| --- | --- |
| `qed-cli` | the `qed` command (`cargo install qed-cli`) |
| `qed-model`, `qed-mda`, `qed-codegen`, `qed-cartridge-api`, `qed-adapters`, `qed-review`, `qed-cartridge-*` | libraries |

Publishing to crates.io, Homebrew, winget, the VS Code Marketplace, and the
agent plugin directories needs the maintainers' accounts and is done by them.

## Documentation site

The documentation is an mdBook (`docs/book.toml`); CI builds it and renders
every diagram on each push. `mdbook serve docs` previews it locally. The
`pages` workflow publishes it to GitHub Pages
(`https://alter-ego-eng.github.io/qed/`) once a maintainer sets Settings →
Pages → Source to GitHub Actions and the repository variable `QED_PAGES` to
`true`.
