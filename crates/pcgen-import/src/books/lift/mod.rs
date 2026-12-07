//! Stateless dialect normalizer (`Lift_d: TOML_d -> U`) and delta auto-splitter across tabletop rulebooks.
//!
//! Provides pure `O(N)` stateless lifts (`lift_30`, `lift_35`, `lift_pf1`) normalizing
//! authored TOML sourcebook skill ranks, class skills, coalesced racial skill bonuses,
//! BAB/save progression grades, DR bypass formulas, and cumulative class progressions
//! into coordinate-free `pcgen-core` abstract values (`U`).

pub mod delta_splitter;
pub mod grades;
pub mod skills;

use crate::books::entity_schema::{TomlClass, TomlRace};
use crate::books::expand_monsters::{expand_book_parametric_races, ExpandedBookRace};
use crate::books::manifest_schema::BookManifestFile;
use crate::error::ImportError;
use delta_splitter::{slugify, split_class_progressions, SplitClassTrack};
use grades::{
    lift_bab_grade, lift_container_kind, lift_damage_reduction, lift_save_grade,
    LiftedDamageReduction,
};
use pcgen_core::abstract_values::{BabGrade, ContainerKind, SaveGrade};
use pcgen_core::coords::{ScalingTrackId, SlotPath};
use serde::{Deserialize, Serialize};
use skills::{
    lift_and_coalesce_skill_bonuses, lift_class_skills, LiftedClassSkills, LiftedSkillBonus,
    SourceDialect,
};

pub use delta_splitter::{
    evaluate_class_expression_at, reconstruct_cumulative, split_progression_expression, LevelDelta,
    ProgressionDecomposition,
};
pub use grades::{
    normalize_dr_30_to_35, parse_dr_formula, project_bab_grade, project_damage_reduction,
    project_save_grade,
};
pub use skills::{
    lift_rank, lift_skill_name, lift_skill_ranks, project_class_skills, project_rank,
    project_skill_bonuses, project_skill_ranks, LiftedSkillRank, LiftedSkillRef,
    ProjectedSkillBonus,
};

/// Coordinate-free `chassis.*` summary lifted from a [`TomlClass`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LiftedClassChassis {
    pub hit_die: u32,
    pub container_kind: ContainerKind,
    pub bab_grade: Option<BabGrade>,
    pub fortitude: Option<SaveGrade>,
    pub reflex: Option<SaveGrade>,
    pub will: Option<SaveGrade>,
    pub skill_points_per_level: u32,
    pub class_skills: LiftedClassSkills,
    pub chassis_slot_paths: Vec<SlotPath>,
}

/// One authored class feature milestone mapped onto `features.<class>.*`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LiftedClassFeatureMilestone {
    pub level: u32,
    pub slot_path: SlotPath,
    pub name: String,
    pub anchor: Option<String>,
}

/// Coordinate-free abstract representation of an authored [`TomlClass`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LiftedClass {
    pub id: String,
    pub name: String,
    pub source_dialect: SourceDialect,
    pub max_level: u32,
    pub chassis: LiftedClassChassis,
    pub skill_bonuses: Vec<LiftedSkillBonus>,
    pub progressions: Vec<SplitClassTrack>,
    pub feature_milestones: Vec<LiftedClassFeatureMilestone>,
    pub scaling_tracks: Vec<ScalingTrackId>,
}

/// Coordinate-free abstract representation of an authored [`TomlRace`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LiftedRace {
    pub id: String,
    pub name: String,
    pub source_dialect: SourceDialect,
    pub skill_bonuses: Vec<LiftedSkillBonus>,
    pub damage_reduction: Vec<LiftedDamageReduction>,
}

/// Coordinate-free lifted entities for a full [`BookManifestFile`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LiftedBook {
    pub book_id: String,
    pub edition: String,
    pub dialect: SourceDialect,
    pub classes: Vec<LiftedClass>,
    pub races: Vec<LiftedRace>,
    pub template_damage_reduction: Vec<(String, Vec<LiftedDamageReduction>)>,
}

/// Statelessly lift a single [`TomlClass`] under `dialect` into abstract values (`U`).
pub fn lift_class(dialect: SourceDialect, cls: &TomlClass) -> Result<LiftedClass, ImportError> {
    let class_slug = slugify(&cls.id);
    let chassis = LiftedClassChassis {
        hit_die: cls.hit_die,
        container_kind: lift_container_kind(cls.kind),
        bab_grade: lift_bab_grade(cls.attack),
        fortitude: lift_save_grade(cls.fortitude),
        reflex: lift_save_grade(cls.reflex),
        will: lift_save_grade(cls.will),
        skill_points_per_level: cls.skill_points,
        class_skills: lift_class_skills(dialect, &cls.class_skills),
        chassis_slot_paths: vec![
            SlotPath::new("chassis.hit_die"),
            SlotPath::new("chassis.bab"),
            SlotPath::new("chassis.saves"),
            SlotPath::new("chassis.skill_points"),
            SlotPath::new("chassis.class_skills"),
        ],
    };

    let skill_bonuses = lift_and_coalesce_skill_bonuses(dialect, &cls.effects);
    let progressions = split_class_progressions(cls)?;
    let mut feature_milestones: Vec<LiftedClassFeatureMilestone> = cls
        .features
        .iter()
        .map(|feat| LiftedClassFeatureMilestone {
            level: feat.level,
            slot_path: SlotPath::new(format!(
                "features.{class_slug}.L{}.{}",
                feat.level,
                slugify(&feat.name)
            )),
            name: feat.name.clone(),
            anchor: feat.anchor.clone(),
        })
        .collect();
    feature_milestones.sort_by(|a, b| a.level.cmp(&b.level).then_with(|| a.name.cmp(&b.name)));

    let mut scaling_tracks = Vec::new();
    if cls.casting.is_some() {
        scaling_tracks.push(ScalingTrackId::magic_table_level(&class_slug));
        scaling_tracks.push(ScalingTrackId::magic_caster_level(&class_slug));
    }

    Ok(LiftedClass {
        id: cls.id.clone(),
        name: cls.name.clone(),
        source_dialect: dialect,
        max_level: cls.max_level,
        chassis,
        skill_bonuses,
        progressions,
        feature_milestones,
        scaling_tracks,
    })
}

/// Statelessly lift a single [`TomlRace`] under `dialect` into abstract values (`U`).
pub fn lift_race(dialect: SourceDialect, race: &TomlRace) -> Result<LiftedRace, ImportError> {
    let skill_bonuses = lift_and_coalesce_skill_bonuses(dialect, &race.effects);
    let mut damage_reduction = Vec::with_capacity(race.damage_reduction.len());
    for dr in &race.damage_reduction {
        damage_reduction.push(lift_damage_reduction(dialect, dr)?);
    }
    Ok(LiftedRace {
        id: race.id.clone(),
        name: race.name.clone(),
        source_dialect: dialect,
        skill_bonuses,
        damage_reduction,
    })
}

/// Statelessly lift an expanded parametric monster row under `dialect` into abstract values (`U`).
fn lift_expanded_race(
    dialect: SourceDialect,
    row: &ExpandedBookRace,
) -> Result<LiftedRace, ImportError> {
    let skill_bonuses = lift_and_coalesce_skill_bonuses(dialect, &row.expanded.effects);
    let mut damage_reduction = Vec::with_capacity(row.raw_damage_reduction.len());
    for dr in &row.raw_damage_reduction {
        damage_reduction.push(lift_damage_reduction(dialect, dr)?);
    }
    Ok(LiftedRace {
        id: row.expanded.race.id.clone(),
        name: row.expanded.race.name.clone(),
        source_dialect: dialect,
        skill_bonuses,
        damage_reduction,
    })
}

/// Statelessly lift an entire [`BookManifestFile`] using an explicit [`SourceDialect`].
pub fn lift_book_with_dialect(
    book: &BookManifestFile,
    dialect: SourceDialect,
) -> Result<LiftedBook, ImportError> {
    let mut classes = Vec::with_capacity(book.classes.len());
    for cls in &book.classes {
        classes.push(lift_class(dialect, cls)?);
    }
    let expanded_races = expand_book_parametric_races(book)?;
    let mut races = Vec::with_capacity(book.races.len() + expanded_races.len());
    for race in &book.races {
        races.push(lift_race(dialect, race)?);
    }
    for row in &expanded_races {
        races.push(lift_expanded_race(dialect, row)?);
    }
    let mut template_damage_reduction = Vec::new();
    for tpl in &book.templates {
        if !tpl.damage_reduction.is_empty() {
            let mut lifted = Vec::with_capacity(tpl.damage_reduction.len());
            for dr in &tpl.damage_reduction {
                lifted.push(lift_damage_reduction(dialect, dr)?);
            }
            template_damage_reduction.push((tpl.id.clone(), lifted));
        }
    }
    Ok(LiftedBook {
        book_id: book.id.clone(),
        edition: book.edition.clone(),
        dialect,
        classes,
        races,
        template_damage_reduction,
    })
}

/// `Lift_30`: Stateless D&D 3.0e dialect normalizer (`TOML_30 -> U`).
pub fn lift_30(book: &BookManifestFile) -> Result<LiftedBook, ImportError> {
    lift_book_with_dialect(book, SourceDialect::Dnd30)
}

/// `Lift_35`: Stateless D&D 3.5e dialect normalizer (`TOML_35 -> U`).
pub fn lift_35(book: &BookManifestFile) -> Result<LiftedBook, ImportError> {
    lift_book_with_dialect(book, SourceDialect::Dnd35)
}

/// `Lift_Pf1`: Stateless Pathfinder 1e dialect normalizer (`TOML_PF1 -> U`).
pub fn lift_pf1(book: &BookManifestFile) -> Result<LiftedBook, ImportError> {
    lift_book_with_dialect(book, SourceDialect::Pf1)
}

/// Lift any [`BookManifestFile`] by inferring its [`SourceDialect`] from `book.edition`.
pub fn lift_book(book: &BookManifestFile) -> Result<LiftedBook, ImportError> {
    lift_book_with_dialect(book, SourceDialect::from_edition_str(&book.edition))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::books::entity_schema::TomlDamageReduction;
    use crate::books::extension_loader::load_extension_pack;
    use crate::books::presets::load_core_lenses_dir;
    use crate::books::{discover_book_manifests, read_book_manifest_with_modules};
    use pcgen_core::abstract_values::BypassFormula;
    use pcgen_core::coords::LensId;
    use pcgen_core::facet_mask::{FacetMask, ModifierClassification};
    use pcgen_core::rational::Rational;
    use pcgen_core::{
        AttackProgression, Effect, EffectAction, EffectPhase, Modifier, Provenance, SaveProgression,
    };
    use std::collections::BTreeMap;
    use std::path::PathBuf;

    fn repo_data_dir() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .join("data")
    }

    fn repo_extensions_dir() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .join("extensions")
    }

    fn rat(n: i64, d: i64) -> Rational {
        match Rational::new(n, d) {
            Ok(v) => v,
            Err(err) => panic!("invalid test rational {n}/{d}: {err}"),
        }
    }

    #[test]
    fn property_pi_compose_lift_equals_identity_across_30_35_and_pf1() {
        let presets = match load_core_lenses_dir(&repo_data_dir().join("lenses")) {
            Ok(map) => map,
            Err(err) => panic!("failed to load core lenses: {err}"),
        };

        // 1. Scalar (h, c) rank coordinate round-trip across half-ranks and integers 0..=23.
        let sample_ranks: Vec<Rational> = (0..=46).map(|half| rat(half, 2)).collect();
        for dialect in [
            SourceDialect::Dnd30,
            SourceDialect::Dnd35,
            SourceDialect::Pf1,
        ] {
            for &rank in &sample_ranks {
                let coord = lift_rank(dialect, rank);
                let round_tripped = project_rank(dialect, coord);
                assert_eq!(
                    round_tripped, rank,
                    "pi_d o Lift_d failed for dialect={dialect:?}, rank={rank}"
                );
            }
        }

        // 2. Full cut-level skill rank and class-skill round-trip for 3.0e, 3.5e, and PF1.
        let cases = [
            (SourceDialect::Dnd30, "dnd30"),
            (SourceDialect::Dnd35, "dnd35"),
            (SourceDialect::Pf1, "pf1_core"),
        ];
        for (dialect, lens_id) in cases {
            let preset = match presets.get(&LensId::new(lens_id)) {
                Some(p) => p,
                None => panic!("missing preset '{lens_id}'"),
            };

            // Assign a distinct non-zero rank to every non-subtrack skill in the cut.
            let mut input_ranks = Vec::new();
            let mut expected_ranks = BTreeMap::new();
            for (idx, skill) in preset.cut.skills.iter().enumerate() {
                if skill.sub_track.is_some() {
                    continue;
                }
                let rank = rat((idx as i64 % 12) + 1, 1);
                input_ranks.push((skill.name.clone(), rank));
                expected_ranks.insert(skill.id.clone(), rank);
            }
            let lifted_ranks = lift_skill_ranks(dialect, &input_ranks);
            let projected_ranks = project_skill_ranks(dialect, &preset.cut, &lifted_ranks);
            assert_eq!(
                projected_ranks, expected_ranks,
                "skill rank table pi_d o Lift_d != id_d for {lens_id}"
            );

            // Round-trip every alternating subset of non-subtrack class skills.
            let selected_names: Vec<String> = preset
                .cut
                .skills
                .iter()
                .enumerate()
                .filter(|(idx, s)| s.sub_track.is_none() && idx % 2 == 0)
                .map(|(_, s)| s.name.clone())
                .collect();
            let expected_ids: Vec<String> = preset
                .cut
                .skills
                .iter()
                .enumerate()
                .filter(|(idx, s)| s.sub_track.is_none() && idx % 2 == 0)
                .map(|(_, s)| s.id.clone())
                .collect();
            let lifted_cs = lift_class_skills(dialect, &selected_names);
            assert!(
                lifted_cs.unrecognized.is_empty(),
                "unrecognized skills in {lens_id}: {:?}",
                lifted_cs.unrecognized
            );
            let projected_ids = project_class_skills(&preset.cut, lifted_cs.mask);
            assert_eq!(
                projected_ids, expected_ids,
                "class skill pi_d o Lift_d != id_d for {lens_id}"
            );
        }

        // 3. BAB and Save grade round-trips.
        for prog in [
            AttackProgression::Full,
            AttackProgression::ThreeQuarter,
            AttackProgression::Half,
        ] {
            let grade = match lift_bab_grade(prog) {
                Some(g) => g,
                None => panic!("expected BabGrade for {prog:?}"),
            };
            assert_eq!(project_bab_grade(grade), prog);
        }
        for save in [SaveProgression::Good, SaveProgression::Poor] {
            let grade = match lift_save_grade(save) {
                Some(g) => g,
                None => panic!("expected SaveGrade for {save:?}"),
            };
            assert_eq!(project_save_grade(grade), save);
        }

        // 4. DR formula round-trips across 3.0e, 3.5e, and PF1.
        let dr_cases = [
            (SourceDialect::Dnd30, "10/+1"),
            (SourceDialect::Dnd30, "15/+2"),
            (SourceDialect::Dnd30, "30/+5"),
            (SourceDialect::Dnd35, "10/cold iron and good"),
            (SourceDialect::Dnd35, "5/bludgeoning or magic"),
            (SourceDialect::Dnd35, "15/-"),
            (SourceDialect::Pf1, "10/adamantine and epic"),
            (SourceDialect::Pf1, "5/silver or good"),
        ];
        for (dialect, raw) in dr_cases {
            let lifted =
                match lift_damage_reduction(dialect, &TomlDamageReduction::Simple(raw.to_string()))
                {
                    Ok(v) => v,
                    Err(err) => panic!("failed lifting DR '{raw}' in {dialect:?}: {err}"),
                };
            let projected = project_damage_reduction(dialect, &lifted);
            assert_eq!(projected, raw, "DR pi_d o Lift_d != id_d for '{raw}'");
            let re_lifted =
                match lift_damage_reduction(dialect, &TomlDamageReduction::Simple(projected)) {
                    Ok(v) => v,
                    Err(err) => panic!("failed re-lifting DR '{raw}': {err}"),
                };
            assert_eq!(re_lifted.bypass, lifted.bypass);
        }

        // 3.0e DR 10/+1 projects to 10/magic under 3.5e and PF1 lenses.
        let dr_30 = match lift_damage_reduction(
            SourceDialect::Dnd30,
            &TomlDamageReduction::Simple("10/+1".to_string()),
        ) {
            Ok(v) => v,
            Err(err) => panic!("lift 10/+1 failed: {err}"),
        };
        assert_eq!(dr_30.bypass, BypassFormula::atom("+1"));
        assert_eq!(
            project_damage_reduction(SourceDialect::Dnd30, &dr_30),
            "10/+1"
        );
        assert_eq!(
            project_damage_reduction(SourceDialect::Dnd35, &dr_30),
            "10/magic"
        );
        assert_eq!(
            project_damage_reduction(SourceDialect::Pf1, &dr_30),
            "10/magic"
        );
    }

    #[test]
    fn elf_racial_perception_bonus_coalesces_without_double_stacking_on_real_phb() {
        let phb_path = repo_data_dir().join("books").join("phb").join("book.toml");
        let (phb_book, _) = match read_book_manifest_with_modules(&phb_path) {
            Ok(v) => v,
            Err(err) => panic!("failed reading PHB book: {err}"),
        };
        let lifted_phb = match lift_35(&phb_book) {
            Ok(v) => v,
            Err(err) => panic!("lift_35(phb) failed: {err}"),
        };
        let elf = match lifted_phb.races.iter().find(|r| r.id == "Elf") {
            Some(r) => r,
            None => panic!("Elf race missing from PHB"),
        };

        // Elf's 3 separate +2 Listen, +2 Search, +2 Spot modifiers MUST coalesce into ONE FacetMask::PERCEPTION +2!
        assert_eq!(
            elf.skill_bonuses.len(),
            1,
            "Elf skill bonuses must coalesce into a single unified entry: {:?}",
            elf.skill_bonuses
        );
        let keen = &elf.skill_bonuses[0];
        assert_eq!(keen.mask, FacetMask::PERCEPTION);
        assert_eq!(keen.value, Rational::from_integer(2));
        assert_eq!(keen.bonus_type.as_deref(), Some("Racial"));
        assert_eq!(keen.coalesced_from, vec!["Listen", "Search", "Spot"]);

        let presets = match load_core_lenses_dir(&repo_data_dir().join("lenses")) {
            Ok(map) => map,
            Err(err) => panic!("failed loading core lenses: {err}"),
        };

        // Under 3.5e Cut: Unconditional +2 on Listen, Search, Spot — and nothing else.
        let cut_35 = &presets[&LensId::new("dnd35")].cut;
        let proj_35 = project_skill_bonuses(cut_35, &elf.skill_bonuses);
        assert_eq!(proj_35.len(), 3);
        let proj_35_ids: Vec<&str> = proj_35.iter().map(|p| p.skill_id.as_str()).collect();
        assert_eq!(proj_35_ids, vec!["listen", "search", "spot"]);
        assert!(proj_35.iter().all(
            |p| p.classification == ModifierClassification::Unconditional
                && p.value == Rational::from_integer(2)
        ));

        // Under PF1 Core Cut: EXACTLY ONE Unconditional +2 on Perception (NEVER +6!).
        let cut_pf1 = &presets[&LensId::new("pf1_core")].cut;
        let proj_pf1 = project_skill_bonuses(cut_pf1, &elf.skill_bonuses);
        assert_eq!(proj_pf1.len(), 1);
        assert_eq!(proj_pf1[0].skill_id, "perception");
        assert_eq!(
            proj_pf1[0].classification,
            ModifierClassification::Unconditional
        );
        assert_eq!(proj_pf1[0].value, Rational::from_integer(2));

        // Under PF1 Unchained Cut: Situational(PERCEPTION) +2 on Perception (excludes Sense Motive).
        let cut_unchained = &presets[&LensId::new("pf1_unchained")].cut;
        let proj_unchained = project_skill_bonuses(cut_unchained, &elf.skill_bonuses);
        assert_eq!(proj_unchained.len(), 1);
        assert_eq!(proj_unchained[0].skill_id, "perception");
        assert_eq!(
            proj_unchained[0].classification,
            ModifierClassification::Situational(FacetMask::PERCEPTION)
        );
        assert_eq!(proj_unchained[0].value, Rational::from_integer(2));

        // Under opt-in external pf1_crpg 11-skill cut: EXACTLY ONE Unconditional +2 on Perception.
        let crpg_pack = match load_extension_pack(&repo_extensions_dir().join("pf1_crpg")) {
            Ok(p) => p,
            Err(err) => panic!("failed loading pf1_crpg extension: {err}"),
        };
        let crpg_cut = match crpg_pack.lenses.values().next() {
            Some(preset) => &preset.cut,
            None => panic!("expected 11-skill lens in pf1_crpg pack"),
        };
        let proj_crpg = project_skill_bonuses(crpg_cut, &elf.skill_bonuses);
        assert_eq!(proj_crpg.len(), 1);
        assert_eq!(proj_crpg[0].skill_id, "perception");
        assert_eq!(
            proj_crpg[0].classification,
            ModifierClassification::Unconditional
        );
        assert_eq!(proj_crpg[0].value, Rational::from_integer(2));

        // Synthetic check: Ring of Jumping (+5 Jump) -> Situational(JUMP) on PF1 Acrobatics.
        let ring_effect = Effect {
            phase: EffectPhase::Equipment,
            condition: None,
            action: EffectAction::Modify {
                modifier: Modifier::add("SKILL.Jump", 5)
                    .typed("Competence")
                    .with_source(Provenance::new("DMG", "Ring of Jumping")),
            },
            source: Provenance::new("DMG", "Ring of Jumping"),
        };
        let ring_lifted = lift_and_coalesce_skill_bonuses(SourceDialect::Dnd35, &[ring_effect]);
        let ring_pf1 = project_skill_bonuses(cut_pf1, &ring_lifted);
        assert_eq!(ring_pf1.len(), 1);
        assert_eq!(ring_pf1[0].skill_id, "acrobatics");
        assert_eq!(
            ring_pf1[0].classification,
            ModifierClassification::Situational(FacetMask::JUMP)
        );
    }

    #[test]
    fn delta_auto_splitter_lifts_and_reconstructs_all_113_real_gladius_books() {
        let books_dir = repo_data_dir().join("books");
        let manifests = match discover_book_manifests(&books_dir) {
            Ok(list) => list,
            Err(err) => panic!("discover_book_manifests failed: {err}"),
        };
        assert!(
            manifests.len() >= 113,
            "expected at least 113 TOML books, found {}",
            manifests.len()
        );

        let mut total_classes = 0usize;
        let mut total_incremental_tracks = 0usize;
        let mut total_constant_tracks = 0usize;
        let mut total_dynamic_tracks = 0usize;
        let mut saw_scout_skirmish = false;
        let mut saw_ninja_sudden_strike = false;
        let mut saw_elemental_savant_resist = false;
        let mut saw_ghost_faced_killer = false;
        let mut saw_psychic_assassin = false;

        for book_path in &manifests {
            let (book, _) = match read_book_manifest_with_modules(book_path) {
                Ok(v) => v,
                Err(err) => panic!("failed reading {}: {err}", book_path.display()),
            };
            let lifted = match lift_book(&book) {
                Ok(v) => v,
                Err(err) => panic!("failed lifting book '{}': {err}", book.id),
            };
            total_classes += lifted.classes.len();

            for cls in &lifted.classes {
                assert!(cls
                    .chassis
                    .chassis_slot_paths
                    .iter()
                    .all(SlotPath::is_chassis));
                assert!(cls
                    .feature_milestones
                    .iter()
                    .all(|m| m.slot_path.is_feature()));

                for track in &cls.progressions {
                    assert!(track.slot_path.is_feature());
                    match &track.decomposition {
                        ProgressionDecomposition::Incremental { ticks, .. } => {
                            total_incremental_tracks += 1;
                            // Verify exact discrete-derivative reconstruction for every level 1..=max_level.
                            if !track.source_expression.starts_with("levels:") {
                                for lvl in 1..=track.max_level {
                                    let expected = match evaluate_class_expression_at(
                                        &cls.id,
                                        &track.source_expression,
                                        lvl,
                                    ) {
                                        Ok(v) => v,
                                        Err(err) => panic!(
                                            "re-eval failed on {}::{}: {err}",
                                            cls.id, track.track_name
                                        ),
                                    };
                                    let actual =
                                        match reconstruct_cumulative(&track.decomposition, lvl) {
                                            Some(v) => v,
                                            None => panic!("incremental track returned None"),
                                        };
                                    assert_eq!(
                                        actual, expected,
                                        "Delta sum mismatch at L{lvl} for {}::{} ({})",
                                        cls.id, track.track_name, track.source_expression
                                    );
                                }
                            }

                            if cls.id == "Scout"
                                && track.source_expression == "1+floor((ClassLevel_scout-1)/4)"
                            {
                                let tick_levels: Vec<u32> = ticks.iter().map(|t| t.level).collect();
                                assert_eq!(tick_levels, vec![1, 5, 9, 13, 17]);
                                saw_scout_skirmish = true;
                            }
                            if cls.id == "Ninja"
                                && track.source_expression == "floor((ClassLevel_ninja+1)/2)"
                            {
                                let tick_levels: Vec<u32> = ticks.iter().map(|t| t.level).collect();
                                assert_eq!(tick_levels, vec![1, 3, 5, 7, 9, 11, 13, 15, 17, 19]);
                                saw_ninja_sudden_strike = true;
                            }
                            if cls.id == "Elemental Savant"
                                && track.track_name == "ElementalSavantResistanceAmount"
                            {
                                let pairs: Vec<(u32, i64)> =
                                    ticks.iter().map(|t| (t.level, t.delta)).collect();
                                assert_eq!(pairs, vec![(1, 5), (4, 5), (7, 10)]);
                                saw_elemental_savant_resist = true;
                            }
                            if cls.id == "Ghost-Faced Killer" {
                                let tick_levels: Vec<u32> = ticks.iter().map(|t| t.level).collect();
                                assert_eq!(tick_levels, vec![2, 5, 8]);
                                saw_ghost_faced_killer = true;
                            }
                            if cls.id == "Psychic Assassin"
                                && track.source_expression.contains("ceil(")
                            {
                                let tick_levels: Vec<u32> = ticks.iter().map(|t| t.level).collect();
                                assert_eq!(tick_levels, vec![1, 3, 5, 7, 9]);
                                saw_psychic_assassin = true;
                            }
                        }
                        ProgressionDecomposition::Constant { .. } => {
                            total_constant_tracks += 1;
                        }
                        ProgressionDecomposition::Dynamic {
                            external_vars,
                            activation_level,
                        } => {
                            total_dynamic_tracks += 1;
                            assert!(!external_vars.is_empty());
                            if cls.id == "Factotum" && track.track_name == "OpportunisticPietyUses"
                            {
                                assert_eq!(*activation_level, Some(5));
                            }
                        }
                    }
                }
            }
        }

        assert!(
            total_classes >= 800,
            "expected 800+ classes, got {total_classes}"
        );
        assert!(
            total_incremental_tracks >= 500,
            "expected 500+ incremental tracks, got {total_incremental_tracks}"
        );
        assert!(total_constant_tracks > 0);
        assert!(total_dynamic_tracks > 0);
        assert!(
            saw_scout_skirmish,
            "missing Scout skirmish progression check"
        );
        assert!(
            saw_ninja_sudden_strike,
            "missing Ninja sudden strike progression check"
        );
        assert!(
            saw_elemental_savant_resist,
            "missing Elemental Savant resistance progression check"
        );
        assert!(
            saw_ghost_faced_killer,
            "missing Ghost-Faced Killer hyphenated formula check"
        );
        assert!(
            saw_psychic_assassin,
            "missing Psychic Assassin ceil() formula check"
        );
    }

    #[test]
    fn coalescing_preserves_distinct_sources_untyped_stacks_and_handles_utf8_targets() {
        let untyped_a = Effect {
            phase: EffectPhase::Feat,
            condition: None,
            action: EffectAction::Modify {
                modifier: Modifier::add("SKILL.Spot", 2)
                    .with_source(Provenance::new("PHB", "Feature A")),
            },
            source: Provenance::new("PHB", "Feature A"),
        };
        let untyped_b = Effect {
            phase: EffectPhase::Feat,
            condition: None,
            action: EffectAction::Modify {
                modifier: Modifier::add("SKILL.Spot", 2)
                    .with_source(Provenance::new("CAdv", "Feature B")),
            },
            source: Provenance::new("CAdv", "Feature B"),
        };
        let same_source_overlap_untyped = Effect {
            phase: EffectPhase::Feat,
            condition: None,
            action: EffectAction::Modify {
                modifier: Modifier::add("SKILL.Spot", 2)
                    .with_source(Provenance::new("PHB", "Feature A")),
            },
            source: Provenance::new("PHB", "Feature A"),
        };
        let utf8_non_skill = Effect {
            phase: EffectPhase::Feat,
            condition: None,
            action: EffectAction::Modify {
                modifier: Modifier::add("技能.Spot", 2)
                    .with_source(Provenance::new("HB", "Multi-byte UTF-8 target")),
            },
            source: Provenance::new("HB", "Multi-byte UTF-8 target"),
        };

        let lifted = lift_and_coalesce_skill_bonuses(
            SourceDialect::Dnd35,
            &[
                untyped_a,
                untyped_b,
                same_source_overlap_untyped,
                utf8_non_skill,
            ],
        );
        // None of the three overlapping untyped +2 Spot bonuses may be dropped, and UTF-8 target never panics.
        assert_eq!(lifted.len(), 3);
        assert_eq!(lifted[0].source, Provenance::new("PHB", "Feature A"));
        assert_eq!(lifted[1].source, Provenance::new("CAdv", "Feature B"));
        assert_eq!(lifted[2].source, Provenance::new("PHB", "Feature A"));

        // Distinct-source typed bonuses on different facets also preserve separate provenance.
        let racial_a = Effect {
            phase: EffectPhase::Race,
            condition: None,
            action: EffectAction::Modify {
                modifier: Modifier::add("SKILL.Listen", 2)
                    .typed("Racial")
                    .with_source(Provenance::new("PHB", "Source One")),
            },
            source: Provenance::new("PHB", "Source One"),
        };
        let racial_b = Effect {
            phase: EffectPhase::Race,
            condition: None,
            action: EffectAction::Modify {
                modifier: Modifier::add("SKILL.Spot", 2)
                    .typed("Racial")
                    .with_source(Provenance::new("PHB", "Source Two")),
            },
            source: Provenance::new("PHB", "Source Two"),
        };
        let distinct_typed =
            lift_and_coalesce_skill_bonuses(SourceDialect::Dnd35, &[racial_a, racial_b]);
        assert_eq!(distinct_typed.len(), 2);
    }

    #[test]
    fn cross_class_level_formula_classifies_as_dynamic_not_incremental() {
        let decomp = match split_progression_expression(
            "Ranger",
            20,
            "ClassLevel_ranger + ClassLevel_paladin",
        ) {
            Ok(v) => v,
            Err(err) => panic!("split_progression_expression failed: {err}"),
        };
        assert_eq!(
            decomp,
            ProgressionDecomposition::Dynamic {
                external_vars: vec!["ClassLevel_paladin".to_string()],
                activation_level: Some(1),
            }
        );
    }
}
