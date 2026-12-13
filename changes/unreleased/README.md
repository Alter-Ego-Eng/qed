# Unreleased changes

One file per change, so that parallel branches never edit the same lines of
`CHANGELOG.md` (roadmap step 32f): `changes/unreleased/<section>/DATE-slug.md`,
with `<section>` one of `added`, `changed`, `deprecated`, `removed`, `fixed`,
`security`, holding the text of one list item. `scripts/changelog.py --check`
checks them (CI), `--print` shows the joined `[Unreleased]` section, and
`--release VERSION` joins them into `CHANGELOG.md` and deletes them.
