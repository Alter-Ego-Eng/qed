# Instances in common formats, schemas, and descriptors as models (step 38)

Asked by the maintainer on 2026-12-13. Objects of a model's classes should
be written to and read from the formats tools exchange (JSON, YAML, XML,
CSV), and each class should give a validation schema for them. With both,
the declarative languages of DevOps (Helm charts and values, Terraform,
GitLab and GitHub pipelines, `pyproject.toml` and PyPI metadata, Maven
`pom.xml`) become *metamodels written in qed*: their structure is a class
model drawn as a UML class diagram, a descriptor is an instance of it,
checked by the gate, and its file is printed by one generic serialiser
instead of a hand-written printer per format. Stereotypes and annotations
state what a format needs and the classes cannot say.

This gives step 30d (generation of Terraform, Helm, pipelines and packages)
and step 30e (lifting them) a common base. It also extends step 8e
(cartridges from metamodels): a DevOps cartridge becomes a metamodel, a
transformation from the platform model, and a format.

Plan:

- **38a. Instances.** Objects as values of a model: `The Pipeline build
  has: stages: (Test, Package), timeout: 30.`. The gate checks them
  against the classes: types, ranges, multiplicities, enumerations, rules.
  The IR already has a canonical JSON form for models; instances get one too,
  with the same rules (sorted keys, `null` for absent, qualified names), so
  that Rust and Lean agree on them byte for byte.
- **38b. Formats.** One serialiser and one parser per format, generic over
  the class model and deterministic: JSON, YAML (a safe subset: no anchors
  or tags), XML (elements, attributes, namespaces), CSV (one class per
  file, a header from the attributes, flat values only), and TOML, needed
  for Cargo and `pyproject.toml`. Each pair round-trips: parsing what was
  written gives the same instance, which a property test checks on every
  fixture. Reading reports errors with the element and the rule, like the
  gate, never a raw parser error.
- **38c. Schemas.** Each class model gives its validation schemas: JSON
  Schema (as the IR's own schema already is, step 32c), XSD for XML, and
  a CSV dialect description. They are generated, not hand-kept. Ranges,
  enumerations, multiplicities and simple rules become schema constraints.
  Rules a schema cannot state are listed in the schema's description, and
  the gate keeps checking them. The generated services validate their
  inputs with the same schemas.
- **38d. Serialisation stereotypes and annotations.** What the classes
  cannot say, typed by a profile metamodel (step 30a), so that a misspelt
  key is an error: the written name of an attribute (`apiVersion`,
  `runs-on`), whether an XML value is an attribute or an element, a
  namespace, a list written as a mapping keyed by an attribute (GitHub
  jobs, Helm values), the order of keys when a format's readers depend on
  it, a default left out when written, a value written as a string, and a
  CSV column format. One annotation per need. The serialisers read them;
  they never need code per format and model.
- **38e. DevOps metamodels.** Metamodels in `model/` for the languages
  step 30d targets, each drawn as a class diagram: GitHub Actions
  workflows, GitLab CI, Helm `Chart.yaml` and values, Kubernetes manifests
  (replacing the printer of `deploy-k8s` back to back, its output byte for
  byte the oracle), Terraform (HCL through its JSON syntax first),
  `pyproject.toml`, `pom.xml`. Each is checked by the official schema or
  linter where one exists (`actionlint`, `helm lint`, `terraform
  validate`, `mvn validate`) in CI, never locally at full size.
- **38f. Lifting.** Reading an existing descriptor gives an instance of its
  metamodel (38b), then step 30e lifts it into the deployment model. Parts
  outside the metamodel are kept as marked assumptions, never dropped.

Not planned: arbitrary templating languages (Go templates inside Helm
charts, Jinja). Charts are written from the instance; values files and
manifests are data, so a template engine adds nothing deterministic.

## Progress

- 2026-12-13: planned.
- 2026-12-18: 38a done, first as ink asked (step 49). Instances are written
  `The House Courtyard has:` with one value per line (a list by commas and
  `and`), in a model with their classes or in one that uses them; the IR
  package `Instances` (`model/self/instances.tuml`) holds the values as
  written, in the order of the class; links are written at either end. The
  Lean gate (`Qed/Gate/Instances.lean`, rules I.*) checks types, ranges,
  objects, multiplicities and required values, and evaluates every rule of
  the class on the instance, following the links; a rule it cannot evaluate
  is a warning. Patches add, replace and remove instances, and `Use House.`
  adds a used model. See [Instances](../guide/instances.md).
