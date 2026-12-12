/-
The language gate: properties of the words of qed's language
(`model/self/language.tuml`; `qed language` computes them from the grammar).
Editor support is generated from these words, so checking them here proves,
for every editor file generated from them:
- every word is spelled once, in one canonical form, and only capitalised
  words open declarations (so a declaration is recognised by its first word);
- each word belongs to at least one kind of text, each kind listed once;
- the type words are exactly the IR's built-in types, and the value words
  exactly `true` and `false`: the language and the IR agree.

Each rule has a specification, a checker that reports every violation, and a
soundness theorem; `language_gate_sound` ties them together.
-/
import QedSelf.Language
import QedSelf.IR
import Qed.Report
import Qed.Model

namespace Qed.LanguageGate
open Qed.Diagnostics (LanguageRule)
open Qed Qed.Language
open Qed.IR (Diagnostic PrimType)

def words (l : Language) : List Word := l.words.toList
def spellings (l : Language) : List String := (words l).map (·.spelling)

def once (xs : List String) (x : String) : Prop := (xs.filter (· == x)).length = 1

instance (xs : List String) (x : String) : Decidable (once xs x) := by
  unfold once; infer_instance

/-- Words are named after the language: `qed.becomes`. -/
def at_ (l : Language) (w : String) : String := s!"{l.name}.{w}"

/-! ## L.Unique: every word is listed once -/

def uniqueOk (l : Language) (s : String) : Option Diagnostic :=
  require (once (spellings l) s)
    (err (at_ l s) LanguageRule.LUnique s!"the word {s} is listed more than once"
      "list each word once, with one role")

/-! ## L.Spelling: one canonical spelling; openers and only openers capitalised -/

def SpellingOk (w : Word) : Prop :=
  w.spelling ≠ ""
  ∧ w.spelling.all Char.isAlphanum = true
  ∧ w.spelling.front.isAlpha = true
  ∧ (w.role = .Opener ↔ w.spelling.front.isUpper = true)

instance (w : Word) : Decidable (SpellingOk w) := by unfold SpellingOk; infer_instance

def spellingOk (l : Language) (w : Word) : Option Diagnostic :=
  require (SpellingOk w)
    (err (at_ l w.spelling) LanguageRule.LSpelling
      s!"the word \"{w.spelling}\" is not spelled canonically: a word is letters and digits, \
        starting with a letter, capitalised exactly when it opens a declaration or operation"
      "spell the word in lower case, or make it an opener")

/-! ## L.Grammars: every word is used, in kinds of text listed once -/

def allGrammars : List Grammar := [.ModelText, .PatchText, .TargetText]

def GrammarsOk (w : Word) : Prop :=
  w.grammars.toList ≠ [] ∧ ∀ g ∈ allGrammars, (w.grammars.toList.filter (· == g)).length ≤ 1

instance (w : Word) : Decidable (GrammarsOk w) := by unfold GrammarsOk; infer_instance

def grammarsOk (l : Language) (w : Word) : Option Diagnostic :=
  require (GrammarsOk w)
    (err (at_ l w.spelling) LanguageRule.LGrammars
      s!"the word {w.spelling} must be used in at least one kind of text, each listed once"
      "list the kinds of text (models, patches, targets) that use the word, once each")

/-! ## L.Types and L.Values: the language and the IR agree -/

/-- The word for each built-in type of the IR. -/
def primWord : PrimType → String
  | .Bool => "boolean"
  | .Int => "integer"
  | .Decimal => "decimal"
  | .String => "text"
  | .Id => "identifier"

def allPrims : List PrimType := [.Bool, .Int, .Decimal, .String, .Id]

def withRole (l : Language) (r : Role) : List String :=
  ((words l).filter (·.role == r)).map (·.spelling)

/-- `xs` holds each of `expected` once, and nothing else. -/
def Exactly (xs expected : List String) : Prop :=
  (∀ e ∈ expected, once xs e) ∧ ∀ x ∈ xs, x ∈ expected

instance (xs expected : List String) : Decidable (Exactly xs expected) := by
  unfold Exactly; infer_instance

def typesOk (l : Language) : Option Diagnostic :=
  require (Exactly (withRole l .TypeWord) (allPrims.map primWord))
    (err l.name LanguageRule.LTypes
      s!"the type words are {withRole l .TypeWord}, but the built-in types of the IR are \
        {allPrims.map primWord}"
      "give each built-in type of the IR exactly one type word")

def valueWords : List String := ["true", "false"]

def valuesOk (l : Language) : Option Diagnostic :=
  require (Exactly (withRole l .Value) valueWords)
    (err l.name LanguageRule.LValues
      s!"the value words are {withRole l .Value}, not exactly true and false"
      "the boolean values are written true and false")

/-! ## The language gate -/

def Spec (l : Language) : Prop :=
  (∀ s ∈ spellings l, once (spellings l) s)
  ∧ (∀ w ∈ words l, SpellingOk w)
  ∧ (∀ w ∈ words l, GrammarsOk w)
  ∧ Exactly (withRole l .TypeWord) (allPrims.map primWord)
  ∧ Exactly (withRole l .Value) valueWords

/-- Every violation. -/
def gate (l : Language) : List Diagnostic :=
  report (spellings l).eraseDups (uniqueOk l)
  ++ report (words l) (spellingOk l)
  ++ report (words l) (grammarsOk l)
  ++ report [l] typesOk
  ++ report [l] valuesOk

theorem language_gate_sound (l : Language) (h : gate l = []) : Spec l := by
  unfold gate at h
  simp only [List.append_eq_nil_iff] at h
  obtain ⟨⟨⟨⟨hU, hS⟩, hG⟩, hT⟩, hV⟩ := h
  refine ⟨?_, ?_, ?_, ?_, ?_⟩
  · exact fun s hs => require_sound (report_sound hU s (List.mem_eraseDups.mpr hs))
  · exact fun w hw => require_sound (report_sound hS w hw)
  · exact fun w hw => require_sound (report_sound hG w hw)
  · exact require_sound (report_sound hT l (List.mem_singleton.mpr rfl))
  · exact require_sound (report_sound hV l (List.mem_singleton.mpr rfl))

/-- What the generated syntax colouring relies on: a capitalised word at the
start of a line is an opener, and no opener is a type or value word. -/
theorem opener_capitalised (l : Language) (hs : Spec l) (w : Word) (hw : w ∈ words l)
    (ho : w.role = .Opener) : w.spelling.front.isUpper = true :=
  ((hs.2.1 w hw).2.2.2).mp ho

end Qed.LanguageGate
