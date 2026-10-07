# Plan 02 — Data Versioning: the repository status is explicit and evidence based

> **Status: COMPLETE (2026-10-07).** Collection manifests record seeds, revisions, toolchain, configuration, row counts, and hashes, and an immutable content-addressed dataset registry with register/verify commands is implemented.

**Goal:** State the current implementation and evidence boundary for data versioning.
**Builds on:** [00](../../00-scope-and-traceability.md) — the project is supervised 4×4 2048 policy learning, and framework evaluation is a separate research track.

---

## Decision and evidence

**Run provenance and dataset versioning are implemented.** A dataset ID is `SHA-256("2048-action-policy-v2\n<training sha256>\n<metadata sha256>")`, so identical bytes always map to one ID. `data-collector register` validates the table and sidecar, optionally cross-checks a collection manifest (both digests and the row count must match), and writes `<registry>/entries/<id>.json` once (`create_new`, then read-only); re-registering identical bytes is a no-op. `data-collector verify-registry` re-hashes every file, recomputes the ID from the recorded digests, re-validates the table, and fails on any mismatch.

## 1. Purpose

Reproduce any dataset from code + seed. No enterprise VNum/ChangeLog.

## 2. Scheme

A reproducibility record should include source revision, dependency revisions, configuration, seeds, output row count, and content hashes. The collection manifest records this metadata; `data-collector register` then pins the bytes under a content-hash dataset ID (immutable registry entry), and `verify-registry` re-checks them.

```bash
git rev-parse HEAD          # → abc1234… — pin this
sha256sum 06-Data/03-Storage/*.csv  # verify after fetch
# reproduce:
cargo run -- data-collector collect --seed 42 --n-games 10000  # exact output also depends on pinned dependencies/configuration
```

The split command partitions whole games chronologically; grouped CV preserves game groups but does not itself impose time order. File hashes are stored in collection manifests.

## Implementation Record

- Collector manifests include source revision when Git metadata is available, the AutoML pin, `rustc --version`, the `Cargo.lock` SHA-256, configuration, seed derivation/range, seed-file digest when used, row count, runtime, and SHA-256 for training and metadata files.
- `src/registry.rs`: content-addressed IDs, immutable entries, catalog, and verification. Tests: `registers_idempotently_is_content_addressed_and_detects_tampering` (idempotent registration, distinct bytes get distinct IDs, read-only entries, tampering with a registered file and a forged entry name are detected) and `collection_manifest_must_match_registered_files`.
- Smoke `reports/data_pipeline_smokes/2026-10-07/`: three datasets (random CSV, its Parquet copy, a policy-trajectory CSV) registered, re-registration reported unchanged, `verify-registry` verified all three.
- Limits: the registry stores hashes and paths, not data bytes; a changed or deleted file is detected, not recoverable. Entry fields other than the digests (paths, row counts, notes) are checked against the files but are not themselves hash-protected.

---

## Verification (definition of done)

1. `test -f plans/06-Data/03-Storage/02-data-versioning.md` exits 0.
2. `grep -q '^# Plan 02 — ' plans/06-Data/03-Storage/02-data-versioning.md` exits 0.
3. `grep -q '^> \\*\\*Status:' plans/06-Data/03-Storage/02-data-versioning.md` exits 0.
4. `grep -q '^\*\*Goal:' plans/06-Data/03-Storage/02-data-versioning.md` exits 0.
5. `grep -q '^## Decision and evidence$' plans/06-Data/03-Storage/02-data-versioning.md` exits 0.
6. `grep -q '^## Open questions$' plans/06-Data/03-Storage/02-data-versioning.md` exits 0.
7. `grep -q '^## Later$' plans/06-Data/03-Storage/02-data-versioning.md` exits 0.
8. `bash /Users/evintleovonzko/Documents/works/kolosal/planout2/v2-ai-express/.claude/skills/writing-planout-plans/check-plan.sh plans/06-Data/03-Storage/02-data-versioning.md` exits 0.

## Open questions

- Register the 20,000-game corpus when its collection finishes (`data-collector register --manifest ...`) and retain its bytes with the registry entry.

## Later

- **Complete the remaining research or implementation work recorded above.** It stays deferred until its prerequisites, compute budget, and measurable acceptance evidence are available.
