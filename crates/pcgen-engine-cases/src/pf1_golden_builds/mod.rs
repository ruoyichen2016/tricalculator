//! Pathfinder 1e and mixed-edition (3.5e / PF1) golden character build verification suite.
//!
//! Loads canonical builds from `data/cases/pf1-golden-builds.json` and verifies each build
//! honestly against live `Engine::evaluate`, `Engine::audit_build`, PF1 CMB/CMD evaluation,
//! `FacetMask` projected skills, multi-modal weapons, and per-build PF1 subsystem probes.

mod checks;
mod pack_project;
mod probes;

pub use pack_project::project_pf1_rule_pack;

use pcgen_core::advancement::{AdvancementFrame, AdvancementLane};
use pcgen_core::build::{Acquisition, BuildEvent, BuildHistory};
use pcgen_core::coords::LensId;
use pcgen_core::decisions::DecisionRecord;
use pcgen_core::magic::CreationBonusLanguage;
use pcgen_core::rule_lens::RuleLens;
use pcgen_engine::{CharacterDraft, DraftSpell, Engine, EngineError, EngineResult};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::OnceLock;

/// One level-up advancement frame in a PF1 or mixed-edition golden build.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Pf1BuildFrame {
    pub character_level: u32,
    pub class_id: String,
    pub class_level: u32,
    pub hp_roll: i32,
    #[serde(default)]
    pub archetype: Option<String>,
    #[serde(default)]
    pub advances: Vec<String>,
    #[serde(default)]
    pub frame_lens: Option<String>,
}

/// One permanent or daily decision record attached to a golden build.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Pf1BuildDecision {
    pub slot_path: String,
    pub at_level: u32,
    pub value: String,
    #[serde(default)]
    pub owner_class: Option<String>,
}

/// Spell entry attached to a golden build.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Pf1BuildSpell {
    pub name: String,
    pub level: u32,
    pub class_id: String,
}

/// Expected multi-modal weapon usage modes on `CharacterSnapshot::multi_modal_weapons`.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Pf1WeaponModeExpectation {
    pub weapon_id: String,
    pub expected_modes: Vec<String>,
}

/// Signature live PF1 subsystem verification probe executed alongside snapshot checks.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Pf1SubsystemProbe {
    HybridEldritchScion {
        expected_warblade_initiator_level: u32,
    },
    FlyingBladeParryAndSacredWeapon {
        swashbuckler_level: u32,
        expected_precise_strike_bonus: i32,
        expected_sacred_die_sides: u32,
    },
    ArcanistQuickStudyMetamixing {
        expected_reservoir_after_quick_study: u32,
        expected_reservoir_after_metamixing: u32,
        expected_combined_slot_level: u32,
    },
    MysticTheurgeDualTrack {
        expected_wizard_table_level: i32,
        expected_cleric_table_level: i32,
        expected_wizard_free_scribes: u32,
    },
    DragonDiscipleSplitTracks {
        expected_draconic_bloodline_level: i32,
        expected_sorcerer_table_level: i32,
        expected_effective_str: i32,
    },
    EvangelistAlignedClass {
        prestige_levels: u32,
        base_class_levels: u32,
        expected_effective_feature_level: u32,
    },
    InquisitorDualPetCap {
        expected_effective_pet_level: i32,
    },
    BrawlerMartialFlexibility {
        brawler_level: u32,
        expected_active_flex_count: usize,
    },
    SkaldInspiredRage {
        skald_level: u32,
        expected_affected_allies: usize,
    },
    ScaledFistKiPowerRetention {
        expected_retained_slot: String,
    },
    WitchHexesAndCackle {
        witch_level: u32,
        expected_extended_count: usize,
        expected_skipped_count: usize,
    },
    FeaturedRaceAncestryAndArt {
        expected_species_family: String,
        expected_counts_as: Vec<String>,
        expected_art_ids: Vec<String>,
        #[serde(default)]
        expected_conflicting_arts: Vec<(String, String)>,
    },
}

/// Concrete numerical and structural assertions for a golden PF1 or hybrid build.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Pf1GoldenExpectations {
    pub total_level: u32,
    pub base_attack_bonus: i32,
    pub saves: BTreeMap<String, i32>,
    pub hit_points: i32,
    pub armor_class: i32,
    pub touch_ac: i32,
    pub flat_footed_ac: i32,
    pub cmb: i32,
    pub cmd: i32,
    pub projected_skill_count_min: usize,
    #[serde(default)]
    pub projected_skills: BTreeMap<String, i32>,
    #[serde(default)]
    pub spell_slots: BTreeMap<String, u32>,
    #[serde(default)]
    pub caster_levels: BTreeMap<String, i32>,
    #[serde(default)]
    pub multi_modal_weapons: Vec<Pf1WeaponModeExpectation>,
    pub build_audit_clean: bool,
    #[serde(default)]
    pub subsystem_probes: Vec<Pf1SubsystemProbe>,
}

/// One canonical PF1 or mixed-edition golden character build specification.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Pf1GoldenBuildCase {
    pub id: String,
    pub name: String,
    pub profile: String,
    pub active_lens_id: String,
    pub race_id: String,
    pub alignment: String,
    #[serde(default)]
    pub deity: Option<String>,
    pub stats: BTreeMap<String, i32>,
    pub frames: Vec<Pf1BuildFrame>,
    #[serde(default)]
    pub decisions: Vec<Pf1BuildDecision>,
    #[serde(default)]
    pub feats: Vec<(u32, String)>,
    #[serde(default)]
    pub skills: BTreeMap<String, f64>,
    #[serde(default)]
    pub equipment: Vec<String>,
    #[serde(default)]
    pub spells: Vec<Pf1BuildSpell>,
    #[serde(default)]
    pub languages: Vec<String>,
    pub expected: Pf1GoldenExpectations,
}

/// One structured verification check result for a PF1 golden build.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct Pf1GoldenCheckResult {
    pub check: String,
    pub expected: String,
    pub actual: String,
    pub passed: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub diagnostic: Option<String>,
}

/// Complete audit report for one PF1 or mixed-edition golden build.
#[derive(Debug, Serialize)]
pub struct Pf1GoldenBuildReport {
    pub id: String,
    pub title: String,
    pub profile: String,
    pub acquisition: pcgen_engine::build::BuildAudit,
    pub claims: Vec<(String, String)>,
    pub checks: Vec<Pf1GoldenCheckResult>,
    pub verified: bool,
}

impl Pf1GoldenBuildCase {
    /// Returns the process-cached catalog of embedded PF1 golden builds.
    pub fn all_cached() -> EngineResult<&'static BTreeMap<String, Self>> {
        static CASES: OnceLock<EngineResult<BTreeMap<String, Pf1GoldenBuildCase>>> =
            OnceLock::new();
        CASES
            .get_or_init(|| {
                serde_json::from_str(include_str!(
                    "../../../../data/cases/pf1-golden-builds.json"
                ))
                .map_err(|err| {
                    EngineError::rule_data(format!("embedded pf1-golden-builds JSON: {err}"))
                })
            })
            .as_ref()
            .map_err(Clone::clone)
    }

    /// Clones the full map of PF1 golden builds.
    pub fn load_all() -> EngineResult<BTreeMap<String, Self>> {
        Self::all_cached().cloned()
    }

    /// Loads one named PF1 golden build case.
    pub fn load(id: &str) -> EngineResult<Self> {
        Self::all_cached()?.get(id).cloned().ok_or_else(|| {
            EngineError::invalid_input(format!("Unknown PF1 golden build case `{id}`"))
        })
    }

    /// Materializes a [`CharacterDraft`] with advancement frames, decisions, feats, skills,
    /// equipment, spells, active lens, and chronological `BuildHistory`.
    pub fn to_draft(&self) -> CharacterDraft {
        let mut advancement = Vec::with_capacity(self.frames.len());
        for frame_spec in &self.frames {
            let mut lane = AdvancementLane::primary(
                &frame_spec.class_id,
                frame_spec.class_level,
                frame_spec.hp_roll,
                0,
            );
            lane.archetype = frame_spec.archetype.clone();
            lane.advances = frame_spec.advances.clone();
            let mut frame = AdvancementFrame::new(frame_spec.character_level, vec![lane]);
            if let Some(lens_tag) = frame_spec.frame_lens.as_deref() {
                if let Some(frame_lens) = resolve_frame_lens(lens_tag) {
                    frame = frame.with_frame_lens(frame_lens);
                }
            }
            advancement.push(frame);
        }

        let decisions = self
            .decisions
            .iter()
            .map(|dec| {
                let mut rec =
                    DecisionRecord::permanent(dec.slot_path.as_str(), dec.at_level, &dec.value);
                if let Some(owner) = &dec.owner_class {
                    rec = rec.with_owner_class(owner.clone());
                }
                rec
            })
            .collect();

        let abilities = self
            .feats
            .iter()
            .map(|(_, feat)| ("FEAT".to_string(), feat.clone()))
            .collect();

        let spells = self
            .spells
            .iter()
            .map(|sp| DraftSpell {
                name: sp.name.clone(),
                level: sp.level,
                class_id: Some(sp.class_id.clone()),
                times_memorized: 0,
                book: None,
            })
            .collect();

        let recorded_through = self
            .frames
            .iter()
            .map(|frame| frame.character_level)
            .max()
            .unwrap_or(0);
        let mut events: Vec<BuildEvent> = self
            .feats
            .iter()
            .map(|(level, name)| BuildEvent {
                level: *level,
                action: Acquisition::Feat { name: name.clone() },
            })
            .collect();
        for (skill_name, &total_ranks) in &self.skills {
            let whole = total_ranks.floor().max(0.0) as u32;
            let cap = whole.min(recorded_through.max(1));
            for lvl in 1..=cap {
                events.push(BuildEvent {
                    level: lvl,
                    action: Acquisition::Skill {
                        name: skill_name.clone(),
                        ranks: 1.0,
                    },
                });
            }
        }
        events.sort_by_key(|ev| ev.level);

        let creation_bonus_languages = self
            .languages
            .iter()
            .enumerate()
            .map(|(idx, lang)| {
                (
                    (idx + 1) as u32,
                    CreationBonusLanguage {
                        language: lang.clone(),
                        capacity: 1,
                        wu_jen_substitution: false,
                        eligibility_source: "character_creation".to_string(),
                    },
                )
            })
            .collect();

        CharacterDraft {
            id: self.id.clone(),
            name: self.name.clone(),
            race_id: self.race_id.clone(),
            alignment: self.alignment.clone(),
            deity: self.deity.clone(),
            stats: self.stats.clone(),
            advancement,
            decisions,
            abilities,
            skills: self.skills.clone(),
            equipment: self.equipment.clone(),
            spells,
            creation_bonus_languages,
            active_lens_id: Some(LensId::new(&self.active_lens_id)),
            build_history: Some(BuildHistory {
                initial_stats: self.stats.clone(),
                initial_alignment: self.alignment.clone(),
                recorded_through,
                events,
            }),
            ..CharacterDraft::default()
        }
    }
}

fn resolve_frame_lens(tag: &str) -> Option<pcgen_core::rule_lens::FrameLens> {
    match tag {
        "dnd30" => Some(RuleLens::dnd30().frame),
        "dnd35" => Some(RuleLens::dnd35().frame),
        "pf1_core" => Some(RuleLens::pf1_core().frame),
        "pf1_unchained" => Some(RuleLens::pf1_unchained().frame),
        _ => None,
    }
}

/// Evaluates and audits a named PF1 or mixed-edition golden build against `engine`.
pub fn audit_pf1_golden_build(engine: &Engine, id: &str) -> EngineResult<Pf1GoldenBuildReport> {
    let case = Pf1GoldenBuildCase::load(id)?;
    Ok(audit_pf1_golden_build_with(engine, &case))
}

/// Evaluates and audits an explicit [`Pf1GoldenBuildCase`] against `engine`.
pub fn audit_pf1_golden_build_with(
    engine: &Engine,
    case: &Pf1GoldenBuildCase,
) -> Pf1GoldenBuildReport {
    let draft = case.to_draft();
    let snap = engine.evaluate(&draft);
    let acquisition = engine.audit_build(&draft);

    let mut check_results = checks::evaluate_snapshot_checks(&draft, &snap, &acquisition, case);
    check_results.extend(probes::evaluate_subsystem_probes(
        engine, &draft, &snap, case,
    ));

    let verified = check_results.iter().all(|c| c.passed);
    let claims = check_results
        .iter()
        .map(|c| {
            let status_text = match &c.diagnostic {
                Some(diag) => format!("FAILED: {diag}"),
                None => format!("Verified: {}", c.actual),
            };
            (c.check.clone(), status_text)
        })
        .collect();

    Pf1GoldenBuildReport {
        id: case.id.clone(),
        title: case.name.clone(),
        profile: case.profile.clone(),
        acquisition,
        claims,
        checks: check_results,
        verified,
    }
}
