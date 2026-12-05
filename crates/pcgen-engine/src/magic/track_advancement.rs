//! Query-driven Prestige Class advancement over first-class `SlotPayload::MagicTrack`,
//! `DomainQuery::ActiveMagicTracks` with `distinct_from`, `AllowUnboundNoOp` (SLA early entry),
//! split bloodline/magic `ScalingTrackId`s (*Dragon Disciple*), strict child `magic_track`
//! scoping (no Wizard free scribes), and *Eldritch Scion* in-place `SlotPatch` mutation
//! (`Prepared INT -> Spontaneous CHA`) with zero `ReplaceSpellbook` glue.

use crate::{CharacterDraft, Engine, EngineError, EngineResult};
use pcgen_core::abstract_values::{BabGrade, ContainerKind, SaveGrade};
use pcgen_core::coords::{ScalingTrackId, SlotPath};
use pcgen_core::decisions::{ActiveMagicTrackCandidate, DecisionValidationError, RebindCadence};
use pcgen_core::facet_mask::FacetMask;
use pcgen_core::magic_track::MagicTrackIR;
use pcgen_core::rational::Rational;
use pcgen_core::slot_algebra::{
    AlterDelta, AttrValue, ChassisSpec, DecisionSlotSpec, DomainQuery, MagicPowerSource,
    MagicTrackAlter, PrepModel, SaveGrades, ScalingTrackGrant, SlotNode, SlotPatch, SlotPayload,
    SlotTree,
};
use pcgen_core::stat_dag::scaling::{ScalingTrackSnapshot, TrackBoost};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Effective class-level spell preparation profile, explicitly distinguishing
/// non-casting prestige chassis (`None`, e.g. *Dragon Disciple*, *Mystic Theurge*)
/// from classes that own a [`SlotPayload::MagicTrack`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", content = "model", rename_all = "snake_case")]
pub enum ClassTrackPrepModel {
    /// Class owns no native `MagicTrack` of its own (e.g. *Dragon Disciple*,
    /// *Mystic Theurge*, *Eldritch Knight*); it advances existing tracks via
    /// `DomainQuery::ActiveMagicTracks` decision slots instead.
    None,
    /// Class owns a native `SlotPayload::MagicTrack` with the given [`PrepModel`].
    Native(PrepModel),
}

impl ClassTrackPrepModel {
    /// Derive the effective preparation profile from a class [`SlotTree`].
    pub fn from_slot_tree(tree: &SlotTree) -> Self {
        match tree.magic_tracks().first() {
            Some((_, spec)) => Self::Native(spec.prep_model.clone()),
            None => Self::None,
        }
    }
}

/// Complete report of query-driven prestige class advancement over `SlotPayload::MagicTrack`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PrestigeAdvancementReport {
    /// Active character magic tracks (post archetype `SlotPatch`es).
    pub active_tracks: BTreeMap<String, MagicTrackIR>,
    /// Candidate descriptors exposed to `DomainQuery::ActiveMagicTracks`.
    pub candidates: Vec<ActiveMagicTrackCandidate>,
    /// Bound `ActiveMagicTracks` decision slots (`None` = explicit legal `AllowUnboundNoOp`).
    pub slot_bindings: BTreeMap<SlotPath, Option<String>>,
    /// Slots legally resolved via `AllowUnboundNoOp` (e.g. SLA early entry).
    pub unbound_noop_slots: BTreeSet<SlotPath>,
    /// Evaluated semantic `ScalingTrackId`s (split `table_level`, `caster_level`, and
    /// independent bloodline/feature tracks such as `track.bloodline.draconic`).
    pub scaling_tracks: BTreeMap<ScalingTrackId, ScalingTrackSnapshot>,
    /// Total free Wizard level-up spellbook scribes (strictly scoped to actual `Wizard`
    /// class frames >= 2; never granted by prestige `magic_track` advancement).
    pub wizard_free_scribes: u32,
}

impl PrestigeAdvancementReport {
    /// Effective spell-table progression level for `track_key` (determines slots/known).
    pub fn effective_table_level(&self, track_key: &str) -> Option<i32> {
        let id = ScalingTrackId::magic_table_level(track_key);
        self.scaling_tracks.get(&id).map(|s| s.effective_floor)
    }

    /// Effective caster level for `track_key` (determines CL-dependent variables).
    pub fn effective_caster_level(&self, track_key: &str) -> Option<i32> {
        let id = ScalingTrackId::magic_caster_level(track_key);
        self.scaling_tracks.get(&id).map(|s| s.effective_floor)
    }

    /// Effective level of an arbitrary semantic scaling track (e.g. `track.bloodline.draconic`).
    pub fn effective_scaling_level(&self, track_id: &str) -> Option<i32> {
        let id = ScalingTrackId::new(track_id);
        self.scaling_tracks.get(&id).map(|s| s.effective_floor)
    }
}

/// Canonical *Eldritch Scion* Magus archetype [`SlotPatch`]: mutates the existing
/// `SlotPayload::MagicTrack` node in place from `SlotPrepared (INT)` to
/// `SpontaneousKnown (CHA)` with zero `ReplaceSpellbook` glue.
pub fn eldritch_scion_slot_patch(magic_track_path: impl Into<SlotPath>) -> SlotPatch {
    SlotPatch::new("eldritch_scion").with_alter(
        magic_track_path,
        AlterDelta::magic_track(MagicTrackAlter {
            prep_model: Some(PrepModel::SpontaneousKnown),
            casting_ability: Some("CHA".to_string()),
            ..MagicTrackAlter::default()
        }),
    )
}

/// Canonical *Dragon Disciple* prestige [`SlotTree`]:
/// - `ClassTrackPrepModel::None` (no own `MagicTrack`),
/// - split `track.bloodline.draconic` scaling at all levels 1..=10,
/// - arcane spontaneous `DomainQuery::ActiveMagicTracks` advancing 7/10 levels
///   (skipping levels 1, 5, and 9) with `AllowUnboundNoOp` for SLA early entry.
pub fn dragon_disciple_slot_tree() -> EngineResult<SlotTree> {
    let mut tree = SlotTree::new(
        "Dragon Disciple",
        ChassisSpec::new(
            ContainerKind::PrestigeClass,
            12,
            BabGrade::Medium,
            SaveGrades::new(SaveGrade::Good, SaveGrade::Poor, SaveGrade::Good),
            2,
            FacetMask::KNOWLEDGE_ARCANA | FacetMask::PERCEPTION | FacetMask::SPELLCRAFT,
        ),
    );
    insert_node_checked(
        &mut tree,
        SlotNode::new(
            "features.dragon_disciple",
            1,
            SlotPayload::Container {
                attrs: BTreeMap::new(),
            },
        ),
    )?;
    insert_node_checked(
        &mut tree,
        SlotNode::new(
            "features.dragon_disciple.bloodline",
            1,
            SlotPayload::ScalingTrackGrant(ScalingTrackGrant::new(
                ScalingTrackId::new("track.bloodline.draconic"),
                Rational::ONE,
                Rational::ZERO,
            )),
        ),
    )?;
    let mut cast_attrs = BTreeMap::new();
    cast_attrs.insert(
        "skip_levels".to_string(),
        AttrValue::Tags(BTreeSet::from([
            "1".to_string(),
            "5".to_string(),
            "9".to_string(),
        ])),
    );
    cast_attrs.insert(
        "required_prep_model".to_string(),
        AttrValue::text("spontaneous_known"),
    );
    insert_node_checked(
        &mut tree,
        SlotNode::new(
            "features.dragon_disciple.casting",
            2,
            SlotPayload::Container { attrs: cast_attrs },
        ),
    )?;
    insert_node_checked(
        &mut tree,
        SlotNode::new(
            "features.dragon_disciple.casting.arcane_track",
            2,
            SlotPayload::DecisionSlot(DecisionSlotSpec {
                rebind: RebindCadence::BuildPermanent,
                domain_query: DomainQuery::ActiveMagicTracks {
                    power_filter: Some(MagicPowerSource::Arcane),
                    min_spell_level: Some(1),
                },
                distinct_from: BTreeSet::new(),
                allow_unbound_noop: true,
                daily_choice_lock: false,
                concurrency_group: None,
            }),
        ),
    )?;
    Ok(tree)
}

/// Canonical *Mystic Theurge* prestige [`SlotTree`]:
/// - `ClassTrackPrepModel::None` (no own `MagicTrack`),
/// - two `DomainQuery::ActiveMagicTracks` decision slots (Arcane L2+ and Divine L2+,
///   or general dual-track with mutual `distinct_from` blocking self-binding to the
///   same magic track),
/// - optional `AllowUnboundNoOp` on the secondary slot for SLA early entry.
pub fn mystic_theurge_slot_tree(
    enforce_arcane_divine_split: bool,
    allow_sla_early_entry: bool,
) -> EngineResult<SlotTree> {
    let mut tree = SlotTree::new(
        "Mystic Theurge",
        ChassisSpec::new(
            ContainerKind::PrestigeClass,
            6,
            BabGrade::Poor,
            SaveGrades::new(SaveGrade::Poor, SaveGrade::Poor, SaveGrade::Good),
            2,
            FacetMask::KNOWLEDGE_ARCANA | FacetMask::KNOWLEDGE_RELIGION | FacetMask::SPELLCRAFT,
        ),
    );
    insert_node_checked(
        &mut tree,
        SlotNode::new(
            "features.mystic_theurge",
            1,
            SlotPayload::Container {
                attrs: BTreeMap::new(),
            },
        ),
    )?;
    let slot_a = SlotPath::new("features.mystic_theurge.arcane_track");
    let slot_b = SlotPath::new("features.mystic_theurge.divine_track");
    let power_a = enforce_arcane_divine_split.then_some(MagicPowerSource::Arcane);
    let power_b = enforce_arcane_divine_split.then_some(MagicPowerSource::Divine);
    insert_node_checked(
        &mut tree,
        SlotNode::new(
            slot_a.clone(),
            1,
            SlotPayload::DecisionSlot(DecisionSlotSpec {
                rebind: RebindCadence::BuildPermanent,
                domain_query: DomainQuery::ActiveMagicTracks {
                    power_filter: power_a,
                    min_spell_level: Some(2),
                },
                distinct_from: BTreeSet::from([slot_b.clone()]),
                allow_unbound_noop: false,
                daily_choice_lock: false,
                concurrency_group: None,
            }),
        ),
    )?;
    insert_node_checked(
        &mut tree,
        SlotNode::new(
            slot_b,
            1,
            SlotPayload::DecisionSlot(DecisionSlotSpec {
                rebind: RebindCadence::BuildPermanent,
                domain_query: DomainQuery::ActiveMagicTracks {
                    power_filter: power_b,
                    min_spell_level: Some(2),
                },
                distinct_from: BTreeSet::from([slot_a]),
                allow_unbound_noop: allow_sla_early_entry,
                daily_choice_lock: false,
                concurrency_group: None,
            }),
        ),
    )?;
    Ok(tree)
}

fn insert_node_checked(tree: &mut SlotTree, node: SlotNode) -> EngineResult<()> {
    tree.insert_node(node)
        .map_err(|err| EngineError::rule_data(format!("slot tree assembly failed: {err}")))
}

impl Engine {
    /// Evaluate query-driven prestige class advancement over `SlotPayload::MagicTrack`
    /// nodes, enforcing `DomainQuery::ActiveMagicTracks`, `distinct_from`,
    /// `AllowUnboundNoOp`, split bloodline/magic tracks, and strict child `magic_track`
    /// scribe scoping.
    pub fn evaluate_prestige_track_advancement(
        &self,
        draft: &CharacterDraft,
        patched_trees: &BTreeMap<String, SlotTree>,
        extra_boosts: &BTreeMap<ScalingTrackId, Vec<TrackBoost>>,
    ) -> Result<PrestigeAdvancementReport, Vec<DecisionValidationError>> {
        let active_tracks = self.as_core().active_magic_tracks(draft, patched_trees);
        let candidates = self
            .as_core()
            .active_magic_track_candidates(draft, patched_trees);
        let slot_bindings = self
            .as_core()
            .validate_magic_track_decisions(draft, patched_trees)?;
        let unbound_noop_slots = slot_bindings
            .iter()
            .filter(|(_, binding)| binding.is_none())
            .map(|(path, _)| path.clone())
            .collect();
        let scaling_tracks =
            self.as_core()
                .resolve_magic_track_scaling(draft, patched_trees, extra_boosts)?;
        let wizard_free_scribes = self.as_core().wizard_free_level_up_scribe_count(draft);

        Ok(PrestigeAdvancementReport {
            active_tracks,
            candidates,
            slot_bindings,
            unbound_noop_slots,
            scaling_tracks,
            wizard_free_scribes,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pcgen_core::advancement::{AdvancementFrame, AdvancementLane};
    use pcgen_core::decisions::DecisionRecord;
    use pcgen_core::domain::ClassDefinition;
    use pcgen_core::slot_algebra::MagicTrackSpec;
    use pcgen_core::{CastingType, CompiledRulePack, SpellPowerType};

    fn must_ok<T, E: std::fmt::Display>(res: Result<T, E>, ctx: &str) -> T {
        match res {
            Ok(v) => v,
            Err(err) => panic!("{ctx}: {err}"),
        }
    }

    fn build_test_engine() -> Engine {
        let mut pack = CompiledRulePack::default();

        // Magus (Prepared INT base class)
        let mut magus = ClassDefinition::new("Magus", "Magus");
        magus.spellcasting_ability = Some("INT".to_string());
        magus.casting_type = CastingType::Prepared;
        magus.spell_power = SpellPowerType::Arcane;
        magus.spell_slots.insert(1, vec![3, 1]);
        magus.spell_slots.insert(4, vec![4, 3, 1]);
        pack.classes.insert("Magus".to_string(), magus);

        let mut magus_tree = SlotTree::new(
            "Magus",
            ChassisSpec::new(
                ContainerKind::BaseClass,
                8,
                BabGrade::Medium,
                SaveGrades::new(SaveGrade::Good, SaveGrade::Poor, SaveGrade::Good),
                2,
                FacetMask::SPELLCRAFT,
            ),
        );
        must_ok(
            magus_tree.insert_node(SlotNode::new(
                "features.magus",
                1,
                SlotPayload::Container {
                    attrs: BTreeMap::new(),
                },
            )),
            "magus container",
        );
        must_ok(
            magus_tree.insert_node(SlotNode::new(
                "features.magus.magic",
                1,
                SlotPayload::MagicTrack(MagicTrackSpec::new(
                    "magus",
                    MagicPowerSource::Arcane,
                    PrepModel::SlotPrepared,
                    "INT",
                    "Magus",
                    6,
                )),
            )),
            "magus magic",
        );
        pack.slot_trees.insert("Magus".to_string(), magus_tree);

        // Cleric (Divine WIS base class)
        let mut cleric = ClassDefinition::new("Cleric", "Cleric");
        cleric.spellcasting_ability = Some("WIS".to_string());
        cleric.casting_type = CastingType::Prepared;
        cleric.spell_power = SpellPowerType::Divine;
        cleric.spell_slots.insert(3, vec![4, 2, 1]);
        pack.classes.insert("Cleric".to_string(), cleric);

        let mut cleric_tree = SlotTree::new(
            "Cleric",
            ChassisSpec::new(
                ContainerKind::BaseClass,
                8,
                BabGrade::Medium,
                SaveGrades::new(SaveGrade::Good, SaveGrade::Poor, SaveGrade::Good),
                2,
                FacetMask::KNOWLEDGE_RELIGION,
            ),
        );
        must_ok(
            cleric_tree.insert_node(SlotNode::new(
                "features.cleric",
                1,
                SlotPayload::Container {
                    attrs: BTreeMap::new(),
                },
            )),
            "cleric container",
        );
        must_ok(
            cleric_tree.insert_node(SlotNode::new(
                "features.cleric.magic",
                1,
                SlotPayload::MagicTrack(MagicTrackSpec::new(
                    "cleric",
                    MagicPowerSource::Divine,
                    PrepModel::SlotPrepared,
                    "WIS",
                    "Cleric",
                    9,
                )),
            )),
            "cleric magic",
        );
        pack.slot_trees.insert("Cleric".to_string(), cleric_tree);

        // Wizard
        let mut wizard = ClassDefinition::new("Wizard", "Wizard");
        wizard.spellcasting_ability = Some("INT".to_string());
        wizard.casting_type = CastingType::Prepared;
        wizard.spell_power = SpellPowerType::Arcane;
        wizard.spell_slots.insert(3, vec![4, 2, 1]);
        pack.classes.insert("Wizard".to_string(), wizard);

        let mut wizard_tree = SlotTree::new(
            "Wizard",
            ChassisSpec::new(
                ContainerKind::BaseClass,
                6,
                BabGrade::Poor,
                SaveGrades::new(SaveGrade::Poor, SaveGrade::Poor, SaveGrade::Good),
                2,
                FacetMask::SPELLCRAFT,
            ),
        );
        must_ok(
            wizard_tree.insert_node(SlotNode::new(
                "features.wizard",
                1,
                SlotPayload::Container {
                    attrs: BTreeMap::new(),
                },
            )),
            "wizard container",
        );
        must_ok(
            wizard_tree.insert_node(SlotNode::new(
                "features.wizard.magic",
                1,
                SlotPayload::MagicTrack(MagicTrackSpec::new(
                    "wizard",
                    MagicPowerSource::Arcane,
                    PrepModel::SlotPrepared,
                    "INT",
                    "Wizard",
                    9,
                )),
            )),
            "wizard magic",
        );
        pack.slot_trees.insert("Wizard".to_string(), wizard_tree);

        let dd_tree = must_ok(dragon_disciple_slot_tree(), "dragon disciple tree");
        assert_eq!(
            ClassTrackPrepModel::from_slot_tree(&dd_tree),
            ClassTrackPrepModel::None
        );
        pack.slot_trees
            .insert("Dragon Disciple".to_string(), dd_tree);
        let mut dd = ClassDefinition::new("Dragon Disciple", "Dragon Disciple");
        dd.is_prestige = true;
        pack.classes.insert("Dragon Disciple".to_string(), dd);

        let mt_tree = must_ok(mystic_theurge_slot_tree(false, true), "mystic theurge tree");
        assert_eq!(
            ClassTrackPrepModel::from_slot_tree(&mt_tree),
            ClassTrackPrepModel::None
        );
        pack.slot_trees
            .insert("Mystic Theurge".to_string(), mt_tree);
        let mut mt = ClassDefinition::new("Mystic Theurge", "Mystic Theurge");
        mt.is_prestige = true;
        pack.classes.insert("Mystic Theurge".to_string(), mt);

        Engine::new(pack)
    }

    #[test]
    fn dragon_disciple_sla_noop_advances_bloodline_without_creating_phantom_magic() {
        let engine = build_test_engine();
        let mut draft = CharacterDraft::default();
        for lvl in 1..=5 {
            draft.advancement.push(AdvancementFrame::new(
                lvl,
                vec![AdvancementLane::primary("Dragon Disciple", lvl, 12, 0)],
            ));
        }
        draft.decisions.push(DecisionRecord::unbound_noop(
            "features.dragon_disciple.casting.arcane_track",
            2,
        ));
        let report = match engine.evaluate_prestige_track_advancement(
            &draft,
            &BTreeMap::new(),
            &BTreeMap::new(),
        ) {
            Ok(rep) => rep,
            Err(errs) => panic!("expected SLA AllowUnboundNoOp entry to succeed: {errs:?}"),
        };
        assert!(report.active_tracks.is_empty());
        assert!(report.unbound_noop_slots.contains(&SlotPath::new(
            "features.dragon_disciple.casting.arcane_track"
        )));
        // Bloodline track scales at every Dragon Disciple level (5/5) even with no bound spellbook!
        assert_eq!(
            report.effective_scaling_level("track.bloodline.draconic"),
            Some(5)
        );
    }

    #[test]
    fn eldritch_scion_enters_dragon_disciple_and_mystic_theurge_with_magical_knack() {
        let engine = build_test_engine();
        let patch = eldritch_scion_slot_patch("features.magus.magic");
        let patched_magus = must_ok(
            engine.effective_class_slot_tree("Magus", &[patch]),
            "eldritch scion patch",
        );
        assert_eq!(
            ClassTrackPrepModel::from_slot_tree(&patched_magus),
            ClassTrackPrepModel::Native(PrepModel::SpontaneousKnown)
        );
        let patched_trees = BTreeMap::from([("Magus".to_string(), patched_magus)]);

        // Eldritch Scion Magus 4 / Cleric 3 / Dragon Disciple 5 / Mystic Theurge 2 (HD 14)
        let mut draft = CharacterDraft::default();
        draft.stats.insert("CHA".to_string(), 18);
        draft.stats.insert("WIS".to_string(), 16);
        for lvl in 1..=4 {
            draft.advancement.push(AdvancementFrame::new(
                lvl,
                vec![AdvancementLane::primary("Magus", lvl, 8, 0)],
            ));
        }
        for lvl in 1..=3 {
            draft.advancement.push(AdvancementFrame::new(
                4 + lvl,
                vec![AdvancementLane::primary("Cleric", lvl, 8, 0)],
            ));
        }
        for lvl in 1..=5 {
            draft.advancement.push(AdvancementFrame::new(
                7 + lvl,
                vec![AdvancementLane::primary("Dragon Disciple", lvl, 12, 0)],
            ));
        }
        for lvl in 1..=2 {
            draft.advancement.push(AdvancementFrame::new(
                12 + lvl,
                vec![AdvancementLane::primary("Mystic Theurge", lvl, 6, 0)],
            ));
        }
        draft.decisions.push(DecisionRecord::permanent(
            "features.dragon_disciple.casting.arcane_track",
            9,
            "magus",
        ));
        draft.decisions.push(DecisionRecord::permanent(
            "features.mystic_theurge.arcane_track",
            13,
            "magus",
        ));
        draft.decisions.push(DecisionRecord::permanent(
            "features.mystic_theurge.divine_track",
            13,
            "cleric",
        ));

        // Magical Knack (+2 HD-capped) on Magus caster_level only (table_level stays unaffected!)
        let mut boosts = BTreeMap::new();
        boosts.insert(
            ScalingTrackId::magic_caster_level("magus"),
            vec![TrackBoost::hd_capped(
                "trait:magical_knack",
                "Magical Knack",
                Rational::from_integer(2),
            )],
        );

        let report =
            match engine.evaluate_prestige_track_advancement(&draft, &patched_trees, &boosts) {
                Ok(rep) => rep,
                Err(errs) => panic!("expected Eldritch Scion + DD + MT to pass: {errs:?}"),
            };
        // Magus 4 + DD (L2,L3,L4 -> +3; L1 & L5 skipped) + MT (L1,L2 -> +2) = 9 table level
        assert_eq!(report.effective_table_level("magus"), Some(9));
        // Caster level gets +2 from Magical Knack (9 + 2 = 11 <= HD 14) -> 11
        assert_eq!(report.effective_caster_level("magus"), Some(11));
        // Cleric 3 + MT 2 = 5
        assert_eq!(report.effective_table_level("cleric"), Some(5));
        // Bloodline gets all 5 DD levels (L1..=L5 = 5), split from DD's 3/5 casting advancement!
        assert_eq!(
            report.effective_scaling_level("track.bloodline.draconic"),
            Some(5)
        );
        // Casting ability on active magus track is CHA (not INT)!
        assert_eq!(
            report
                .active_tracks
                .get("magus")
                .map(|ir| ir.casting_ability.as_str()),
            Some("CHA")
        );
    }

    #[test]
    fn mystic_theurge_rejects_dual_slot_self_binding_and_grants_zero_wizard_scribes() {
        let engine = build_test_engine();
        let mut draft = CharacterDraft::default();
        draft.stats.insert("INT".to_string(), 18);
        for lvl in 1..=3 {
            draft.advancement.push(AdvancementFrame::new(
                lvl,
                vec![AdvancementLane::primary("Wizard", lvl, 6, 0)],
            ));
        }
        draft.advancement.push(AdvancementFrame::new(
            4,
            vec![AdvancementLane::primary("Mystic Theurge", 1, 6, 0)],
        ));

        let mut dup = draft.clone();
        dup.decisions.push(DecisionRecord::permanent(
            "features.mystic_theurge.arcane_track",
            4,
            "wizard",
        ));
        dup.decisions.push(DecisionRecord::permanent(
            "features.mystic_theurge.divine_track",
            4,
            "wizard",
        ));
        let errs = match engine.evaluate_prestige_track_advancement(
            &dup,
            &BTreeMap::new(),
            &BTreeMap::new(),
        ) {
            Ok(_) => panic!("expected Mystic Theurge distinct_from error"),
            Err(errs) => errs,
        };
        assert!(errs.iter().any(|e| matches!(
            e,
            DecisionValidationError::DuplicateDistinctBinding { value, .. } if value == "wizard"
        )));

        // Valid SLA entry on divine_track still grants ONLY Wizard's own level-up scribes (L2, L3 = 4).
        let mut ok_draft = draft;
        ok_draft.decisions.push(DecisionRecord::permanent(
            "features.mystic_theurge.arcane_track",
            4,
            "wizard",
        ));
        ok_draft.decisions.push(DecisionRecord::unbound_noop(
            "features.mystic_theurge.divine_track",
            4,
        ));
        let report = match engine.evaluate_prestige_track_advancement(
            &ok_draft,
            &BTreeMap::new(),
            &BTreeMap::new(),
        ) {
            Ok(rep) => rep,
            Err(errs) => panic!("expected valid SLA Mystic Theurge entry: {errs:?}"),
        };
        assert_eq!(report.effective_table_level("wizard"), Some(4));
        assert_eq!(report.wizard_free_scribes, 4);
    }
}
