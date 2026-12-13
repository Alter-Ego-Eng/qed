`qed lower`, `qed gen` and `qed check --profile` run the lowering written in
qed (`model/transformations/lowering.tuml`); the Rust lowering is kept as its
oracle (`qed_mda::oracle`). When the platform cannot hold a model, every
reason is reported, each at its element, instead of the first only.
