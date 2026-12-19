/-
The platform gate: properties every platform-specific model (PSM) must have,
whatever profile produced it. Security by design is checked here, on the
result of the lowering, independently of the Rust code that produced it.

Each rule has a specification (a Prop), a checker that reports every
violation, and a soundness theorem; `platform_gate_sound` ties them together.
-/
import QedSelf.Psm
import Qed.Report
import Qed.Model

namespace Qed.PlatformGate
open Qed.Diagnostics (PlatformRule)
open Qed Qed.Psm
open Qed.IR (Diagnostic)

/-! ## P.Auth: every operation but the health check needs a caller identity -/

/-- Generated from the rule "an operation is authenticated" of `model/self/psm.tuml`. -/
abbrev AuthOk := Operation.anOperationIsAuthenticated

def operations (p : Platform) : List Operation := p.api.operations.toList

def authOk (op : Operation) : Option Diagnostic :=
  require (AuthOk op)
    (err op.id PlatformRule.PAuth
      s!"operation {op.id} ({op.path}) can be called without authentication"
      "authenticate every operation except the health check")

/-! ## P.Route: no two operations share a method and a path -/

def sameRoute (a b : Operation) : Bool := a.method == b.method && a.path == b.path

def RouteOk (p : Platform) (op : Operation) : Prop :=
  ((operations p).filter (sameRoute op)).length = 1

instance (p : Platform) (op : Operation) : Decidable (RouteOk p op) := by
  unfold RouteOk; infer_instance

def routeOk (p : Platform) (op : Operation) : Option Diagnostic :=
  require (RouteOk p op)
    (err op.id PlatformRule.PRoute
      s!"another operation also answers {op.path} with the same method"
      "give each operation its own method and path")

/-! ## P.Tls: a cluster deployment serves its API over TLS -/

/-- Generated from the rule "a cluster serves over tls" of `model/self/psm.tuml`. -/
abbrev TlsOk := Platform.aClusterServesOverTls

def tlsOk (p : Platform) : Option Diagnostic :=
  require (TlsOk p)
    (err p.name PlatformRule.PTls
      "the service is deployed on Kubernetes without TLS"
      "set tls = true in the profile's [security] section")

/-! ## P.PrimaryKey: every table has a key -/

def tables (p : Platform) : List Table := p.database.tables.toList

/-- Generated from the rule "a table has a primary key" of `model/self/psm.tuml`. -/
abbrev KeyOk := Table.aTableHasAPrimaryKey

def keyOk (t : Table) : Option Diagnostic :=
  require (KeyOk t)
    (err t.id PlatformRule.PPrimaryKey s!"table {t.name} has no primary key"
      "mark at least one column as part of the primary key")

/-! ## P.Column: arrays and lengths are well formed -/

def columns (p : Platform) : List Column := (tables p).flatMap (·.columns.toList)

/-- Generated from the rule "arrays and lengths are sizes" of `model/self/psm.tuml`:
an array holds at least two values and is not part of a key; a length is on a
text and at least one character. -/
abbrev ColumnOk := Column.arraysAndLengthsAreSizes

def columnOk (c : Column) : Option Diagnostic :=
  require (ColumnOk c)
    (err c.id PlatformRule.PColumn s!"column {c.name}: an array holds at least 2 values and is not a key, and a length is on a text column and at least 1"
      "state the list's maximum (at least 2) and the text's length (at least 1) in the domain model")

/-! ## P.ForeignKey: every foreign key joins existing columns and tables -/

def tableNames (p : Platform) : List String := (tables p).map (·.name)

def keys (p : Platform) : List (Table × ForeignKey) :=
  (tables p).flatMap fun t => t.foreignKeys.toList.map fun f => (t, f)

def FkOk (p : Platform) (tf : Table × ForeignKey) : Prop :=
  tf.2.target ∈ tableNames p ∧ tf.2.column ∈ tf.1.columns.toList.map (·.name)

instance (p : Platform) (tf : Table × ForeignKey) : Decidable (FkOk p tf) := by
  unfold FkOk; infer_instance

def fkOk (p : Platform) (tf : Table × ForeignKey) : Option Diagnostic :=
  require (FkOk p tf)
    (err tf.2.id PlatformRule.PForeignKey
      s!"the foreign key {tf.2.id} refers to a table or column that does not exist"
      "refer to an existing table, from an existing column")

/-! ## P.SecretRef and P.SecretValue: secrets are declared, never written -/

def settings (p : Platform) : List (Component × Setting) :=
  p.deployment.components.toList.flatMap fun c => c.settings.toList.map fun s => (c, s)

def secretNames (p : Platform) : List String := p.security.secrets.toList.map (·.name)

def SecretRefOk (p : Platform) (cs : Component × Setting) : Prop :=
  (cs.2.secret.all fun n => (secretNames p).contains n) = true

instance (p : Platform) (cs : Component × Setting) : Decidable (SecretRefOk p cs) := by
  unfold SecretRefOk; infer_instance

def secretRefOk (p : Platform) (cs : Component × Setting) : Option Diagnostic :=
  require (SecretRefOk p cs)
    (err s!"{cs.1.name}.{cs.2.name}" PlatformRule.PSecretRef
      s!"setting {cs.2.name} of {cs.1.name} refers to a secret that is not declared"
      "declare the secret in the security section, or fix its name")

/-- Names of settings that hold credentials. -/
def credential (n : String) : Bool :=
  (n.splitOn "PASSWORD").length > 1 || (n.splitOn "TOKEN").length > 1
    || (n.splitOn "SECRET").length > 1 || n.endsWith "_URL"

def SecretValueOk (cs : Component × Setting) : Prop :=
  credential cs.2.name = true → cs.2.value = none

instance (cs : Component × Setting) : Decidable (SecretValueOk cs) := by
  unfold SecretValueOk; infer_instance

def secretValueOk (cs : Component × Setting) : Option Diagnostic :=
  require (SecretValueOk cs)
    (err s!"{cs.1.name}.{cs.2.name}" PlatformRule.PSecretValue
      s!"setting {cs.2.name} of {cs.1.name} holds a credential as a plain value"
      "refer to a secret instead of writing its value")

/-! ## P.Replicas: scaling bounds are consistent and respected -/

/-- Generated from the rule "replicas are a range" of `model/self/psm.tuml`. -/
abbrev ScalingOk := Platform.replicasAreARange

def scalingOk (p : Platform) : Option Diagnostic :=
  require (ScalingOk p)
    (err p.name PlatformRule.PReplicas
      s!"replicas {p.scaling.minReplicas} to {p.scaling.maxReplicas} are not a valid range"
      "use 1 <= min_replicas <= max_replicas")

def ReplicasOk (p : Platform) (c : Component) : Prop :=
  c.kind = .Service → p.scaling.minReplicas ≤ c.replicas ∧ c.replicas ≤ p.scaling.maxReplicas

instance (p : Platform) (c : Component) : Decidable (ReplicasOk p c) := by
  unfold ReplicasOk; infer_instance

def replicasOk (p : Platform) (c : Component) : Option Diagnostic :=
  require (ReplicasOk p c)
    (err c.name PlatformRule.PReplicas
      s!"{c.name} runs {c.replicas} replicas, outside {p.scaling.minReplicas} to {p.scaling.maxReplicas}"
      "start the service within the scaling bounds")

/-! ## The platform gate -/

/-- What the platform gate guarantees: the rules of `model/self/psm.tuml`
(step 28c). `RouteOk`, `FkOk`, `SecretRefOk`, `SecretValueOk` and
`ReplicasOk` only say which element breaks them. -/
def Spec (p : Platform) : Prop :=
  (∀ op ∈ operations p, AuthOk op)
  ∧ Api.routesAreDistinct p.api
  ∧ TlsOk p
  ∧ (∀ t ∈ tables p, KeyOk t)
  ∧ (∀ c ∈ columns p, ColumnOk c)
  ∧ Platform.foreignKeysJoinWhatExists p
  ∧ Platform.settingsNameDeclaredSecrets p
  ∧ Platform.credentialsAreNeverWritten p
  ∧ ScalingOk p
  ∧ Platform.servicesStartWithinTheScalingBounds p

/-- Every violation, security first. -/
def gate (p : Platform) : List Diagnostic :=
  report (operations p) authOk
  ++ byRule (Platform.credentialsAreNeverWritten p) (report (settings p) secretValueOk)
      (err p.name PlatformRule.PSecretValue "a setting holds a credential as a plain value"
        "refer to a secret instead of writing its value")
  ++ byRule (Platform.settingsNameDeclaredSecrets p) (report (settings p) (secretRefOk p))
      (err p.name PlatformRule.PSecretRef "a setting refers to a secret that is not declared"
        "declare the secret in the security section, or fix its name")
  ++ report [p] tlsOk
  ++ byRule (Api.routesAreDistinct p.api) (report (operations p) (routeOk p))
      (err p.name PlatformRule.PRoute "two operations answer the same method and path"
        "give each operation its own method and path")
  ++ report (tables p) keyOk
  ++ report (columns p) columnOk
  ++ byRule (Platform.foreignKeysJoinWhatExists p) (report (keys p) (fkOk p))
      (err p.name PlatformRule.PForeignKey "a foreign key refers to a table or column that does not exist"
        "refer to an existing table, from an existing column")
  ++ report [p] scalingOk
  ++ byRule (Platform.servicesStartWithinTheScalingBounds p)
      (report p.deployment.components.toList (replicasOk p))
      (err p.name PlatformRule.PReplicas "a service starts outside the scaling bounds"
        "start the service within the scaling bounds")

theorem platform_gate_sound (p : Platform) (h : gate p = []) : Spec p := by
  unfold gate at h
  simp only [List.append_eq_nil_iff] at h
  obtain ⟨⟨⟨⟨⟨⟨⟨⟨⟨hAuth, hVal⟩, hRef⟩, hTls⟩, hRoute⟩, hKey⟩, hCol⟩, hFk⟩, hScale⟩, hRep⟩ := h
  refine ⟨?_, ?_, ?_, ?_, ?_, ?_, ?_, ?_, ?_, ?_⟩
  · exact fun op hop => require_sound (report_sound hAuth op hop)
  · exact byRule_sound hRoute
  · exact require_sound (report_sound hTls p (List.mem_singleton.mpr rfl))
  · exact fun t ht => require_sound (report_sound hKey t ht)
  · exact fun c hc => require_sound (report_sound hCol c hc)
  · exact byRule_sound hFk
  · exact byRule_sound hRef
  · exact byRule_sound hVal
  · exact require_sound (report_sound hScale p (List.mem_singleton.mpr rfl))
  · exact byRule_sound hRep

end Qed.PlatformGate
