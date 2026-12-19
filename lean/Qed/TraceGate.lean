/-
The trace gate (step 21e): a trace (`qed trace MODEL --dir DIR`,
`model/self/trace.tuml`) says, for each span of lines of each generated
file, which model element the lines come from. The gate checks that it can
be relied on: it is the trace of this model, every element it names is an
element of the model, and the spans of each file are in order without
overlapping, so each line has at most one element. Safety standards ask
for this traceability from code to requirement (DO-178C, ISO 26262 part 6).

Each rule has a specification, a checker and a soundness theorem;
`trace_gate_sound` ties them together.
-/
import QedSelf.Trace
import Qed.Report
import Qed.Model

namespace Qed.TraceGate
open Qed.Diagnostics (TraceRule)
open Qed Qed.IR
open Qed.Trace (Trace TracedFile Span)

/-- The elements a generated file may name: those of the model, its name,
its operations, queries and declared code elements. -/
def elementIds (m : Model) : List Id :=
  m.name :: allIds m ++ m.operations.toList.map (·.id) ++ m.queries.toList.map (·.id)
    ++ m.declared.toList.map (·.id)

def spansOf (t : Trace) : List (TracedFile × Span) :=
  t.files.toList.flatMap fun f => f.spans.toList.map (f, ·)

/-- Consecutive spans of each file. -/
def pairs (t : Trace) : List (TracedFile × Span × Span) :=
  t.files.toList.flatMap fun f =>
    (f.spans.toList.zip f.spans.toList.tail).map fun (a, b) => (f, a, b)

def place (f : TracedFile) (s : Span) : String := s!"{f.path}:{s.first}"

/-! ## Rules -/

abbrev ModelOk (t : Trace) (m : Model) : Prop := t.model = m.name

abbrev ElementOk (m : Model) (p : TracedFile × Span) : Prop := p.2.element ∈ elementIds m

/-- Generated from the rule "a span has lines" of `model/self/trace.tuml`
(step 28c). `ModelOk` and `ElementOk` relate the trace to another model, and
`OrderOk` compares consecutive spans: the language has no words for these
yet. -/
abbrev LinesOk (p : TracedFile × Span) : Prop := Span.aSpanHasLines p.2

abbrev OrderOk (q : TracedFile × Span × Span) : Prop := q.2.1.last < q.2.2.first

def Spec (t : Trace) (m : Model) : Prop :=
  ModelOk t m ∧ (∀ p ∈ spansOf t, ElementOk m p) ∧ (∀ p ∈ spansOf t, LinesOk p)
    ∧ (∀ q ∈ pairs t, OrderOk q)

def modelOk (t : Trace) (m : Model) : Option Diagnostic :=
  require (ModelOk t m) (err t.model TraceRule.XModel s!"the trace is of {t.model}, not of {m.name}"
    "trace the files generated from this model")

def elementOk (m : Model) (p : TracedFile × Span) : Option Diagnostic :=
  require (ElementOk m p) (err (place p.1 p.2) TraceRule.XElement
    s!"lines {p.2.first} to {p.2.last} of {p.1.path} are traced to {p.2.element}, which is not an element of {m.name}"
    "regenerate the files from the model, or trace them with the model they come from")

def linesOk (p : TracedFile × Span) : Option Diagnostic :=
  require (LinesOk p) (err (place p.1 p.2) TraceRule.XLines
    s!"the span from line {p.2.first} to line {p.2.last} of {p.1.path} has no lines"
    "a span runs from its first line to its last, counted from 1")

def orderOk (q : TracedFile × Span × Span) : Option Diagnostic :=
  require (OrderOk q) (err (place q.1 q.2.2) TraceRule.XOrder
    s!"line {q.2.2.first} of {q.1.path} is traced twice, or out of order: to {q.2.1.element} and to {q.2.2.element}"
    "each line of a generated file comes from one element at most")

def gate (t : Trace) (m : Model) : List Diagnostic :=
  (modelOk t m).toList ++ report (spansOf t) (elementOk m) ++ report (spansOf t) linesOk
    ++ report (pairs t) orderOk

theorem trace_gate_sound (t : Trace) (m : Model) (h : gate t m = []) : Spec t m := by
  unfold gate at h
  have h1 := append_eq_nil_left (append_eq_nil_left (append_eq_nil_left h))
  have h2 := append_eq_nil_right (append_eq_nil_left (append_eq_nil_left h))
  have h3 := append_eq_nil_right (append_eq_nil_left h)
  have h4 := append_eq_nil_right h
  refine ⟨?_, ?_, ?_, ?_⟩
  · cases hm : modelOk t m with
    | none => exact require_sound hm
    | some d => simp [hm] at h1
  · exact fun p hp => require_sound (report_sound h2 p hp)
  · exact fun p hp => require_sound (report_sound h3 p hp)
  · exact fun q hq => require_sound (report_sound h4 q hq)

end Qed.TraceGate
