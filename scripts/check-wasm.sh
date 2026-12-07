#!/usr/bin/env bash
# WebAssembly components: every wasm model generates a component that is
# rustfmt- and clippy::pedantic-clean, builds for wasm32-wasip2, imports
# nothing (not even WASI), and behaves as modelled when a wasmtime host
# drives it through the generated WIT interface.
# Heavy (it compiles wasmtime): run in CI or on aec.
set -euo pipefail
cd "$(dirname "$0")/.."
qed=target/debug/qed
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
export CARGO_TARGET_DIR=$(realpath -m "${QED_WASM_TARGET_DIR:-$work/target}")
for model in model/domain/pump.tuml; do
  name=$(basename "$model" .tuml)
  "$qed" gen wasm --model "$model" --out "$work/$name" >/dev/null
  crate=$work/$name/wasm-component
  rustfmt --edition 2024 --check "$crate/src/lib.rs"
  (cd "$crate" && cargo clippy -q --target wasm32-wasip2 -- -D warnings -W clippy::pedantic \
     && cargo build -q --release --target wasm32-wasip2)
  wasm=$CARGO_TARGET_DIR/wasm32-wasip2/release/${name}_component.wasm
  echo "component (rustfmt, clippy pedantic, wasm32-wasip2): $model: $(wc -c <"$wasm") bytes"
  (cd crates/cartridges/wasm-component/tests/host && cargo run -q --release -- "$wasm")
done
