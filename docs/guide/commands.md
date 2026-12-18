# Command cartridges

A cartridge built into qed is Rust code compiled into `qed`. A **command
cartridge** is a program outside qed, in any language, that a profile names:
qed gives it the model, it answers with files. Its code stays where it is
written, and qed treats its output as it treats any cartridge's: written
under the output directory, compared by `qed gen --check`, and refused when
two runs on the same model differ (step 49).

## The profile

```toml
name = "plates"
cartridges = ["plates"]

[commands.plates]
program = ["python3", "tools/plates.py"]
timeout_seconds = 600        # optional: no limit when left out
rerun = "on-check"           # optional: "always" (the default) or "on-check"
```

- Each `[commands.NAME]` is named in `cartridges`, in the order it runs
  among the others; a name of a cartridge built into qed is refused.
- `program` is the program and its arguments, run from the current
  directory. Pin it: a profile that runs a program that changes generates
  something else.
- `timeout_seconds` stops a run that takes longer.
- `rerun`: qed runs the program twice and compares the files byte for byte.
  A program whose runs take minutes can set `"on-check"`: the second run
  then happens only with `qed gen --check`, as in CI.

`qed gen plates --model home.tuml` checks the model with the gate, then
writes the files under `generated/plates/home/plates/` (or `--out DIR`).

## What the program reads

One JSON object on its standard input, in canonical form (sorted keys):

```json
{
  "format": "qed.command.v1",
  "cartridge": "plates",
  "model": { "name": "Home", "classes": [], "instances": [] },
  "profile": { "name": "plates", "commands": [] }
}
```

- `model` is the IR of the model ([IR schema](../reference/ir.v1.schema.json)),
  with the classes, enumerations, associations and instances of the models it
  uses, so a model of [instances](instances.md) arrives with its classes.
- `profile` is the profile as a model
  ([profile schema](../reference/profile.v1.schema.json)).

## What the program writes

One JSON object on its standard output, then exit code 0:

```json
{
  "format": "qed.command.v1",
  "files": [
    { "path": "index.svg", "text": "<svg …>" },
    { "path": "plates/cover.png", "base64": "iVBORw0KGgo…" }
  ],
  "refusals": []
}
```

- Each file has a relative `path` inside the output (no `..`, no leading
  `/`), written once, and either `text` or `base64` (raster images and other
  bytes).
- `refusals` (`{"element": "Courtyard", "reason": "…"}`) say what the
  program cannot generate; any refusal fails the generation with them, and
  nothing is written.
- A program that exits with another code fails the generation, with what it
  wrote on standard error.

Every choice the program makes must come from its input: a random drawing
takes its seed from the model or the profile, never from the clock or the
system, or the second run gives other bytes and qed refuses it.
