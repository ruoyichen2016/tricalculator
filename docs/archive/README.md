# Historical Docs Archive

This directory holds completed sprint trackers, milestone design spikes, and phase snapshots kept for provenance. For current architecture, rules boundaries, and active operational docs, see [`ARCHITECTURE.md`](../../ARCHITECTURE.md), [`docs/TESTING.md`](../TESTING.md), and the active files in [`docs/`](../).

> Note: [`docs/M9_PACKAGING.md`](../M9_PACKAGING.md) and [`docs/M9_BETA_CHECKLIST.md`](../M9_BETA_CHECKLIST.md) remain in `docs/` because `scripts/package_release.py` copies them into release bundles.

## Phase 4 (P4) — Rule IR & Lowering Design Spikes

- [`P4_DECISIONS.md`](P4_DECISIONS.md) — Final P4 scope decisions (KIT runtime, Pathfinder 1e deferred, XPCOST dropped).
- [`P4_KIT0_DESIGN.md`](P4_KIT0_DESIGN.md) — P4-KIT-0 declarative KIT / STARTPACK import spike.
- [`P4_PRE2_PRETOTALAB_DESIGN.md`](P4_PRE2_PRETOTALAB_DESIGN.md) — Two-phase `PRETOTALAB` (`TotalBab`) evaluation timing design.
- [`P4_PRE3_SPELL_TYPE_DESIGN.md`](P4_PRE3_SPELL_TYPE_DESIGN.md) — `PRESPELLTYPE` / `PRESPELLBOOK` / `PRESPELLCAST` / `PRESPELLSCHOOL` design.
- [`P4_PSI1_DESIGN.md`](P4_PSI1_DESIGN.md) — Psionics semantic closure design (power points, manifester levels, DCs).
- [`P4_SPELL1_PRERESEARCH.md`](P4_SPELL1_PRERESEARCH.md) — Pre-research spike for spell/domain lowering.
- [`P4_TEMP1_DESIGN.md`](P4_TEMP1_DESIGN.md) — `TEMPBONUS` / `TEMPVALUE` active-state model design.

## Phase 5–7 (P5–P7) — Trials, Csheet, and Save-Envelope Spikes

- [`P5_KIT_RUNTIME_DESIGN.md`](P5_KIT_RUNTIME_DESIGN.md) — Frozen startup criteria for deferred KIT runtime expansion.
- [`P5_PATHFINDER_ASSESSMENT.md`](P5_PATHFINDER_ASSESSMENT.md) — Formal Pathfinder 1e standalone-profile assessment (superseded by the 3.5e variant layer in [`docs/PF35E_EXTENSION.md`](../PF35E_EXTENSION.md)).
- [`P5_PATHFINDER_TRIAL.md`](P5_PATHFINDER_TRIAL.md) — Pathfinder 1e technical trial log.
- [`P6_HTM_CSHEET.md`](P6_HTM_CSHEET.md) — Historical P6 HTM csheet differential note.
- [`P7_PROFILE_SAVE_ENVELOPE_SPIKE.md`](P7_PROFILE_SAVE_ENVELOPE_SPIKE.md) — Design spike for `SystemProfile` and `NativeSaveEnvelope`.

## Milestone 9 & Sprint Loop Trackers

- [`M9_PERSONAL_BUILDER.md`](M9_PERSONAL_BUILDER.md) — Milestone 9 personal builder scope record.
- [`M9_LOOP.md`](M9_LOOP.md) — Milestone 9 execution loop checklist.
- [`SPRINT_LOOP.md`](SPRINT_LOOP.md) — Completed L1–L3b sprint loop execution log.

## Historical Migration & Coverage Snapshots

- [`ARCHIVE_TEST_MAP.md`](ARCHIVE_TEST_MAP.md) — Mapping from the retired `reference/pcgen-rust-archive` 114 tests to the current workspace.
- [`DEEP_FIELDS.md`](DEEP_FIELDS.md) — Completed L3b deep-field aggregate oracle summary (legacy oracle scripts removed in `f5682c1`).
- [`TAG_TRIAGE.md`](TAG_TRIAGE.md) — Phase 0 tag-backlog triage snapshot.
- [`TAG_WORKLIST.md`](TAG_WORKLIST.md) — Post-P4 tag migration worklist snapshot (0 pending).
