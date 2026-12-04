//! MinMax Forum / CharOp 20-level canonical builds and bounded RAW audits.
use crate::{CharacterDraft, DraftSpell, Engine, EngineError, EngineResult};
use pcgen_core::AdvancementFrame;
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
    pub acquisition: crate::build::BuildAudit,
    pub claims: Vec<(String, String)>,
    pub assumptions: Vec<String>,
    pub verified: bool,
    pub checks: Vec<MinMaxCheckResult>,
}

struct MinMaxEvalContext<'a> {
    draft: &'a CharacterDraft,
    snap: &'a crate::CharacterSnapshot,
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

impl Engine {
    fn evaluate_minmax_assertion(
        &self,
        claim_label: &str,
        assertion: &MinMaxAssertion,
        ctx: &MinMaxEvalContext<'_>,
    ) -> (MinMaxCheckResult, String) {
        match assertion {
            MinMaxAssertion::BaseAttackBonus { expected } => {
                let actual = ctx.snap.base_attack_bonus;
                let passed = actual == *expected;
                let res = check_outcome(
                    claim_label,
                    "base_attack_bonus",
                    format!("+{expected}"),
                    format!("+{actual}"),
                    passed,
                    || format!("BAB expected +{expected}, got +{actual}"),
                );
                (res, format!("BAB +{actual}"))
            }
            MinMaxAssertion::Save { save, expected } => {
                let actual = ctx.snap.saves.get(save).copied().unwrap_or(0);
                let passed = actual == *expected;
                let res = check_outcome(
                    claim_label,
                    format!("save:{save}"),
                    format!("{expected:+}"),
                    format!("{actual:+}"),
                    passed,
                    || format!("{save} save expected {expected:+}, got {actual:+}"),
                );
                (res, format!("{save} {actual:+}"))
            }
            MinMaxAssertion::CastingLevel { class_id, expected } => {
                let actual = ctx.tracks.get(class_id).copied().unwrap_or(0);
                let passed = actual == *expected;
                let res = check_outcome(
                    claim_label,
                    format!("casting_level:{class_id}"),
                    expected.to_string(),
                    actual.to_string(),
                    passed,
                    || format!("{class_id} effective casting expected {expected}, got {actual}"),
                );
                (res, format!("{class_id} effective casting {actual}"))
            }
            MinMaxAssertion::CasterLevel { class_id, expected } => {
                let actual = ctx.snap.caster_levels.get(class_id).copied().unwrap_or(0);
                let passed = actual == *expected;
                let res = check_outcome(
                    claim_label,
                    format!("caster_level:{class_id}"),
                    expected.to_string(),
                    actual.to_string(),
                    passed,
                    || format!("{class_id} caster level expected {expected}, got {actual}"),
                );
                (res, format!("{class_id} caster level {actual}"))
            }
            MinMaxAssertion::SpellSlotsAtLeast {
                class_id,
                spell_level,
                min,
            } => {
                let key = format!("{class_id}|{spell_level}");
                let actual = ctx.snap.spell_slots.get(&key).copied().unwrap_or(0);
                let passed = actual >= *min;
                let res = check_outcome(
                    claim_label,
                    format!("spell_slots:{key}"),
                    format!(">= {min}"),
                    actual.to_string(),
                    passed,
                    || {
                        format!(
                            "{class_id} level-{spell_level} spell slots expected >= {min}, got {actual}"
                        )
                    },
                );
                (res, format!("{class_id} L{spell_level} slots {actual}"))
            }
            MinMaxAssertion::PsionicLevel { class_id, expected } => {
                let actual = ctx.psionic_tracks.get(class_id).copied().unwrap_or(0);
                let passed = actual == *expected;
                let res = check_outcome(
                    claim_label,
                    format!("psionic_level:{class_id}"),
                    expected.to_string(),
                    actual.to_string(),
                    passed,
                    || {
                        format!(
                            "{class_id} effective manifesting expected {expected}, got {actual}"
                        )
                    },
                );
                (res, format!("{class_id} effective manifesting {actual}"))
            }
            MinMaxAssertion::ManifesterLevel { class_id, expected } => {
                let actual = ctx
                    .snap
                    .manifester_levels
                    .get(class_id)
                    .copied()
                    .unwrap_or(0);
                let passed = actual == *expected;
                let res = check_outcome(
                    claim_label,
                    format!("manifester_level:{class_id}"),
                    expected.to_string(),
                    actual.to_string(),
                    passed,
                    || format!("{class_id} manifester level expected {expected}, got {actual}"),
                );
                (res, format!("{class_id} manifester level {actual}"))
            }
            MinMaxAssertion::PowerPoints { class_id, expected } => {
                let actual = ctx.snap.power_points.get(class_id).copied().unwrap_or(0);
                let passed = actual == *expected;
                let res = check_outcome(
                    claim_label,
                    format!("power_points:{class_id}"),
                    expected.to_string(),
                    actual.to_string(),
                    passed,
                    || format!("{class_id} power points expected {expected}, got {actual}"),
                );
                (res, format!("{class_id} {actual} power points"))
            }
            MinMaxAssertion::BasePowerPoints { class_id, expected } => {
                let psionic_lvl = ctx.psionic_tracks.get(class_id).copied().unwrap_or(0);
                let actual = pcgen_core::total_power_points(class_id, psionic_lvl, 0, 0);
                let passed = actual == *expected;
                let res = check_outcome(
                    claim_label,
                    format!("base_power_points:{class_id}"),
                    expected.to_string(),
                    actual.to_string(),
                    passed,
                    || format!("{class_id} base power points expected {expected}, got {actual}"),
                );
                (
                    res,
                    format!("Base power points {actual} (progression only)"),
                )
            }
            MinMaxAssertion::Variable { name, expected } => {
                let actual = ctx.snap.variables.get(name).copied().unwrap_or(0);
                let passed = actual == *expected;
                let res = check_outcome(
                    claim_label,
                    name.clone(),
                    expected.to_string(),
                    actual.to_string(),
                    passed,
                    || format!("{name} expected {expected}, got {actual}"),
                );
                (res, format!("{name} = {actual}"))
            }
            MinMaxAssertion::TurningActive { expected } => {
                let actual = ctx.snap.turning.is_some();
                let passed = actual == *expected;
                let res = check_outcome(
                    claim_label,
                    "turning_active",
                    expected.to_string(),
                    actual.to_string(),
                    passed,
                    || format!("Turn/Rebuke Undead active expected {expected}, got {actual}"),
                );
                (res, format!("Turn Undead active ({actual})"))
            }
            MinMaxAssertion::InitiatorLevel {
                class_id,
                at_level,
                expected,
            } => {
                let eval_level = at_level.unwrap_or(ctx.build_level);
                let actual = self
                    .initiator_level(ctx.draft, class_id, eval_level)
                    .unwrap_or(0);
                let passed = actual == *expected;
                let res = check_outcome(
                    claim_label,
                    format!("initiator_level:{class_id}"),
                    expected.to_string(),
                    actual.to_string(),
                    passed,
                    || {
                        format!(
                            "{class_id} initiator level at L{eval_level} expected {expected}, got {actual}"
                        )
                    },
                );
                (res, format!("{class_id} initiator level {actual}"))
            }
            MinMaxAssertion::SkirmishSummary {
                effective_level,
                dice,
                ac_bonus,
            } => {
                let (act_lvl, act_dice, act_ac) = self.skirmish_summary(ctx.draft);
                let passed =
                    act_lvl == *effective_level && act_dice == *dice && act_ac == *ac_bonus;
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
            MinMaxAssertion::SpellCatalogMin { class_id, min } => {
                let actual = self
                    .spell_catalog(ctx.draft, class_id)
                    .map(|catalog| catalog.len())
                    .unwrap_or(0);
                let passed = actual >= *min;
                let res = check_outcome(
                    claim_label,
                    format!("spell_catalog_min:{class_id}"),
                    format!(">= {min}"),
                    actual.to_string(),
                    passed,
                    || format!("{class_id} spell catalog expected >= {min} spells, got {actual}"),
                );
                (res, format!("{class_id} spell catalog {actual} spells"))
            }
            MinMaxAssertion::ClassLevel { class_id, expected } => {
                let actual = ctx.draft.level_in_class(class_id);
                let passed = actual == *expected;
                let res = check_outcome(
                    claim_label,
                    format!("class_level:{class_id}"),
                    expected.to_string(),
                    actual.to_string(),
                    passed,
                    || format!("{class_id} class level expected {expected}, got {actual}"),
                );
                (res, format!("{class_id} {actual}"))
            }
            MinMaxAssertion::HasFeat { name, min_count } => {
                let actual = ctx
                    .draft
                    .abilities
                    .iter()
                    .filter(|(category, ability)| category == "FEAT" && ability == name)
                    .count();
                let passed = actual >= *min_count;
                let expected_str = if *min_count == 1 {
                    "present".to_string()
                } else {
                    format!(">= {min_count}")
                };
                let actual_str = if *min_count == 1 {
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
                let snippet = if *min_count > 1 {
                    format!("{name} x{actual}")
                } else if actual >= 1 {
                    name.clone()
                } else {
                    format!("{name} (missing)")
                };
                (res, snippet)
            }
            MinMaxAssertion::CastingTracks { expected } => {
                let passed = ctx.tracks == expected;
                let expected_str = fmt_level_map(expected);
                let actual_str = fmt_level_map(ctx.tracks);
                let res = check_outcome(
                    claim_label,
                    "casting_tracks",
                    expected_str.clone(),
                    actual_str.clone(),
                    passed,
                    || format!("effective casting expected [{expected_str}], got [{actual_str}]"),
                );
                (res, format!("effective casting {actual_str}"))
            }
            MinMaxAssertion::CasterLevels { expected } => {
                let passed = &ctx.snap.caster_levels == expected;
                let expected_str = fmt_level_map(expected);
                let actual_str = fmt_level_map(&ctx.snap.caster_levels);
                let res = check_outcome(
                    claim_label,
                    "caster_levels",
                    expected_str.clone(),
                    actual_str.clone(),
                    passed,
                    || format!("caster levels expected [{expected_str}], got [{actual_str}]"),
                );
                (res, format!("caster levels {actual_str}"))
            }
            MinMaxAssertion::PsionicTracks { expected } => {
                let passed = ctx.psionic_tracks == expected;
                let expected_str = fmt_level_map(expected);
                let actual_str = fmt_level_map(ctx.psionic_tracks);
                let res = check_outcome(
                    claim_label,
                    "psionic_tracks",
                    expected_str.clone(),
                    actual_str.clone(),
                    passed,
                    || {
                        format!(
                            "effective manifesting expected [{expected_str}], got [{actual_str}]"
                        )
                    },
                );
                (res, format!("effective manifesting {actual_str}"))
            }
            MinMaxAssertion::ManifesterLevels { expected } => {
                let passed = &ctx.snap.manifester_levels == expected;
                let expected_str = fmt_level_map(expected);
                let actual_str = fmt_level_map(&ctx.snap.manifester_levels);
                let res = check_outcome(
                    claim_label,
                    "manifester_levels",
                    expected_str.clone(),
                    actual_str.clone(),
                    passed,
                    || format!("manifester levels expected [{expected_str}], got [{actual_str}]"),
                );
                (res, format!("manifester levels {actual_str}"))
            }
            MinMaxAssertion::PowerPointsMap { expected } => {
                let passed = &ctx.snap.power_points == expected;
                let expected_str = fmt_level_map(expected);
                let actual_str = fmt_level_map(&ctx.snap.power_points);
                let res = check_outcome(
                    claim_label,
                    "power_points",
                    expected_str.clone(),
                    actual_str.clone(),
                    passed,
                    || format!("power points expected [{expected_str}], got [{actual_str}]"),
                );
                (res, format!("power points {actual_str}"))
            }
            MinMaxAssertion::HellfireBeyondCapProjection {
                expected_native_dice,
                expected_extra_stages,
                expected_projected_dice,
            } => {
                let native = ctx
                    .snap
                    .variables
                    .get("HellfireBlastBonusDice")
                    .copied()
                    .unwrap_or(0);
                let extra = ctx
                    .snap
                    .variables
                    .get("UncannyTricksterEffectiveClassAdvance")
                    .copied()
                    .unwrap_or(0)
                    + ctx
                        .snap
                        .variables
                        .get("LegacyChampionEffectiveClassAdvance")
                        .copied()
                        .unwrap_or(0);
                let bonus = 2 * extra;
                let projected = native + bonus;
                let passed = native == *expected_native_dice
                    && extra == *expected_extra_stages
                    && projected == *expected_projected_dice;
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
                    || {
                        format!(
                            "Hellfire beyond-cap projection expected ({expected_str}), got ({actual_str})"
                        )
                    },
                );
                let snippet = format!(
                    "Native hellfire {native}d6; {extra} additional effective stages would add {bonus}d6 for {projected}d6 only under the stated DM ruling"
                );
                (res, snippet)
            }
        }
    }

    fn evaluate_minmax_claim(
        &self,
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
                self.evaluate_minmax_assertion(&claim_spec.label, assertion, ctx);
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

    pub fn audit_minmax_case(&self, id: &str) -> EngineResult<MinMaxCaseReport> {
        let case = MinMaxBuildCase::load(id)?;
        let expectations = MinMaxCaseExpectations::load(id)?;
        Ok(self.audit_minmax_case_with(&case, &expectations))
    }

    pub fn audit_minmax_case_with(
        &self,
        case: &MinMaxBuildCase,
        expectations: &MinMaxCaseExpectations,
    ) -> MinMaxCaseReport {
        let build_level = case.levels.len() as u32;
        let draft = case.character(build_level);
        let mut acquisition = if draft.build_history.is_some() {
            self.audit_build(&draft)
        } else {
            self.audit_sequence(&draft, &case.feats)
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

        let snap = self.evaluate(&draft);
        let mut casting_errors = Vec::new();
        let tracks = crate::magic::casting_levels(self.pack(), &draft, &mut casting_errors);
        let psionic_tracks = crate::magic::psionic_levels(self.pack(), &draft);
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
            let (claim_row, claim_checks) = self.evaluate_minmax_claim(claim_spec, &ctx);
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
}
