# Gladius architecture

Gladius is a rolling D&D 3.5 rules workbench. Local raw and accompanying rule prose are the semantic authority. Imported machine tags are evidence, not an oracle when they contradict the feature text. There is no native-save migration or backup branch. Day-to-day verification is targeted tests; CI runs the full in-repo suite and an optional full-data job (see `docs/TESTING.md`).

The central question is: **what acquired rule allows this character to perform this operation at this time?** Numerical availability, chronological qualification and encounter execution are separate answers.

## Boundaries

```text
RAW files + source locations + conflict decisions
                    ↓ import / native rules
             CompiledRulePack
                    │
Class frames + acquisition history ──→ historical projections ──→ qualification audit
                    │
                    └──→ current projection ──→ CharacterSnapshot / spell catalog
                                      │
Current preparations + encounter state + operation request
                                      ↓
                           operation plan / preview
                                      ↓
                     revalidate + atomic state transition
                                      ↓
                      ordinary forms / reports / CLI
```

| Responsibility | Implementation | Boundary |
|---|---|---|
| Source ingestion | `pcgen-import` (`books/`), `pcgen-ir` (`rulepack/`) | Read modular RAW TOML books/profiles (and legacy `.pcc`/`.lst`), lower vocabulary, retain source provenance. No runtime source-text interpretation. |
| Native rules | `data/books/`, `data/profiles/*.toml`, `CompiledRulePack` | Self-contained RAW tables, predicates, casting policies, data-driven `bonus_feat_tracks` (`BonusFeatTrack`), features and explicit pending mechanics. Canonical structured `pcgen-rust/rules/v2` fingerprinting (zero `Debug` formatting) and versioned `.gladpack` snapshots (`GLADPK02`). No character state. |
| Acquisition inputs | `core::advancement`, `core::build`, `CharacterDraft` | Ordered class frames and skill/feat/spell/choice/evidence events. No stored derived bonuses. |
| Projection and qualification | `core::build`, `engine::build`, `engine::progression`, `engine::effects` | Reconstruct the relevant time and evaluate shared rule predicates. Never infer historical acquisitions from final totals. |
| Operations | `engine::execution`, `magic`, `class_resources`, combat/effect resolvers | Read current resources, preview, revalidate, return a new state. No browser-owned resource balances. |
| Storage and presentation | `pcgen-builder`, `pcgen-web`, CLI/output | Persist inputs and render engine results. No second UI rules engine. |

Existing crates are sufficient. Formula evaluation remains in `pcgen-formula` (verified by 5 unit tests plus the 19-test pure-`std` `tests/formula_eval.rs` integration/boundary/randomized-property suite, 24 total); the engine depends on domain types rather than importer/IR internals. Core compiler, encounter state, and evaluator entry points are organized as cohesive module directories: `pcgen-core/src/class_play/` partitions the 346-field `ClassPlay` encounter state across top-level `revision` plus 10 cohesive domain sub-structs (`scene`, `combat`, `martial_stealth`, `arcane`, `bard`, `divine`, `spirit`, `psionics`, `draconic`, `companions`) while preserving 100% flat 344-key JSON wire compatibility via `#[serde(flatten)]` serialization and a macro-generated zero-buffering `MapAccess` deserializer (`define_play_section!`) that retains native integer-keyed maps (`BTreeMap<u32, _>`), duplicate-key rejection, and strict `deny_unknown_fields` (including skipped fields), `pcgen-ir/src/rulepack/` splits lowering and `parse_predicate` across predicate-family submodules (`rulepack/predicate/`), `pcgen-import/src/books/` splits RAW TOML schema, validation, migration, shared `SupersessionIndex` resolution, and domain lowerers (`lower_{entities,world,magic,classes}`), and `pcgen-engine/src/` splits its core subsystems into cohesive module directories — `engine/` (lifecycle, domain helpers, and the staged `evaluate/` snapshot pipeline), `combat/` (12 files; `weapon_hit_with_delivery` decomposed into 7 phases), `magic/` (10 files; `cast_preview_domain_payment` phased across validation, metamagic, and effects), `effects/` (12 files; `apply_effects_with_index` and exhaustive `predicate_leaf_holds` decomposed across state, index, skills, bonuses, choices, seed, execution, and predicate families), `warlock_blast/` (6 files), `spell_defenses/` (8 files), and `build/` (6 files; `audit_build` split into requirements, skills, feats, spells, and retraining) — with every decomposed function kept `<= 200` LOC and zero production `.unwrap()`. An internal dev-only crate `pcgen-test-support` (`publish = false`, feature-gated `default` → `pcgen-core`/`pcgen-ir`, `import` → `pcgen-import`, `engine` → `pcgen-engine`) shares `RawRecord` fixtures, testdata lookup, and `OnceLock` profile/engine singletons across `pcgen-ir` (`ir_lowering`), `pcgen-import` (consolidated from 13 to 2 integration binaries: `import_suite` + `toml_books`), and `pcgen-engine` (`engine_rules`, `predicates`, domain-split `class_registry/`, and standalone case suites) without relaxing production or `pcgen-ir` dev-dependency boundaries. `Engine` encapsulates its `Arc<CompiledRulePack>` privately (`Engine::new`, `Engine::from_arc`, read-only `Engine::pack()`, shared `Engine::pack_arc()`, ownership recovery via `Engine::into_pack()`) and caches `PackEffectIndex` per `Engine` in a `OnceLock<Arc<PackEffectIndex>>`, preventing in-place mutation from staling derived indexes while eliminating whole-pack clones across `pcgen-builder` (`create_draft_with_engine`), `pcgen-cli`, and `pcgen-web`. Embedded JSON rule/case catalogs (`native_powers`, `item_casting`, extreme `cases`, and MinMax builds/expectations) are parsed once into process-wide `OnceLock` caches. Class bonus feat slot progressions are driven from RAW TOML (`ClassDefinition::bonus_feat_tracks`) and queried through `CompiledRulePack`/`Engine` rather than duplicated as hardcoded level tables across engine and web layers. `web::rules::RuleStore` caches rule engines. CLI evaluation and builder commands default to the self-contained RAW TOML profile (`data/profiles/wotc_official.toml`); the built-in 2-class `demo_engine()` is isolated behind explicit `--demo` / `demo` opt-in and is never silently used as a fallback. Native changes retain source-qualified identities and referenced raw locations.

## One class history, explicit acquisition order

`CharacterDraft.advancement` is the only writable class-level history. Each `AdvancementFrame` is a character level and contains one or more lanes; `class_levels()` is a derived summary. Actual class level, advanced casting level, caster level and initiator level are different quantities.

`build_history` records original scores/alignment, a declared `recorded_through` level, and ordered `BuildEvent` inputs:

- skill rank increments;
- feat acquisition and explicit feat retraining;
- learned spells bound to a casting track;
- class choices and prerequisite evidence;
- level-up ability increases.

Class entry is checked against the end of the previous character level. Feats are checked after the current class level and only the acquisitions preceding that feat. Moving an event within a level can therefore change its qualification result. Retraining does not rewrite the earlier event; unresolved original-acquisition requirements and dependencies produce a ruling requirement.

`build_at(level, event_limit)` strips final skills, feats, choices, spells, current equipment and encounter state before reconstructing the requested point. Current preparations are excluded. `materialized()` produces the current projection and preserves current equipment, preparations and encounter resources. Projections carry no history, preventing recursive evaluation. Repository loads and rolling replacements refresh the projection; engine evaluation and casting also project explicitly at their boundaries. Legacy flat selection fields are only a current projection when a history is present, never evidence of earlier qualification.

Missing history is **Missing Evidence**, not an invented acquisition schedule. PCG import creates no history. The Build form starts an explicit history only from user-entered original scores and existing class frames; it warns that final selections are replaced by recorded acquisitions. Structurally invalid events cannot be projected, while reconstructible but rule-invalid builds can be saved for correction.

The ordinary Build form edits single-lane class frames. Existing gestalt calculations remain in the engine; the new form refuses to silently flatten a multi-lane build. Skill-point budgets and gestalt progression remain centralized in `engine::progression`; `engine::build` audits per-level skill-point budgets (permanent level-`n` INT, class/cross-class costs, racial bonuses, and Gestalt max-of-lanes) alongside skill rank caps, cumulative ordinary/pool feat slot quotas, modeled spontaneous known-spell quotas, and counterfactual feat retraining dependency checks.

## Decisions and evidence

`RuleDecision` carries a level, subject, status, explanation and source. The common statuses are:

| Status | Meaning |
|---|---|
| Satisfied | This particular check has supporting inputs. |
| Failed | Recorded inputs violate the checked rule. |
| Missing Evidence | Required history or external evidence is absent. |
| Needs Ruling | Interpretation or a retraining dependency needs explicit adjudication. |
| Not Implemented | The relevant automatic check or resolver is unavailable. |

Structured engine failures use `pcgen_engine::{EngineError, EngineResult}` (`crates/pcgen-engine/src/error.rs`), which maps every variant exhaustively via `EngineError::decision_status() -> DecisionStatus` (`Failed`, `MissingEvidence`, `NeedsRuling`, `NotImplemented`), converts from `FormulaError` and `RationalError`, and provides a `From<EngineError> for String` bridge for legacy callers. Mainline `EngineError` / `EngineResult` adoption spans `magic/`, `execution.rs`, `class_play.rs`, and `class_resources.rs` (67 functions — direct `EngineResult` APIs, typed `*_checked` cores, and semantic internal helpers) alongside `spell_saves`, `cases`, `minmax_cases`, `item_casting`, `native_powers`, `targeting`, `spell_features`, and internal validators in `combat/`, `warlock_blast/`, and `spell_defenses/`, verified by `tests/engine_error.rs` (11 tests).

The audit never equates an available snapshot with a legal build. Chronology, per-level skill-point budgets, skill rank caps, class entry, recorded feat prerequisites, ordinary/pool feat slot quotas, spell-list eligibility, modeled spontaneous known-spell quotas, and recorded feat retraining dependencies are audited (`tests/build_history.rs`, 6 tests; incomplete histories with `recorded_through < level` emit `Missing Evidence` rather than false failures). Unmodeled spontaneous known-spell tables, original-acquisition-time retraining legality, external campaign/regional evidence, and unmodeled special feat/skill exceptions remain explicit coverage limits matching `build/mod.rs`'s row-0 `Coverage` note. Requirement lookup distinguishes real feats from same-named class bonus abilities; display names alone are insufficient identity.

The three extreme cases (`data/cases/{joker,shadow-pounce,warforged-umbral}.json`) use `audit_sequence` for acquisition checks. Their adapters retain supplied input, claims and bounded encounter assumptions. They no longer maintain separate BAB feat gates, early-entry rank arithmetic, alignment gates or Divine Metamagic acquisition timing. Source-specific faith notes and supported encounter effect models remain separate from the generic acquisition engine. The 78 MinMax build cases (`data/cases/minmax-builds.json`) are verified against structured assertions in `data/cases/minmax-expectations.json`, producing real pass/fail diagnostics rather than unconditional `"Verified"` labels.

## Spell access, knowledge, preparation and execution

A casting track owns its class power, ability, slot/known progression and advancement targets. Learning arcane spells cannot retype a divine class. `ListAccess` is scoped where necessary; adding Favored Soul cannot lend its Cleric list to another track.

`ClassMagic.save_dc_ability` is shared by the snapshot and cast preview. Favored Soul uses CHA for casting/slots and WIS for DCs. Base spell level, effective spell level, required/paid slot and caster level remain distinct outputs.

Learned spells are acquisitions. `CharacterDraft.preparations` is current-day input and cannot grant knowledge or satisfy historical prerequisites. `prepared_copies()` is the shared preparation lookup. The ordinary preparation form checks accessible known spells, casting ability, ordinary slot capacity and prior expenditure. Restricted specialist/domain slots and prepared metamagic variants are not silently assigned by this form.

`plan_cast` funds the request from saved counters and calls the existing cast resolver. Its trace separates access, transformations, payment, action timing, targets and rulings. `execute_cast` rejects stale revisions and calls the existing immutable-input/new-state-output transition. Ordinary casting and quiescent storage revalidate before returning a changed state; failure does not persist partial costs. Domain turning, feat/class resources, spell slots and daily preparations retain separate ledgers.

`core::actions::TurnBudget` is shared by the martial and incarnum replays. It spends standard/move/swift/full-round actions, permits a standard action to substitute for a move, and accepts explicit extra-action grants. Failed spending leaves the budget unchanged. Replay-local budgets are not presented as a complete live encounter scheduler. Spell plans expose typed costs when known; immediate/longer or unknown timing is explicitly unsupported by this budget. Live casting records resource use and effects, but does not automatically arbitrate all combatants' turn expenditure.

Spellguard requires a verified defensive personal arcane spell profile; an extraordinary temporary-HP rider does not change spell type. `spell_features` remains independent of the Joker fixture. Target geometry, defenses, touch charges, afflictions and tactical effects remain in their existing specialized resolvers, called through shared runtime state rather than duplicated in the UI.

## GUI

All pages are English server-rendered HTML with ordinary GET/POST forms. No JavaScript, background polling, client-side rules or duplicate resource calculations.

| Navigation | Route | Purpose |
|---|---|---|
| Character | `/` | Current values, acquisition status, blockers and links. |
| Build | `/build` | Per-level class and ordered acquisition editing; original scores; qualified-at-acquisition evidence. |
| Spellcasting | `/spellcasting` | Select a casting track and known spell, record preparations, preview or commit an operation. |
| Encounter | `/class-play` | Existing target, resource, effect, damage, defense and tactical forms. |
| Rules | `/classes` | Complete level tables, source evidence and implementation coverage. |
| Cases | `/cases` | Original claims, shared acquisition audit and links to isolated experiments. |

`/editor` creates/configures characters without an acquisition history. Once history is active, it directs editing to Build rather than overwriting derived final choices. `/workbench` retains advanced casting proofs and specialized previews; it is not the primary navigation. `/martial`, `/incarnum` and `/joker` remain isolated experiment forms reached from Cases. A successful experiment does not repair the original case or save character resources.

New mutating forms use the shared mutation lock, current revision checks and rolling replacement (`CharacterRepository::replace_current`) without history files. The JSON API and CLI use `CharacterRepository::save`, which keeps an undo/redo stack under `<characters>/.history/` (see Persistence below). Controls show acquired metamagic options; advanced exceptional proofs remain in the advanced workbench. Starting inputs and events are ordinary fields, not JSON editors. The shared page shell, stylesheet, escaping and semantic tables/details remain in `web::ui` and `web::forms`. Local HTTP security (`Host`/`Origin`/`Referer` CSRF guard and path confinement) lives in `web::security`, and the JSON API is organized under `web::api/{dto,characters,options,curated}` with no direct dependency on `pcgen-ir`. Encounter play, class-resource, and tracking forms are organized into domain-aligned module directories (`web::class_play/`, `web::class_resource_forms/`, and `web::tracking_forms/`) with strongly-typed `serde` operation dispatch (`ClassPlayOp`, `ClassResourceOp`, and `TrackingOp`) replacing raw string op matching, while `pcgen-cli` is split across `args`, `rules`, `helpers`, and `commands/` modules.

## Saving throws

Every save resolver uses one unconditional total, `Engine::effective_save_bonus` (`feature_resolution::save_bonus` plus temporary contexts): the recorded save, condition penalties (shaken/frightened/panicked, sickened), curses (Hexblade, Cursed Blow), Dark Companion, the unconditional morale component, familiar resistance, Divine Grace / Time-aura deltas, knight code, Scout and mount adjustments. Saves against a spell or spell-like effect add `SpellSaveAdjustments::over_save_bonus` (`engine::spell_saves`): class spell defenses, Spellgrace, Arcane Resistance, Elemental Mastery, Resist Nature's Lure, psychic aura, the morale excess (Courage/Devotion, non-stacking) and the excess of the highest resistance increase over familiar resistance. Call sites add only context-specific terms (trap sense, Fate). Do not re-sum these terms locally; extend the shared helper instead.

## Persistence and local security

- `CharacterRepository` writes through a temporary file, `fsync` and atomic `rename`; history entries are removed only after the swap succeeds. Reads and writes acquire both an in-process per-root `RwLock` and an OS-level cross-process file lock (`std::fs::File::lock()` / `lock_shared()` on `<root>/.repository.lock`), serializing concurrent CLI and Web access safely against the same characters directory.
- Two write paths exist by design: HTML forms use rolling replacement without history; `save` (JSON API, CLI) pushes the previous version to `.history/<id>/` and clears `.history/<id>.redo/`. `delete` removes the character and its history. `undo`/`redo --dry-run` only preview.
- Character ids may not start with `.` or end with `.redo`.
- The Web server has no authentication. It accepts loopback `Host` headers only, unless extra hosts are listed with `--allow-host` / `PCGEN_WEB_ALLOWED_HOSTS` (a concrete non-loopback bind IP is accepted automatically). State-changing requests must be same-origin (`Origin`/`Referer` host equals `Host`, and `Sec-Fetch-Site` is not cross-site). All blocking HTML GET/POST handlers and JSON API endpoints (including `/api/curated`) offload rule-pack compilation and repository/filesystem I/O onto `tokio::task::spawn_blocking`.
- Rule, `.pcg`, and `/api/curated` manifest/case paths are canonicalized and must stay strictly under `--data-root` or `--cohort-root` (rejecting traversal and escaped symlinks); errors and responses do not echo raw out-of-root host paths.
- JSON level-up accepts an optional `revision`; a stale value returns 409. Successful level-ups bump `class_play.revision`, so open HTML forms become stale.

## Implementation coverage

`FeatureLevel.coverage` separates **data**, **qualification** and **execution**. A recorded twenty-level table is not a claim that every ability is executable. Unassessed features are visibly Not Assessed; known partial/unimplemented Joker features carry explicit notes. Native pending mechanics also appear in acquisition reports instead of being silently omitted.

See `docs/SHADOW_POUNCE_AUDIT.md`, `docs/WARFORGED_UMBRAL_AUDIT.md` and `docs/JOKER_AUDIT.md` for source decisions and bounded feature execution. The fixture `.audit.json` files are generated reports, not rules or expected numerical oracles.

## Validation and delivery

Use the smallest relevant checks: `fingerprint_stability`, `class_play_serde`, `formula_eval`, `import_suite`, `toml_books`, `bonus_feat_tables`, `build_history` (6 tests), `engine_error` (11 tests), `cli_validation`, the three existing case tests, the spell-save parity test, and the selected Rainbow/War Weaver regression when shared casting changes. Historical sprint and design-spike records live under `docs/archive/`. Tests that need `../raw/pcgen-master` are marked `cfg_attr(not(pcgen_testdata), ignore)` and show as ignored where the snapshot is absent. HTTP workflow checks cover history creation/reordering, invalid-input rollback, current-resource previews, successful casting, stale submissions and the rule/case pages. Build the Web executable, update `dist/bin/pcgen-web` and `dist/bin/pcgen-validate` by rolling replacement (`scripts/build-web.sh`) and clean compiler caches only when reclaiming space (`--clean`). Do not run the full workspace suite by default during iteration; CI runs it (`docs/TESTING.md`).
