Step 32f: changes are recorded as fragments, one file each in
`changes/unreleased/<section>/`, so parallel branches no longer edit the
same lines of `CHANGELOG.md`; `scripts/changelog.py` checks them (CI),
prints the joined `[Unreleased]` section and joins them at release. Steps
28 to 33 of the roadmap have their own pages in `docs/roadmap/`.
