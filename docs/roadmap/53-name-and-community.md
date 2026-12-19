# Name, identity and community (step 53)

Asked by the maintainer on 2026-12-19. The questions were:
- should the project keep the name qed, which other projects already use on
  GitHub and crates.io?
- should the crates have names that explain themselves, as if they were
  independent projects?
- how should building a community and spreading adoption become part of the
  plan?

## What the project is, in one sentence

The maintainer's summary: a deterministic (not LLM-driven), natural-language
driven, collaborative framework. Kept, with one addition and one nuance:

- **Verified** belongs at the centre. Nothing reaches code until the Lean
  gate has accepted the model; determinism makes the result repeatable,
  the gate makes it trustworthy.
- **Deterministic, with or without an LLM.** An LLM is welcome as a
  proposer of patches, like a person; it never writes the output. The
  opposition is not "against LLMs" but "nothing generated is guessed".
- **Natural language** is controlled: one spelling per construct, read by a
  deterministic parser, readable by people who do not program.
- **Collaborative**: people, LLM agents and tools change one model through
  patches, reviewed as sentences and diagrams.
- **Any engineering target**: hardware, embedded C, Rust, WebAssembly,
  services and their deployment, from the same model.

Tagline proposal: *Write it plainly. Prove it. Generate it.* Or, longer:
*one model in plain language, proved before anything is generated, generated
the same way every time.*

## The name

Facts checked on 2026-12-19:
- crates.io: `qed` is taken ("compile-time assertions", about 98,000
  downloads).
- GitHub: the most starred `qed` repositories are in formal methods:
  `stubbi/qed` (a proof registry), `teorth/QED` (an interactive proof
  text), `sdiehl/zero-to-qed` (an introduction to Lean 4). The 1994 QED
  Manifesto (formalised mathematics) also carries the name.

The risk is less legal than practical: "qed" cannot be found by a search,
and it collides with the formal-methods community this project wants to
reach (Lean users). That the name tells only part of the story matters
less: a tagline tells the rest.

Decision proposed: **keep `qed` as the command** (short, typed all day, and
printed when the gate passes) and the trust-by-design motto, and **give the
project a distinctive name**, as ripgrep installs `rg`.

Criteria for the name:
- unique on crates.io, npm, GitHub, the VS Code marketplace, and free as a
  domain;
- easy to say in English, Italian, French and German;
- tied to the meaning (proof, plain language, making);
- free of registered trademarks in software (EUIPO and USPTO, Nice classes
  9 and 42), checked before any announcement.

Candidates, checked on 2026-12-19 (crates.io, npm, GitHub repositories with
exactly that name, DNS of `.com`, `.dev`, `.org`, `.io`; no answer from DNS
does not prove a domain is free):

| Name | Meaning | crates.io | npm | GitHub | Domains without DNS |
| --- | --- | --- | --- | --- | --- |
| **Demonstra** (recommended) | Latin "show! prove!", from *quod erat demonstrandum*: the lineage of qed, the proof, and showing models to people | free | free | none | .com, .dev, .io |
| Verbwright | a maker (wright) of words: plain language that builds | free | free | none | .dev, .org, .io |
| Saywright | what is said is built | free | free | 6, tiny | .dev, .org, .io |
| Plainwright | plain language, made into systems | free | free | 3, tiny | .dev, .org, .io |
| Qedra | qed kept, with a stem of its own | free | free | 5, tiny | .dev, .org |

Rejected because taken or crowded: Veridict, Writ, Tessera, Concordat,
Attest, Lucid, Quorum (crates taken); Dictum, Sayso, Proofread, Sentio
(dozens of repositories of that name).

Why Demonstra: it keeps the story of qed (the command still prints `qed`
when the gate passes: *demonstra… qed*), says proof and showing at once
(the review pages, the diagrams), reads the same in the languages of the
maintainers, and is free everywhere checked. Its weak point: "demo" may
suggest a demonstration tool; the tagline answers that.

Preference of the maintainer (2026-12-19): Qedra, then Saywright (hard to
say in talks and pitches).

Trademark search, 2026-12-19 (not legal advice; a professional clearance
search is still needed before filing):

| Register | Qedra | Saywright |
| --- | --- | --- |
| USPTO (tmsearch, word marks, live and dead) | none; nearest QEDRX, dead (class 42, QED Solutions) | none |
| TMview (EUIPO, national EU offices, UKIPO, WIPO designations) | QEDRA CEYLON SPICES, registered, UKIPO UK00004401243, classes 3 and 30 (cosmetics, spices): different goods, no conflict | none |
| In use, unregistered | **Qedra (qedra.ai): AI agents for accounting firms (Australia), early access** | none found |

Reading: no registered mark blocks Qedra in software (classes 9 and 42),
but qedra.ai is an AI software product under the same name, in use. Use
gives it rights in its market (common law in Australia, the UK and the US),
it may file at any time, and it will compete for searches. Both being "AI
software" makes confusion arguable even though the markets differ. Saywright
is clear everywhere checked.

Short names screened on 2026-12-19 (the maintainer prefers short ones):
twenty names of four to six letters against crates.io, npm, GitHub,
DNS and live USPTO marks; the survivors against TMview.

| Name | Registries | Marks | Verdict |
| --- | --- | --- | --- |
| Qedo ("keh-doh", rhymes with credo) | crate, npm free; 3 tiny repos; qedo.dev without DNS | USPTO none; QEDO registered in China, class 9 (Shenzhen company, 2019); **QODO live in the US, classes 9 and 42 (Codium Ltd., AI coding tools)** | one vowel from an AI coding product: confusable, avoid |
| Quodi (from *quod*) | all free | QUODIT registered at EUIPO and UKIPO, classes 35 and 42; QUODIGI filed in Italy 2026, classes 9 and 42; also near Qodo | crowded, avoid |
| Tumli (from tuml) | all free, no repos; .dev and .io without DNS | no TUMLI mark; nearest TUMLIN (wine, Italy) and TUMLIS (ended, US) | clear; meaning obscure outside qed |
| Sayto, Saydo | crate, npm free | USPTO none | dozens of repos (Saydo); not checked further |
| Qeda, Certo, Axio, Veri | crates taken | live marks in classes 9 or 42 | rejected |
| Probo, Plano, Edra, Tuma, Provo, Verbo, Dicta, Dimo, Sayit | npm or GitHub taken, or live marks | | rejected |

Third round, 2026-12-19: Italian and Latin words (proof, said, therefore)
and coined two-syllable names with hard consonants.

| Name | Registries | Marks (USPTO live; TMview) | Verdict |
| --- | --- | --- | --- |
| Dunque ("so, therefore", the word before a conclusion) | crate, npm free; 3 tiny repos; .dev and .io without DNS | none in software: fashion and wine (Germany, Switzerland), a grey "dunque" logo in Italy for class 35, an ended Brazilian class 42 | clear; hard for English speakers to say ("DOON-kweh") |
| Dekta | crate, npm free; 7 tiny repos; .dev and .io without DNS | "D DEKTA" registered in Argentina 2026 (classes 35, 40, 42); a Turkish figurative mark in 42; DEKTAK (Bruker instruments, class 9, EU) | usable outside Argentina, some risk |
| Detto ("said") | crate free, npm taken | no live software mark; DETTO FATTO is RAI's (class 9, Italy) and a well-known TV show | crowded in Italy |
| Tekto | crate, npm free | TEKTO at EUIPO in class 9 (registered) and Tekto filed 2026 in 9 and 42 | blocked |
| Quindi | crate, npm free | "Quindi Production AI Agent" at EUIPO, classes 9 and 42 (2025) | blocked |
| Dixi, Fatto, Tesi, Ecco, Segno, Certa, Saldo, Zedo, Provi, Lemmo, Vekta, Kesto, Kudo, Nodo, Sigillo | npm or crate taken, crowded GitHub, or live software marks | | rejected |

**Decision, later on 2026-12-19:** the project is published as **Qedra**:
package names (crates `qedra-*`, the main crate `qedra`, the VS Code
extension, the Claude Code plugin and marketplace, the Gemini extension),
release archives, the site's title and the README. **qed** stays the
nickname, the command (`qed`), the MCP server, the library names in code
(`qed_model`, …) and the language's word for an accepted change. No mark
is filed for now (qedra.ai uses the name unregistered, in accounting).

Earlier decision, same day, now replaced: the project keeps the name qed for now; no
filing or rename while nothing is paid for. Kept for later, in this order:
1. **Qedra**, if a mark can be filed early (EUIPO, classes 9 and 42;
   watch qedra.ai, which uses the name unregistered);
2. **Tumli**, clear everywhere checked.
Before choosing either, run the checks again: registers, crates.io, npm,
GitHub and domains change.

Still to do before the decision:
1. a trademark search (EUIPO, USPTO, WIPO Global Brand Database) for the
   chosen name in classes 9 and 42;
2. registering the domain and reserving the names on the same day: GitHub
   organisation, crates.io (empty placeholder crates are discouraged:
   publish the first real crate instead), npm, VS Code publisher name;
3. the rename itself, while it is cheap: nothing is published yet, the VS
   Code extension is not on the marketplace, ink is the only user. The
   command, `.tuml`, the language name (tuml) and the IR stay.

## Crate names

Two tiers (completing step 52):
- **Libraries useful without the framework get plain, descriptive names
  without the brand**, so people find them by what they do and arrive at the
  project through them: the canonical JSON serializer, `serde-tuml`, the
  controlled-language parser, the lexicon, the frontends for existing
  languages (C, Python, Rust).
- **The core keeps one brand prefix** (IR, gate bridge, harness, lowering),
  since those parts only make sense together.
- **Cartridges follow a public convention**, `<brand>-cartridge-<lang>-<stack>`,
  so cartridges by others look part of the ecosystem (step 50).

## Community and adoption

1. **Identity**: the name, tagline, a logo, the site (the generated
   documentation is already on Pages), one recognisable diagram of the loop.
2. **The first fifteen minutes**: one-command install (cargo, release
   binaries, a container), a tutorial from a model to a running embedded
   program and a Rust service, a playground in the browser (the parser and
   the gate's Rust side compiled to WebAssembly).
3. **Contributors**: CONTRIBUTING, a code of conduct, "good first issue"
   labels, cartridges and lexicon classes as the easy first contributions
   (data, not core code), written governance and a decision record
   (`docs/paper/notes.md` already records decisions).
4. **Evidence**: the benchmarks published with their protocols (faults,
   phrases, gate, SWE-bench, VerilogEval), the paper, case studies (ink when
   it may be named).
5. **Audiences, in order**: embedded and safety-critical engineers (the
   first audience: MISRA, Frama-C, formal hardware proofs); Rust
   developers; Lean and formal-methods people; model-driven engineering
   research (MODELS, ECMFA). Each gets posts and talks in its own venues.
6. **Measures**: installs, stars, external cartridges, contributors, issues
   answered within a week; reviewed each quarter.

Releases, publishing crates and the VS Code extension, and any public
announcement stay decisions of the maintainer.
