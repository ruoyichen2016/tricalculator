//! MinMax Forum / CharOp 20-level canonical builds and bounded RAW audits.
use pcgen_core::AdvancementFrame;
use pcgen_engine::{CharacterDraft, DraftSpell, Engine, EngineError, EngineResult};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::OnceLock;

fn fmt_level_map<V: std::fmt::Display>(map: &BTreeMap<String, V>) -> String {
    if map.is_empty() {
        "none".to_string()
    } else {
        map.iter()
            .map(|(k, v)| format!("{k} {v}"))
            .collect::<Vec<_>>()
            .join(", ")
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct MinMaxSpellEntry {
    pub name: String,
    pub level: u32,
    pub class_id: String,
}

/// Pending annotations are confined to the named case report; the shared
/// acquisition validator still returns the original failed decisions.
#[derive(Debug, Clone, Deserialize)]
pub struct PendingEntryRuling {
    pub level: u32,
    pub class_id: String,
    pub requirement_contains: String,
    pub note: String,
}

/// An entry condition whose historical evidence is not represented by a
/// decision in the shared acquisition model. This never grants qualification.
#[derive(Debug, Clone, Deserialize)]
pub struct PendingEntryEvidence {
    pub level: u32,
    pub class_id: String,
    pub note: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct MinMaxBuildCase {
    pub id: String,
    #[serde(default)]
    pub entry_rulings: Vec<PendingEntryRuling>,
    #[serde(default)]
    pub pending_entry_evidence: Vec<PendingEntryEvidence>,
    pub name: String,
    pub race_id: String,
    pub alignment: String,
    #[serde(default)]
    pub deity: Option<String>,
    #[serde(default)]
    pub domains: Vec<String>,
    pub stats: BTreeMap<String, i32>,
    #[serde(default)]
    pub monk_bonus_feats: BTreeMap<u32, pcgen_core::character::MonkBonusFeat>,
    #[serde(default)]
    pub choices: BTreeMap<String, String>,
    #[serde(default)]
    pub acquisition_events: Vec<pcgen_core::build::BuildEvent>,
    pub skills: BTreeMap<String, f64>,
    #[serde(default)]
    pub active_states: Vec<String>,
    #[serde(default)]
    pub spells: Vec<MinMaxSpellEntry>,
    pub levels: Vec<String>,
    pub feats: Vec<(u32, String)>,
}

impl MinMaxBuildCase {
    pub fn all_cached() -> EngineResult<&'static BTreeMap<String, Self>> {
        static CASES: OnceLock<EngineResult<BTreeMap<String, MinMaxBuildCase>>> = OnceLock::new();
        CASES
            .get_or_init(|| {
                serde_json::from_str(include_str!("../../../data/cases/minmax-builds.json"))
                    .map_err(|e| {
                        EngineError::rule_data(format!("embedded minmax-builds JSON: {e}"))
                    })
            })
            .as_ref()
            .map_err(Clone::clone)
    }

    pub fn load_all() -> EngineResult<BTreeMap<String, Self>> {
        Self::all_cached().cloned()
    }

    pub fn load(id: &str) -> EngineResult<Self> {
        Self::all_cached()?
            .get(id)
            .cloned()
            .ok_or_else(|| EngineError::invalid_input(format!("Unknown MinMax case `{id}`")))
    }

    pub fn character(&self, through: u32) -> CharacterDraft {
        let mut draft = CharacterDraft {
            name: self.name.clone(),
            race_id: self.race_id.clone(),
            alignment: self.alignment.clone(),
            deity: self.deity.clone(),
            domains: self.domains.clone(),
            stats: self.stats.clone(),
            monk_bonus_feats: self.monk_bonus_feats.clone(),
            choices: self.choices.clone(),
            skills: self.skills.clone(),
            active_states: self.active_states.clone(),
            spells: self
                .spells
                .iter()
                .map(|s| DraftSpell {
                    name: s.name.clone(),
                    level: s.level,
                    class_id: Some(s.class_id.clone()),
                    times_memorized: 0,
                    book: None,
                })
                .collect(),
            abilities: self
                .feats
                .iter()
                .filter(|(lvl, _)| *lvl <= through)
                .map(|(_, feat)| ("FEAT".to_string(), feat.clone()))
                .collect(),
            ..Default::default()
        };

        let mut counts: BTreeMap<&str, u32> = BTreeMap::new();
        for (idx, class_name) in self.levels.iter().take(through as usize).enumerate() {
            let class_lvl = {
                let entry = counts.entry(class_name.as_str()).or_insert(0);
                *entry += 1;
                *entry
            };
            let mut frame = AdvancementFrame::single(idx as u32 + 1, class_name, class_lvl, 0, 0);
            match (self.id.as_str(), class_name.as_str(), class_lvl) {
                ("sorcadin", "Spellsword", 1)
                | ("sorcadin", "Abjurant Champion", _)
                | ("sorcadin", "Sacred Exorcist", _)
                | ("mailman", "Mindbender", 1)
                | ("mailman", "Incantatrix", _)
                | ("mailman", "Archmage", _) => {
                    frame.lanes[0].advances.push("Sorcerer".into());
                }
                ("ultimate-magus", "Archmage", _) => {
                    frame.lanes[0].advances.push("Wizard".into());
                }
                ("killer-gnome", "Master Specialist", _)
                | ("killer-gnome", "Shadowcraft Mage", _)
                | ("killer-gnome", "Archmage", _)
                | ("killer-gnome", "Incantatrix", _) => {
                    frame.lanes[0].advances.push("Wizard".into());
                }
                ("jade-phoenix-gish", "Jade Phoenix Mage", lvl)
                    if [2, 3, 4, 5, 7, 8, 9, 10].contains(&lvl) =>
                {
                    frame.lanes[0].advances.push("Wizard".into());
                }
                ("jade-phoenix-gish", "Abjurant Champion", _) => {
                    frame.lanes[0].advances.push("Wizard".into());
                }
                ("ur-theurge", "Mindbender", 1) | ("ur-theurge", "Archmage", _) => {
                    frame.lanes[0].advances.push("Wizard".into());
                }
                ("ur-theurge", "Mystic Theurge", _) => {
                    frame.lanes[0].advances.push("Wizard".into());
                    frame.lanes[0].advances.push("Ur-Priest".into());
                }
                ("ruby-knight-windicator", "Ruby Knight Vindicator", lvl)
                    if [2, 3, 4, 5, 7, 8, 9, 10].contains(&lvl) =>
                {
                    frame.lanes[0].advances.push("Cleric".into());
                }
                ("ruby-knight-windicator", "Sacred Exorcist", _)
                | ("codzilla-dmm-cleric", "Divine Oracle", _)
                | ("codzilla-dmm-cleric", "Radiant Servant of Pelor", _)
                | ("codzilla-dmm-cleric", "Contemplative", _) => {
                    frame.lanes[0].advances.push("Cleric".into());
                }
                ("rainbow-warsnake", "Rainbow Servant", _)
                | ("rainbow-warsnake", "Sacred Exorcist", _)
                | ("rainbow-warsnake", "Abjurant Champion", _) => {
                    frame.lanes[0].advances.push("Warmage".into());
                }
                ("planar-shepherd", "Planar Shepherd" | "Contemplative", _) => {
                    frame.lanes[0].advances.push("Druid".into());
                }
                ("hellfire-glaivelock", "Mindbender" | "Hellfire Warlock", _) => {
                    frame.lanes[0].advances.push("Warlock".into());
                }
                ("malconvoker-summoner", "Master Specialist" | "Archmage", _)
                | ("malconvoker-summoner", "Malconvoker", 2..=9) => {
                    frame.lanes[0].advances.push("Wizard".into());
                }
                (
                    "dweomerkeeper-cheater",
                    "Divine Oracle" | "Sacred Exorcist" | "Dweomerkeeper",
                    _,
                ) => {
                    frame.lanes[0].advances.push("Cleric".into());
                }
                ("spelldancer-persister", "Spelldancer" | "Incantatrix", _)
                | ("halruaan-circle-archmage", "Halruaan Elder" | "Archmage", _) => {
                    frame.lanes[0].advances.push("Wizard".into());
                }
                ("ordained-holy-warrior", "Ordained Champion", 2 | 3 | 5)
                | (
                    "ordained-holy-warrior",
                    "Ruby Knight Vindicator",
                    2 | 3 | 4 | 5 | 7 | 8 | 9 | 10,
                ) => {
                    frame.lanes[0].advances.push("Cleric".into());
                }
                ("thrallherd-overlord", "Thrallherd", 2..=9) => {
                    frame.lanes[0].advances.push("Psion".into());
                }
                ("sublime-fochlucan-lyrist", "Fochlucan Lyrist", _) => {
                    frame.lanes[0]
                        .advances
                        .extend(["Sublime Chord".into(), "Druid".into()]);
                }
                ("dragonfire-snowflake-bard", "Lyric Thaumaturge", _) => {
                    frame.lanes[0].advances.push("Bard".into());
                }
                ("noctumancer-shadow-lord", "Noctumancer" | "Archmage", _) => {
                    frame.lanes[0].advances.push("Wizard".into());
                }
                ("uncanny-legacy-hellfire", "Hellfire Warlock", _)
                | ("uncanny-legacy-hellfire", "Uncanny Trickster", 2 | 3)
                | ("uncanny-legacy-hellfire", "Legacy Champion", 2..=6) => {
                    frame.lanes[0].advances.push("Warlock".into());
                }
                ("dweomerkeeper-supernatural-spell", "Mystic Theurge", _) => {
                    frame.lanes[0]
                        .advances
                        .extend(["Wizard".into(), "Cleric".into()]);
                }
                ("dweomerkeeper-supernatural-spell", "Dweomerkeeper", _) => {
                    frame.lanes[0].advances.push("Cleric".into());
                }
                ("suel-arcanamach-virtuoso", "Abjurant Champion", _) => {
                    frame.lanes[0].advances.push("Suel Arcanamach".into());
                }
                ("suel-arcanamach-virtuoso", "Virtuoso", 2..=4) => {
                    frame.lanes[0].advances.push("Sublime Chord".into());
                }
                ("sand-shaper-dry-lich", "Geomancer", _)
                | ("sand-shaper-dry-lich", "Sand Shaper", 2) => {
                    frame.lanes[0].advances.push("Wizard".into());
                }
                ("sand-shaper-dry-lich", "Walker in the Waste", 1..=4 | 6..=9) => {
                    frame.lanes[0].advances.push("Cleric".into());
                }
                ("thrallherd-mind-controller", "Thrallherd", 2..=9) => {
                    frame.lanes[0].advances.push("Psion".into());
                }
                ("arcane-hierophant-theurge", "Mystic Theurge" | "Arcane Hierophant", _) => {
                    frame.lanes[0]
                        .advances
                        .extend(["Wizard".into(), "Druid".into()]);
                }
                ("frost-mage-cryomancer", "Frost Mage" | "Archmage", _)
                | ("wild-fatespinner-savant", "Wild Mage", _)
                | ("wild-fatespinner-savant", "Fatespinner", 1..=4) => {
                    frame.lanes[0].advances.push("Wizard".into());
                }
                ("anarchic-constructor-savant", "Anarchic Initiate", _)
                | ("anarchic-constructor-savant", "Constructor", 2..=10) => {
                    frame.lanes[0].advances.push("Psion".into());
                }
                ("warmind-sweeping-slayer", "War Mind", _)
                | ("warmind-sweeping-slayer", "Illithid Slayer", 2..=10) => {
                    frame.lanes[0].advances.push("Psychic Warrior".into());
                }
                ("enlightened-fist-carmendine", "Enlightened Fist", 2..=5 | 7..=10)
                | ("enlightened-fist-carmendine", "Abjurant Champion", _)
                | ("geometer-elemental-savant", "Elemental Savant", 1..=4 | 6..=9)
                | ("geometer-elemental-savant", "Geometer", _) => {
                    frame.lanes[0].advances.push("Wizard".into());
                }
                ("tashalatora-zuoken-monk", "Fist of Zuoken", _) => {
                    frame.lanes[0].advances.push("Psychic Warrior".into());
                }
                ("runescarred-natures-warrior", "Nature's Warrior", 2 | 4) => {
                    frame.lanes[0].advances.push("Druid".into());
                }
                ("bone-knight-templar", "Bone Knight", 2..=10) => {
                    frame.lanes[0].advances.push("Cleric".into());
                }
                ("shadow-adept-wyrm-wizard", "Shadow Adept", _)
                | ("shadow-adept-wyrm-wizard", "Wyrm Wizard", 1 | 3..=5)
                | ("midnight-wyrm-savant", "Wyrm Wizard", 1 | 3..=5 | 7..=10)
                | ("midnight-wyrm-savant", "Shadow Adept", _) => {
                    frame.lanes[0].advances.push("Wizard".into());
                }
                ("stormlord-hammer-moradin", "Stormlord", _) => {
                    frame.lanes[0].advances.push("Cleric".into());
                }
                ("sapphire-forgemaster-hierarch", "Sapphire Hierarch", _)
                | ("sacred-fist-tattooed-monk", "Sacred Fist", 1..=3 | 5..=7 | 9..=10)
                | ("hospitaler-cavalier-champion", "Hospitaler", 1 | 2 | 4 | 5 | 7 | 8 | 10) => {
                    frame.lanes[0].advances.push("Cleric".into());
                }
                ("soulcaster-blood-magus", "Soulcaster", _)
                | ("soulcaster-blood-magus", "Blood Magus", 2..=4 | 6..=10)
                | ("knight-phantom-cavalier", "Knight Phantom", 2..=10)
                | ("blood-magus-skin-acolyte", "Blood Magus", 2..=4 | 6..=10)
                | ("blood-magus-skin-acolyte", "Acolyte of the Skin", 2 | 4 | 6 | 8 | 10) => {
                    frame.lanes[0].advances.push("Wizard".into());
                }
                ("green-star-silver-pyromancer", "Silver Pyromancer", 2..=5)
                | ("green-star-silver-pyromancer", "Green Star Adept", 2 | 4 | 6 | 8 | 10) => {
                    frame.lanes[0].advances.push("Wizard".into());
                }
                ("stormcaster-wavekeeper-tempest", "Stormcaster", 1..=4 | 6..=10)
                | ("stormcaster-wavekeeper-tempest", "Wavekeeper", _) => {
                    frame.lanes[0].advances.push("Druid".into());
                }
                ("shining-blade-exorcist", "Exorcist of the Silver Flame", 2..=10)
                | ("shining-blade-exorcist", "Shining Blade of Heironeous", 2 | 4 | 6 | 8 | 10)
                | ("alchemist-savant-exorcist", "Alchemist Savant", _)
                | ("alchemist-savant-exorcist", "Exorcist of the Silver Flame", 2..=10) => {
                    frame.lanes[0].advances.push("Cleric".into());
                }
                ("windwalker-darkwood-stalker", "Windwalker", _) => {
                    frame.lanes[0].advances.push("Druid".into());
                }
                ("flayerspawn-ectopic-adept", "Flayerspawn Psychic", 2 | 4 | 5 | 7 | 8 | 10)
                | ("flayerspawn-ectopic-adept", "Ectopic Adept", 2..=5)
                | ("quori-mindhunter-ectopic", "Quori Mindhunter", 1..=4)
                | ("quori-mindhunter-ectopic", "Ectopic Adept", 2..=5)
                | ("quori-mindhunter-ectopic", "Flayerspawn Psychic", 2 | 4 | 5 | 7 | 8 | 10) => {
                    frame.lanes[0].advances.push("Psion".into());
                }
                _ => {}
            }
            draft.advancement.push(frame);
        }
        if !self.acquisition_events.is_empty() {
            use pcgen_core::build::{Acquisition, BuildEvent, BuildHistory};
            let mut events: Vec<_> = self
                .feats
                .iter()
                .filter(|(level, _)| *level <= through)
                .map(|(level, name)| BuildEvent {
                    level: *level,
                    action: Acquisition::Feat { name: name.clone() },
                })
                .collect();
            events.extend(
                self.acquisition_events
                    .iter()
                    .filter(|event| event.level <= through)
                    .cloned(),
            );
            if through >= 1 {
                for (key, value) in &self.choices {
                    let already_recorded = events.iter().any(|event| {
                        matches!(&event.action, Acquisition::Choice { key: k, .. } if k == key)
                    });
                    if !already_recorded {
                        events.push(BuildEvent {
                            level: 1,
                            action: Acquisition::Choice {
                                key: key.clone(),
                                value: value.clone(),
                            },
                        });
                    }
                }
            }
            events.sort_by_key(|event| event.level);
            draft.build_history = Some(BuildHistory {
                initial_stats: self.stats.clone(),
                initial_alignment: self.alignment.clone(),
                recorded_through: 0,
                events,
            });
        }
        draft
    }
}

fn default_min_feat_count() -> usize {
    1
}

fn is_one(value: &usize) -> bool {
    *value == 1
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum MinMaxAssertion {
    BaseAttackBonus {
        expected: i32,
    },
    Save {
        save: String,
        expected: i32,
    },
    CastingLevel {
        class_id: String,
        expected: u32,
    },
    CasterLevel {
        class_id: String,
        expected: i32,
    },
    SpellSlotsAtLeast {
        class_id: String,
        spell_level: u32,
        min: u32,
    },
    PsionicLevel {
        class_id: String,
        expected: u32,
    },
    ManifesterLevel {
        class_id: String,
        expected: i32,
    },
    PowerPoints {
        class_id: String,
        expected: i32,
    },
    BasePowerPoints {
        class_id: String,
        expected: i32,
    },
    Variable {
        name: String,
        expected: i32,
    },
    TurningActive {
        expected: bool,
    },
    InitiatorLevel {
        class_id: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        at_level: Option<u32>,
        expected: u32,
    },
    SkirmishSummary {
        effective_level: u32,
        dice: u32,
        ac_bonus: i32,
    },
    SpellCatalogMin {
        class_id: String,
        min: usize,
    },
    ClassLevel {
        class_id: String,
        expected: u32,
    },
    HasFeat {
        name: String,
        #[serde(default = "default_min_feat_count", skip_serializing_if = "is_one")]
        min_count: usize,
    },
    CastingTracks {
        expected: BTreeMap<String, u32>,
    },
    CasterLevels {
        expected: BTreeMap<String, i32>,
    },
    PsionicTracks {
        expected: BTreeMap<String, u32>,
    },
    ManifesterLevels {
        expected: BTreeMap<String, i32>,
    },
    PowerPointsMap {
        expected: BTreeMap<String, i32>,
    },
    HellfireBeyondCapProjection {
        expected_native_dice: i32,
        expected_extra_stages: i32,
        expected_projected_dice: i32,
    },
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct MinMaxClaimSpec {
    pub label: String,
    pub checks: Vec<MinMaxAssertion>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct MinMaxCaseExpectations {
    pub claims: Vec<MinMaxClaimSpec>,
    #[serde(default)]
    pub assumptions: Vec<String>,
}

impl MinMaxCaseExpectations {
    pub fn all_cached() -> EngineResult<&'static BTreeMap<String, Self>> {
        static EXPECTATIONS: OnceLock<EngineResult<BTreeMap<String, MinMaxCaseExpectations>>> =
            OnceLock::new();
        EXPECTATIONS
            .get_or_init(|| {
                serde_json::from_str(include_str!("../../../data/cases/minmax-expectations.json"))
                    .map_err(|e| {
                        EngineError::rule_data(format!("embedded minmax-expectations JSON: {e}"))
                    })
            })
            .as_ref()
            .map_err(Clone::clone)
    }

    pub fn load_all() -> EngineResult<BTreeMap<String, Self>> {
        Self::all_cached().cloned()
    }

    pub fn load(id: &str) -> EngineResult<Self> {
        Self::all_cached()?.get(id).cloned().ok_or_else(|| {
            EngineError::invalid_input(format!("Unknown MinMax case expectations `{id}`"))
        })
    }
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct MinMaxCheckResult {
    pub claim: String,
    pub check: String,
    pub expected: String,
    pub actual: String,
    pub passed: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub diagnostic: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct MinMaxCaseReport {
    pub id: String,
    pub title: String,
    pub acquisition: pcgen_engine::build::BuildAudit,
    pub claims: Vec<(String, String)>,
    pub assumptions: Vec<String>,
    pub verified: bool,
    pub checks: Vec<MinMaxCheckResult>,
}

struct MinMaxEvalContext<'a> {
    draft: &'a CharacterDraft,
    snap: &'a pcgen_engine::CharacterSnapshot,
    tracks: &'a BTreeMap<String, u32>,
    psionic_tracks: &'a BTreeMap<String, u32>,
    build_level: u32,
}

fn check_outcome(
    claim: &str,
    check: impl Into<String>,
    expected: impl Into<String>,
    actual: impl Into<String>,
    passed: bool,
    failure_diagnostic: impl FnOnce() -> String,
) -> MinMaxCheckResult {
    MinMaxCheckResult {
        claim: claim.to_string(),
        check: check.into(),
        expected: expected.into(),
        actual: actual.into(),
        passed,
        diagnostic: (!passed).then(failure_diagnostic),
    }
}

fn check_exact_value<T: PartialEq + std::fmt::Display>(
    claim_label: &str,
    check_key: impl Into<String>,
    expected: T,
    actual: T,
    failure_label: impl std::fmt::Display,
    snippet: String,
) -> (MinMaxCheckResult, String) {
    let passed = actual == expected;
    let res = check_outcome(
        claim_label,
        check_key,
        expected.to_string(),
        actual.to_string(),
        passed,
        || format!("{failure_label} expected {expected}, got {actual}"),
    );
    (res, snippet)
}

fn check_level_map<V: PartialEq + std::fmt::Display>(
    claim_label: &str,
    check_key: &str,
    expected: &BTreeMap<String, V>,
    actual: &BTreeMap<String, V>,
    display_label: &str,
) -> (MinMaxCheckResult, String) {
    let passed = actual == expected;
    let expected_str = fmt_level_map(expected);
    let actual_str = fmt_level_map(actual);
    let res = check_outcome(
        claim_label,
        check_key,
        expected_str.clone(),
        actual_str.clone(),
        passed,
        || format!("{display_label} expected [{expected_str}], got [{actual_str}]"),
    );
    (res, format!("{display_label} {actual_str}"))
}

fn eval_has_feat(
    claim_label: &str,
    name: &str,
    min_count: usize,
    draft: &CharacterDraft,
) -> (MinMaxCheckResult, String) {
    let actual = draft
        .abilities
        .iter()
        .filter(|(category, ability)| category == "FEAT" && ability == name)
        .count();
    let passed = actual >= min_count;
    let expected_str = if min_count == 1 {
        "present".to_string()
    } else {
        format!(">= {min_count}")
    };
    let actual_str = if min_count == 1 {
        if actual >= 1 {
            "present".to_string()
        } else {
            "missing".to_string()
        }
    } else {
        actual.to_string()
    };
    let res = check_outcome(
        claim_label,
        format!("feat:{name}"),
        expected_str,
        actual_str,
        passed,
        || format!("feat `{name}` expected >= {min_count}, got {actual}"),
    );
    let snippet = if min_count > 1 {
        format!("{name} x{actual}")
    } else if actual >= 1 {
        name.to_string()
    } else {
        format!("{name} (missing)")
    };
    (res, snippet)
}

fn eval_hellfire_projection(
    claim_label: &str,
    expected_native_dice: i32,
    expected_extra_stages: i32,
    expected_projected_dice: i32,
    snap: &pcgen_engine::CharacterSnapshot,
) -> (MinMaxCheckResult, String) {
    let native = snap
        .variables
        .get("HellfireBlastBonusDice")
        .copied()
        .unwrap_or(0);
    let extra = snap
        .variables
        .get("UncannyTricksterEffectiveClassAdvance")
        .copied()
        .unwrap_or(0)
        + snap
            .variables
            .get("LegacyChampionEffectiveClassAdvance")
            .copied()
            .unwrap_or(0);
    let bonus = 2 * extra;
    let projected = native + bonus;
    let passed = native == expected_native_dice
        && extra == expected_extra_stages
        && projected == expected_projected_dice;
    let expected_str = format!(
        "native {expected_native_dice}d6, +{expected_extra_stages} stages, {expected_projected_dice}d6"
    );
    let actual_str = format!("native {native}d6, +{extra} stages, {projected}d6");
    let res = check_outcome(
        claim_label,
        "hellfire_beyond_cap_projection",
        expected_str.clone(),
        actual_str.clone(),
        passed,
        || format!("Hellfire beyond-cap projection expected ({expected_str}), got ({actual_str})"),
    );
    let snippet = format!(
        "Native hellfire {native}d6; {extra} additional effective stages would add {bonus}d6 for {projected}d6 only under the stated DM ruling"
    );
    (res, snippet)
}

fn eval_casting_or_psionic_assertion(
    engine: &Engine,
    claim_label: &str,
    assertion: &MinMaxAssertion,
    ctx: &MinMaxEvalContext<'_>,
) -> Option<(MinMaxCheckResult, String)> {
    match assertion {
        MinMaxAssertion::CastingLevel { class_id, expected } => {
            let actual = ctx.tracks.get(class_id).copied().unwrap_or(0);
            Some(check_exact_value(
                claim_label,
                format!("casting_level:{class_id}"),
                *expected,
                actual,
                format!("{class_id} effective casting"),
                format!("{class_id} effective casting {actual}"),
            ))
        }
        MinMaxAssertion::CasterLevel { class_id, expected } => {
            let actual = ctx.snap.caster_levels.get(class_id).copied().unwrap_or(0);
            Some(check_exact_value(
                claim_label,
                format!("caster_level:{class_id}"),
                *expected,
                actual,
                format!("{class_id} caster level"),
                format!("{class_id} caster level {actual}"),
            ))
        }
        MinMaxAssertion::SpellSlotsAtLeast {
            class_id,
            spell_level,
            min,
        } => {
            let key = format!("{class_id}|{spell_level}");
            let actual = ctx.snap.spell_slots.get(&key).copied().unwrap_or(0);
            let res = check_outcome(
                claim_label,
                format!("spell_slots:{key}"),
                format!(">= {min}"),
                actual.to_string(),
                actual >= *min,
                || {
                    format!(
                        "{class_id} level-{spell_level} spell slots expected >= {min}, got {actual}"
                    )
                },
            );
            Some((res, format!("{class_id} L{spell_level} slots {actual}")))
        }
        MinMaxAssertion::SpellCatalogMin { class_id, min } => {
            let actual = engine
                .spell_catalog(ctx.draft, class_id)
                .map(|catalog| catalog.len())
                .unwrap_or(0);
            let res = check_outcome(
                claim_label,
                format!("spell_catalog_min:{class_id}"),
                format!(">= {min}"),
                actual.to_string(),
                actual >= *min,
                || format!("{class_id} spell catalog expected >= {min} spells, got {actual}"),
            );
            Some((res, format!("{class_id} spell catalog {actual} spells")))
        }
        MinMaxAssertion::PsionicLevel { class_id, expected } => {
            let actual = ctx.psionic_tracks.get(class_id).copied().unwrap_or(0);
            Some(check_exact_value(
                claim_label,
                format!("psionic_level:{class_id}"),
                *expected,
                actual,
                format!("{class_id} effective manifesting"),
                format!("{class_id} effective manifesting {actual}"),
            ))
        }
        MinMaxAssertion::ManifesterLevel { class_id, expected } => {
            let actual = ctx
                .snap
                .manifester_levels
                .get(class_id)
                .copied()
                .unwrap_or(0);
            Some(check_exact_value(
                claim_label,
                format!("manifester_level:{class_id}"),
                *expected,
                actual,
                format!("{class_id} manifester level"),
                format!("{class_id} manifester level {actual}"),
            ))
        }
        MinMaxAssertion::PowerPoints { class_id, expected } => {
            let actual = ctx.snap.power_points.get(class_id).copied().unwrap_or(0);
            Some(check_exact_value(
                claim_label,
                format!("power_points:{class_id}"),
                *expected,
                actual,
                format!("{class_id} power points"),
                format!("{class_id} {actual} power points"),
            ))
        }
        MinMaxAssertion::BasePowerPoints { class_id, expected } => {
            let psionic_lvl = ctx.psionic_tracks.get(class_id).copied().unwrap_or(0);
            let actual = pcgen_core::total_power_points(class_id, psionic_lvl, 0, 0);
            Some(check_exact_value(
                claim_label,
                format!("base_power_points:{class_id}"),
                *expected,
                actual,
                format!("{class_id} base power points"),
                format!("Base power points {actual} (progression only)"),
            ))
        }
        MinMaxAssertion::CastingTracks { expected } => Some(check_level_map(
            claim_label,
            "casting_tracks",
            expected,
            ctx.tracks,
            "effective casting",
        )),
        MinMaxAssertion::CasterLevels { expected } => Some(check_level_map(
            claim_label,
            "caster_levels",
            expected,
            &ctx.snap.caster_levels,
            "caster levels",
        )),
        MinMaxAssertion::PsionicTracks { expected } => Some(check_level_map(
            claim_label,
            "psionic_tracks",
            expected,
            ctx.psionic_tracks,
            "effective manifesting",
        )),
        MinMaxAssertion::ManifesterLevels { expected } => Some(check_level_map(
            claim_label,
            "manifester_levels",
            expected,
            &ctx.snap.manifester_levels,
            "manifester levels",
        )),
        MinMaxAssertion::PowerPointsMap { expected } => Some(check_level_map(
            claim_label,
            "power_points",
            expected,
            &ctx.snap.power_points,
            "power points",
        )),
        _ => None,
    }
}

fn evaluate_minmax_assertion(
    engine: &Engine,
    claim_label: &str,
    assertion: &MinMaxAssertion,
    ctx: &MinMaxEvalContext<'_>,
) -> (MinMaxCheckResult, String) {
    if let Some(outcome) = eval_casting_or_psionic_assertion(engine, claim_label, assertion, ctx) {
        return outcome;
    }
    match assertion {
        MinMaxAssertion::BaseAttackBonus { expected } => {
            let actual = ctx.snap.base_attack_bonus;
            let res = check_outcome(
                claim_label,
                "base_attack_bonus",
                format!("+{expected}"),
                format!("+{actual}"),
                actual == *expected,
                || format!("BAB expected +{expected}, got +{actual}"),
            );
            (res, format!("BAB +{actual}"))
        }
        MinMaxAssertion::Save { save, expected } => {
            let actual = ctx.snap.saves.get(save).copied().unwrap_or(0);
            let res = check_outcome(
                claim_label,
                format!("save:{save}"),
                format!("{expected:+}"),
                format!("{actual:+}"),
                actual == *expected,
                || format!("{save} save expected {expected:+}, got {actual:+}"),
            );
            (res, format!("{save} {actual:+}"))
        }
        MinMaxAssertion::Variable { name, expected } => {
            let actual = ctx.snap.variables.get(name).copied().unwrap_or(0);
            check_exact_value(
                claim_label,
                name.clone(),
                *expected,
                actual,
                name,
                format!("{name} = {actual}"),
            )
        }
        MinMaxAssertion::TurningActive { expected } => {
            let actual = ctx.snap.turning.is_some();
            check_exact_value(
                claim_label,
                "turning_active",
                *expected,
                actual,
                "Turn/Rebuke Undead active",
                format!("Turn Undead active ({actual})"),
            )
        }
        MinMaxAssertion::InitiatorLevel {
            class_id,
            at_level,
            expected,
        } => {
            let eval_level = at_level.unwrap_or(ctx.build_level);
            let actual = engine
                .initiator_level(ctx.draft, class_id, eval_level)
                .unwrap_or(0);
            check_exact_value(
                claim_label,
                format!("initiator_level:{class_id}"),
                *expected,
                actual,
                format!("{class_id} initiator level at L{eval_level}"),
                format!("{class_id} initiator level {actual}"),
            )
        }
        MinMaxAssertion::SkirmishSummary {
            effective_level,
            dice,
            ac_bonus,
        } => {
            let (act_lvl, act_dice, act_ac) = engine.skirmish_summary(ctx.draft);
            let passed = act_lvl == *effective_level && act_dice == *dice && act_ac == *ac_bonus;
            let expected_str = format!("level {effective_level}, +{dice}d6, +{ac_bonus} AC");
            let actual_str = format!("level {act_lvl}, +{act_dice}d6, +{act_ac} AC");
            let res = check_outcome(
                claim_label,
                "skirmish_summary",
                expected_str.clone(),
                actual_str.clone(),
                passed,
                || format!("Skirmish summary expected ({expected_str}), got ({actual_str})"),
            );
            (res, format!("Skirmish {actual_str}"))
        }
        MinMaxAssertion::ClassLevel { class_id, expected } => {
            let actual = ctx.draft.level_in_class(class_id);
            check_exact_value(
                claim_label,
                format!("class_level:{class_id}"),
                *expected,
                actual,
                format!("{class_id} class level"),
                format!("{class_id} {actual}"),
            )
        }
        MinMaxAssertion::HasFeat { name, min_count } => {
            eval_has_feat(claim_label, name, *min_count, ctx.draft)
        }
        MinMaxAssertion::HellfireBeyondCapProjection {
            expected_native_dice,
            expected_extra_stages,
            expected_projected_dice,
        } => eval_hellfire_projection(
            claim_label,
            *expected_native_dice,
            *expected_extra_stages,
            *expected_projected_dice,
            ctx.snap,
        ),
        MinMaxAssertion::CastingLevel { .. }
        | MinMaxAssertion::CasterLevel { .. }
        | MinMaxAssertion::SpellSlotsAtLeast { .. }
        | MinMaxAssertion::SpellCatalogMin { .. }
        | MinMaxAssertion::PsionicLevel { .. }
        | MinMaxAssertion::ManifesterLevel { .. }
        | MinMaxAssertion::PowerPoints { .. }
        | MinMaxAssertion::BasePowerPoints { .. }
        | MinMaxAssertion::CastingTracks { .. }
        | MinMaxAssertion::CasterLevels { .. }
        | MinMaxAssertion::PsionicTracks { .. }
        | MinMaxAssertion::ManifesterLevels { .. }
        | MinMaxAssertion::PowerPointsMap { .. } => {
            // Handled exhaustively by `eval_casting_or_psionic_assertion` above.
            let res = check_outcome(
                claim_label,
                "assertion_dispatch",
                "handled",
                "unhandled",
                false,
                || "Casting/psionic assertion dispatch mismatch".to_string(),
            );
            (res, "unhandled assertion".to_string())
        }
    }
}

fn evaluate_minmax_claim(
    engine: &Engine,
    claim_spec: &MinMaxClaimSpec,
    ctx: &MinMaxEvalContext<'_>,
) -> ((String, String), Vec<MinMaxCheckResult>) {
    if claim_spec.checks.is_empty() {
        let failure = check_outcome(
            &claim_spec.label,
            "expectations",
            "at least 1 assertion",
            "0 assertions",
            false,
            || "Claim has no expectations defined".to_string(),
        );
        return (
            (
                claim_spec.label.clone(),
                "FAILED: Claim has no expectations defined".to_string(),
            ),
            vec![failure],
        );
    }

    let mut results = Vec::with_capacity(claim_spec.checks.len());
    let mut snippets = Vec::with_capacity(claim_spec.checks.len());
    for assertion in &claim_spec.checks {
        let (result, snippet) =
            evaluate_minmax_assertion(engine, &claim_spec.label, assertion, ctx);
        results.push(result);
        snippets.push(snippet);
    }

    let summary = snippets.join("; ");
    let claim_passed = results.iter().all(|result| result.passed);
    let text = if claim_passed {
        match &claim_spec.note {
            Some(note) => format!("Verified: {summary}. {note}"),
            None => format!("Verified: {summary}"),
        }
    } else {
        let mismatches = results
            .iter()
            .filter(|result| !result.passed)
            .map(|result| {
                result.diagnostic.clone().unwrap_or_else(|| {
                    format!(
                        "{}: expected {}, got {}",
                        result.check, result.expected, result.actual
                    )
                })
            })
            .collect::<Vec<_>>()
            .join("; ");
        format!("FAILED: {mismatches} (actual: {summary})")
    };

    ((claim_spec.label.clone(), text), results)
}

pub fn audit_minmax_case(engine: &Engine, id: &str) -> EngineResult<MinMaxCaseReport> {
    let case = MinMaxBuildCase::load(id)?;
    let expectations = MinMaxCaseExpectations::load(id)?;
    Ok(audit_minmax_case_with(engine, &case, &expectations))
}

pub fn audit_minmax_case_with(
    engine: &Engine,
    case: &MinMaxBuildCase,
    expectations: &MinMaxCaseExpectations,
) -> MinMaxCaseReport {
    let build_level = case.levels.len() as u32;
    let draft = case.character(build_level);
    let mut acquisition = if draft.build_history.is_some() {
        engine.audit_build(&draft)
    } else {
        engine.audit_sequence(&draft, &case.feats)
    };
    let mut strict_entry_failures = Vec::new();
    for decision in &mut acquisition.decisions {
        if decision.status != pcgen_core::build::DecisionStatus::Failed {
            continue;
        }
        if let Some(ruling) = case.entry_rulings.iter().find(|ruling| {
            ruling.level == decision.level
                && ruling.class_id == decision.subject
                && decision.explanation == ruling.requirement_contains
        }) {
            strict_entry_failures.push((
                format!(
                    "Strict entry rejected: {} level {}",
                    decision.subject, decision.level
                ),
                decision.explanation.clone(),
            ));
            decision.status = pcgen_core::build::DecisionStatus::NeedsRuling;
            decision.explanation = format!(
                "{}; pending ruling (not satisfied): {}",
                decision.explanation, ruling.note
            );
        }
    }

    let snap = engine.evaluate(&draft);
    let mut casting_errors = Vec::new();
    let tracks = pcgen_engine::magic::casting_levels(engine.pack(), &draft, &mut casting_errors);
    let psionic_tracks = pcgen_engine::magic::psionic_levels(engine.pack(), &draft);
    let ctx = MinMaxEvalContext {
        draft: &draft,
        snap: &snap,
        tracks: &tracks,
        psionic_tracks: &psionic_tracks,
        build_level,
    };

    let mut claims = Vec::with_capacity(expectations.claims.len());
    let mut checks = Vec::new();
    for claim_spec in &expectations.claims {
        let (claim_row, claim_checks) = evaluate_minmax_claim(engine, claim_spec, &ctx);
        claims.push(claim_row);
        checks.extend(claim_checks);
    }

    if !casting_errors.is_empty() {
        let joined = casting_errors.join("; ");
        checks.push(check_outcome(
            "Casting progression",
            "casting_errors",
            "none",
            joined.clone(),
            false,
            || format!("Casting progression errors: {joined}"),
        ));
        claims.push((
            "Casting progression errors".into(),
            format!("FAILED: {joined}"),
        ));
    }

    let mut assumptions = expectations.assumptions.clone();
    for evidence in &case.pending_entry_evidence {
        acquisition.decisions.push(pcgen_core::build::RuleDecision {
            level: evidence.level,
            subject: evidence.class_id.clone(),
            status: pcgen_core::build::DecisionStatus::NeedsRuling,
            tags: Vec::new(),
            explanation: format!("Pending entry evidence (not satisfied): {}", evidence.note),
            source: None,
        });
        claims.push((
            format!(
                "Pending entry evidence: {} level {}",
                evidence.class_id, evidence.level
            ),
            evidence.note.clone(),
        ));
        assumptions.push(format!("Pending entry ruling: {}", evidence.note));
    }
    if !strict_entry_failures.is_empty() {
        claims.extend(strict_entry_failures);
        assumptions.extend(
            case.entry_rulings
                .iter()
                .map(|ruling| format!("Pending entry ruling: {}", ruling.note)),
        );
    }

    let verified = !expectations.claims.is_empty()
        && !checks.is_empty()
        && checks.iter().all(|check| check.passed)
        && acquisition.errors().is_empty()
        && casting_errors.is_empty();

    MinMaxCaseReport {
        id: case.id.clone(),
        title: case.name.clone(),
        acquisition,
        claims,
        assumptions,
        verified,
        checks,
    }
}
