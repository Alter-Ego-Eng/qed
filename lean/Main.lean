import Qed
open Lean Qed.IR

/-- Decode a model from canonical IR JSON. -/
def decodeModel (text : String) : Except String Model := do
  let json ← Json.parse text
  fromJson? json

/-- Decode a platform-specific model from canonical PSM JSON. -/
def decodePlatform (text : String) : Except String Qed.Psm.Platform := do
  let json ← Json.parse text
  fromJson? json

/-- Print the diagnostics as JSON; exit 1 if any is an error. -/
def emit (diagnostics : List Diagnostic) : IO UInt32 := do
  IO.println (toJson diagnostics.toArray).compress
  return if diagnostics.any (·.severity == .Error) then 1 else 0

def usage : String :=
  "usage: qed-check IR.json | qed-check --roundtrip IR.json\n" ++
  "       qed-check --platform PSM.json | qed-check --platform-roundtrip PSM.json"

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
  | ["--platform-roundtrip", path] =>
    match decodePlatform (← IO.FS.readFile path) with
    | .error err =>
      IO.eprintln s!"qed-check: cannot decode a platform model from {path}: {err}"
      return 2
    | .ok p =>
      IO.println (toJson p).compress
      return 0
  | ["--platform", path] =>
    match decodePlatform (← IO.FS.readFile path) with
    | .error err =>
      IO.eprintln s!"qed-check: cannot decode a platform model from {path}: {err}"
      return 2
    | .ok p =>
      -- `Qed.PlatformGate.platform_gate_sound`: no diagnostics means `Spec p`.
      emit (Qed.PlatformGate.gate p)
  | [path] =>
    match decodeModel (← IO.FS.readFile path) with
    | .error err =>
      IO.eprintln s!"qed-check: cannot decode IR from {path}: {err}"
      return 2
    | .ok model =>
      -- `Qed.gate_sound`: an empty list means the model meets `Qed.Spec`.
      emit (Qed.gate model)
  | _ =>
    IO.eprintln usage
    return 2
