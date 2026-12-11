# WebAssembly components

The `wasm` profile turns a model into a WebAssembly component of the
[component model](https://component-model.bytecodealliance.org/) (WASI 0.2):
a small, sandboxed module that any compatible runtime can host, such as
wasmtime, jco in JavaScript, Spin or wasmCloud.

```sh
qed check model/domain/pump.tuml
qed gen wasm --model model/domain/pump.tuml
# writes generated/wasm/pump/rust-no-std/   the no_std core
#        generated/wasm/pump/wasm-component/ the WIT interface and the wrapper
cd generated/wasm/pump/wasm-component
cargo build --release --target wasm32-wasip2
```

## The interface comes from the model

`wit/pump.wit` is generated: one `enum` per enumeration and state machine,
`refusal`, and one `resource` per class with a `create` function, one getter
per value, and one method per event.

```wit
resource pump {
    /// A new Pump with its initial values; `rule-broken` if they break a rule.
    create: static func() -> result<pump, refusal>;
    /// The programmed rate, at most 120 ml/h. From 0 to 1200.
    rate: func() -> u16;
    ...
    /// The event `tick`.
    /// `out-of-range` unless the dose is from 1 to 100.
    tick: func(dose: s32) -> result<_, refusal>;
}
```

A query of a class's list ([queries](language.md#queries)) is a method of
its resource. It gives the matching values, oldest first, and is refused
outside the ranges of its parameters, as an event is. It changes nothing.
The sampler's:

```wit
/// The readings of the window above the floor, oldest first.
///
/// Model element `query.highReadings`.
/// `out-of-range` unless the floor is from 0 to 1000.
high-readings: func(floor: s32) -> result<list<u16>, refusal>;
```

A query without a ranged parameter gives the list itself (`list<u16>`).
Finders, which select stored objects, are refused: a component holds no
store.

The descriptions of the model become the interface's documentation, so a
team that uses the component from another language reads the same words as
the model's reviewers.

## A thin wrapper around the proved core

The logic is the `no_std` crate of [embedded targets](embedded.md#no_std-rust):
the same code that runs on a microcontroller. The component's `src/lib.rs`
only converts the types and calls the core. It is `no_std` too:

- the component **imports nothing**, not even WASI: it cannot read files,
  open sockets or see the clock. A host gives it nothing and loses nothing;
- the only `unsafe` code is the canonical ABI glue of `wit-bindgen`, kept in
  one module; the rest is `#![deny(unsafe_code)]`;
- it is small: the pump component is about 16 KB (release build, optimised
  for size).

## Checks

`scripts/check-wasm.sh`, run in CI (it compiles wasmtime, so it is heavy):

- the wrapper is rustfmt-clean and `clippy::pedantic`-clean;
- the component builds for `wasm32-wasip2`;
- `wasm-tools` validates it, finds no import in its world, and finds that the
  interface it exports is exactly the generated one (`scripts/wit-interface.py`
  compares the two without documentation);
- a wasmtime host (`crates/cartridges/wasm-component/tests/host`) instantiates
  it with an empty linker, which proves it imports nothing, and runs the pump
  and sampler scenarios through the generated WIT interface, the sampler's
  query included.
