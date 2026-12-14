# Refactoring and reversible changes (step 40)

Asked by the maintainer on 2026-12-14, during step 35. qed already has some
of the pieces. A patch can move declarations between models (`Move … to
M.`). The review finds renames and moves in a patch that only adds and
removes, and folds the elements that follow them under one sentence. The
hazards flag changes that touch stored data or interfaces. But a rename is
still written as a remove and an add, by hand, for every element that
mentions the old name. Nothing proves that a restructuring keeps the
model's behaviour. No patch can be undone except by writing its opposite by
hand. And the services refuse to start on an older database, because
migrations do not exist yet (`docs/guide/services.md`, "Limits today").

This step gives qed refactorings: named, parameterised operations on the
model that keep its behaviour, update everything that depends on the
element changed, and come with their inverse. Every change qed makes is
reversible, refactoring or not: each patch has an anti-patch, and each
change to stored state has its anti-migration.

## Principles

- **At model level, with the whole impact.** A refactoring is a patch
  operation on the model, never a text edit of generated code. It updates
  every reference to the element changed: rules, guards, effects, derived
  values, queries, operation bodies, requirements, stereotypes, profiles,
  sessions, fixtures, and the models that import the one changed (step 32).
  Generated code, schemas, documents and API descriptions follow by
  regeneration. Code lifted from existing projects (step 19, `qed lift`)
  follows through the trace links.
- **Behaviour preserved, and proved where possible.** Each refactoring
  states its preconditions (as in Opdyke's thesis and Roberts' analysis of
  refactorings). The patch is refused with a structured diagnostic when
  they do not hold: a name already taken, a rule that would read an
  attribute the class no longer has, a call whose arguments cannot be
  adapted. The Lean gate checks that the refactored model is well formed.
  For the refactorings that are pure renamings or moves, it also checks
  behaviour equivalence: the model before and after agree up to the
  renaming, on structure, state machines, rules and operation bodies. Where
  equivalence is not decidable, the conformance tests derived from the
  model (`qed conform`) are run against both versions.
- **Reversible.** A patch carries what is needed to invert it: the removed
  declarations in full, the previous values, the old names. `qed invert
  PATCH` prints the anti-patch, and `qed apply` applied to the anti-patch
  restores the model byte for byte (canonical print). This holds for every
  patch, refactoring or not. Tests check the round trip `apply; apply
  (invert)` on every session and every patch of the repository.
- **Stored state too.** When a change touches what is stored (a class, an
  attribute, a type, a range, an enumeration value, a life cycle), the
  cartridge of the store generates a migration *and* its anti-migration from
  the same model difference. The pair is checked by running both against a
  real database in the end-to-end tests, data included. Examples: SQL
  migrations for PostgreSQL; Alembic revisions with `upgrade` and
  `downgrade` for SQLAlchemy services; Liquibase changesets with
  `rollback` for Java services; Flyway with undo scripts. A change that
  loses data (removing a column, narrowing a range) gets an anti-migration
  that restores the data from a kept copy, or the gate refuses it until the
  model says how the data is kept (a review hazard, 🗄).

## Plan

- **40a. Anti-patches.** Every patch operation gets its inverse: `Add` and
  `Remove`, `Replace` with the previous declaration, `Move` back. `qed
  invert` prints the anti-patch; `qed apply --record` keeps it next to the
  patch; `qed revert` applies it. The change loop (`qed change`) records
  each accepted patch and its anti-patch in the session, so any step can be
  undone. Round-trip tests run on every patch in `model/patches/`,
  `model/sessions/` and the benchmarks.
- **40b. Rename and move anything.** Refactorings that write themselves as
  patch operations: `Rename the attribute item count of Order to
  quantity.`, `Rename the state Programmed of Pump to Ready.`, `Rename the
  class Order to Purchase.`, the same for enumeration values, events,
  operations, parameters, queries, rules, associations, interfaces, models
  and packages. `Move the class Address to Customers.` exists for
  declarations between models; it is extended to attributes between
  classes along an association (Move Field / Move Method), with the
  navigation rewritten where the attribute is read. Each rename also
  updates the requirements' references, the profiles' bindings, the
  stereotypes of step 39 and the descriptions that name the element
  (marked as such, never by matching words in prose; see "No reliance on
  canonical wording").
- **40c. Hierarchies.** Pull up and push down attributes, operations,
  rules and transitions (`Pull the attribute total up to Document.`);
  extract a superclass from classes that share attributes and operations;
  extract an interface from the public operations of a class (`Extract an
  interface Payable from Invoice with the operations pay and refund.`);
  extract abstract declarations (an abstract operation in the superclass,
  its bodies kept in the subclasses); collapse a hierarchy; replace
  inheritance with an association (delegation) and the reverse. The gate
  checks that what is pulled up is defined for every subclass and that what
  is pushed down is not read through the superclass.
- **40d. Signatures.** Change an operation's signature: add a parameter
  with a default value written into every call, remove an unused one,
  reorder, rename, change a type where every call can be adapted (an
  integer range widened). The same for events and their parameters, with
  the transitions that read them updated. Introduce a parameter object from
  parameters that travel together.
- **40e. Packages and dependencies.** Split a model or package, merge two,
  move a group of declarations, and break a dependency cycle. qed finds
  the cycle in the import graph (step 32) and proposes the smallest set of
  declarations to extract into a new shared package (the common part both
  sides read), or to invert through an interface (dependency inversion).
  Each proposal comes with the patch that does it.
- **40f. Inside behaviour.** Extract a value into a derived value or an
  operation (Extract Method), inline it back, replace a repeated
  condition with a named rule, decompose a state into substates and the
  reverse, extract a sub-machine, merge equivalent states (bisimilar ones,
  checked by the gate), replace an enumeration attribute that drives
  conditions with subclasses or states, encapsulate a list (operations to
  add and remove instead of setting it).
- **40g. Finding them.** Smells found in the model, each proposing the
  refactoring that removes it: duplicated rules or conditions, classes
  that share most of their attributes, long parameter lists, feature envy
  (rules that read another class more than their own), dead elements, and
  cycles. The proposals rank by the impact set (how much they touch) and
  are offered by the editor (code actions of `qed lsp`) and the MCP server
  (a `refactor` tool), so an agent applies a named refactoring instead of
  writing a long patch. That costs fewer tokens and cannot break behaviour.
- **40h. Migrations as models.** The difference between two model versions
  is lowered (as in `crates/mda`) to a migration plan in the platform
  model: create, alter, rename (a rename stays a rename in the database,
  never a drop and an add), backfill, drop. The plan follows the
  expand-and-contract pattern when the profile asks for zero downtime
  (step 30): add the new column, write both, backfill, read the new, drop
  the old, each phase reversible. Cartridges print it: SQL for PostgreSQL
  (`sql-postgres`), Alembic for Python services, Liquibase for Java, and
  the generated services check the schema version at start and apply
  pending migrations. The anti-migration is generated from the inverse
  difference; the gate refuses a migration without one, and the review
  shows both.
- **40i. Review.** The review names refactorings as such ("🟦 extract the
  superclass Document from Invoice and Quote"). It shows the impact
  (elements, generated files, stored data, interfaces) and the anti-patch.
  A refactoring that only renames or moves is badged as behaviour-preserving
  when the gate proved it.

## Sources

Literature to read in `docs/research/` before the design is fixed (own
notes, open-access links only):

- W. Opdyke, *Refactoring Object-Oriented Frameworks* (PhD thesis,
  University of Illinois, 1992): preconditions that keep behaviour.
- D. Roberts, *Practical Analysis for Refactoring* (PhD thesis,
  University of Illinois, 1999): postconditions, composing refactorings.
- M. Fowler, *Refactoring* (2nd edition, 2018): the catalogue (book, to
  obtain).
- T. Mens and T. Tourwé, "A Survey of Software Refactoring", IEEE TSE 2004.
- G. Sunyé et al., "Refactoring UML Models", UML 2001; model refactoring
  with graph transformations (Henshin, EMF Refactor).
- The Eclipse JDT refactorings and the Language Toolkit (LTK): each
  `Change` returns its undo change when performed, refactorings check
  initial and final conditions, and a preview shows every file touched.
  IntelliJ IDEA's and rust-analyzer's refactorings for the catalogue of a
  current IDE.
- Database refactoring: S. Ambler and P. Sadalage, *Refactoring Databases*
  (book, to obtain); expand and contract (parallel change); Liquibase
  rollback, Alembic downgrade, Flyway undo.
- Bidirectional transformations and lenses, for anti-patches that are
  exact inverses.

## Relations

Step 32 (modularity: imports and packages) is the ground of 40e. Step 30
(operations) runs migrations in deployments and rolls them back. Step 33
names reversible migrations as a quality attribute. Step 39 adds
stereotypes that renames must follow. Step 19's trace links let refactorings
reach lifted code.

Kept out: refactorings applied to generated code directly (they are model
refactorings or nothing), and migrations written by hand in the generated
services.
