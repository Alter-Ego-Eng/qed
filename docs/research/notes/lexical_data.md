# Lexical data for synonyms and language hints (step 37)

Checked 2026-12-18 for step 37 (declared synonyms, duplicate hints, hints
for refused phrases, verbs proposed from frames). Not legal advice: the
licences below are the publishers' own texts, read at their sources.

## Sources and licences

| Data | Licence | Redistribution | Conditions |
| --- | --- | --- | --- |
| [Open English WordNet](https://en-word.net/) ([repository](https://github.com/globalwordnet/english-wordnet)), yearly releases (2024, 2025, 2026) | [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/) | yes, modified or not, commercial use included | attribution; it derives from Princeton WordNet, whose notice it carries |
| [Princeton WordNet 3.0/3.1](https://wordnet.princeton.edu/license-and-commercial-use) | [WordNet licence](https://spdx.org/licenses/WordNet.html) (OSI-approved 2025) | yes, any purpose, without fee | keep the copyright notice and disclaimer on all copies; no use of Princeton's name in publicity |
| [VerbNet 3.x](https://verbs.colorado.edu/verbnet/) ([repository](https://github.com/cu-clear/verbnet)) | [VerbNet 3.0 licence](https://verbs.colorado.edu/~mpalmer/projects/verbnet/license.3.0.txt), "also applies to VerbNet 3.X" | yes, modified or not, any purpose, without fee or royalty | keep the copyright notice and disclaimer on all copies; no use of the University of Colorado's name in publicity; applications are asked to cite Kipper et al., *A Large-scale Classification of English Verbs*, LRE 42(1), 2008 |

All three allow what step 37 needs: a pinned, possibly reduced copy shipped
with qed's release or fetched by the install script, used offline. Each
copy keeps its notice in a `NOTICE` file next to the data, and the user
guide credits the sources; VerbNet's citation goes in the paper.

## Choices

- **Open English WordNet rather than Princeton WordNet.** It is maintained
  (yearly releases, open contributions), its licence is a standard one, and
  its GWA XML (WN-LMF) form is documented; Princeton's last release is 3.1
  (2011).
- **VerbNet only for 37d's proposals.** Its frames (`NP V NP`, `NP V PP.on
  NP`) propose a reading for an association from its ends' classes; the
  author still declares the verb. Pin the release (a tag or commit of the
  official repository), never a third-party mirror.
- **A reduced table, not the database.** qed needs lemmas, synsets of nouns
  and adjectives, and verb frames with their prepositions: a build step
  turns a pinned release into a small sorted table (deterministic, with the
  release's checksum), which hints read. The table, a derived work, keeps
  the notices.
- **Not committed to this repository** (the step's constraint): the install
  script fetches the pinned release, checks its checksum and builds the
  table; tests use a few hand-written entries instead of the data.

## As built (2026-12-19)

- `scripts/fetch-lexicon.sh` pins Open English WordNet's 2026 edition
  (`english-wordnet-2026.xml.gz`, WN-LMF) and VerbNet 3.4 at commit
  `ae8e9cfdc2c0d3414b748763612f1a0a34194cc1` of the official repository,
  with the VerbNet licence text, each by SHA-256. It runs
  `scripts/build-lexicon.py`, which reads the XML with the standard parser
  (no external entity or DTD loaded) and writes a sorted, tab-separated
  table: 130 852 word senses, 1 132 verbs with irregular forms, 85 693
  hypernym links, 6 182 antonym pairs, 579 VerbNet classes and their 1 941
  frames (`NP:Agent V NP:Theme PREP:in|on NP:Location`). Subclasses carry
  their parents' frames.
- WordNet gives irregular forms without saying which is the participle
  (`write`: `wrote`, `written`), so passives read irregular participles
  from a list written in qed instead; the table is for hints only.
