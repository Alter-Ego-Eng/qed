# Installation

## From source (today)

Requirements:
- **Rust** 1.85 or newer (`rustup`)
- **Lean 4** through `elan`; the toolchain version is pinned in `lean/lean-toolchain`

```sh
git clone <repository-url> qed && cd qed
cargo build --release            # builds the `qed` command
(cd lean && lake build)           # builds the Lean gate `qed-check`
target/release/qed --help
```

## Packages (planned)

See [Packaging and releases](packaging.md): prebuilt binaries that bundle the
compiled Lean gate, `cargo install`, Homebrew, and a container image.
