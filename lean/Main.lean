import Qed
open Lean Qed.IR

/-- Decode a model from canonical IR JSON. -/
def decodeModel (text : String) : Except String Model := do
  let json ← Json.parse text
  fromJson? json

def main (args : List String) : IO UInt32 := do
  match args with
  | ["--roundtrip", path] =>
    -- Decode and re-encode compactly; CI compares this with `qed ir compact`.
    match decodeModel (← IO.FS.readFile path) with
    | .error err =>
      IO.eprintln s!"qed-check: cannot decode IR from {path}: {err}"
      return 2
    | .ok model =>
      IO.println (toJson model).compress
      return 0
  | [path] =>
    match decodeModel (← IO.FS.readFile path) with
    | .error err =>
      IO.eprintln s!"qed-check: cannot decode IR from {path}: {err}"
      return 2
    | .ok _model =>
      -- Checks arrive in build step 3; until then the gate reports nothing.
      let diagnostics : Array Diagnostic := #[]
      IO.println (toJson diagnostics).compress
      return if diagnostics.any (·.severity == .Error) then 1 else 0
  | _ =>
    IO.eprintln "usage: qed-check IR.json | qed-check --roundtrip IR.json"
    return 2
