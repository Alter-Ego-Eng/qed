Step 34a: target profiles as a model. `model/self/profile.tuml` (created by
a patch) generates `qed_model::profile` and the Lean `QedSelf.Profile`;
`qed profile NAME` prints `profiles/NAME.toml` as canonical JSON with its
defaults filled in, the second input the lowering transformation will
read; its schema is published (`docs/reference/profile.v1.schema.json`).
CI now builds every generated Lean module, imported or not.
