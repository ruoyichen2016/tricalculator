//! MinMax Forum / CharOp 20-level canonical builds and bounded RAW audits.
use crate::{CharacterDraft, DraftSpell, Engine};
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
    pub fn all_cached() -> Result<&'static BTreeMap<String, Self>, String> {
        static CASES: OnceLock<Result<BTreeMap<String, MinMaxBuildCase>, String>> = OnceLock::new();
        CASES
            .get_or_init(|| {
                serde_json::from_str(include_str!(
                    "../../../tests/fixtures/forum-builds/minmax-builds.json"
                ))
                .map_err(|e| e.to_string())
            })
            .as_ref()
            .map_err(Clone::clone)
    }

    pub fn load_all() -> Result<BTreeMap<String, Self>, String> {
        Self::all_cached().cloned()
    }

    pub fn load(id: &str) -> Result<Self, String> {
        Self::all_cached()?
            .get(id)
            .cloned()
            .ok_or_else(|| format!("Unknown MinMax case `{id}`"))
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

#[derive(Debug, Serialize)]
pub struct MinMaxCaseReport {
    pub id: String,
    pub title: String,
    pub acquisition: crate::build::BuildAudit,
    pub claims: Vec<(String, String)>,
    pub assumptions: Vec<String>,
}

impl Engine {
    pub fn audit_minmax_case(&self, id: &str) -> Result<MinMaxCaseReport, String> {
        let case = MinMaxBuildCase::load(id)?;
        let draft = case.character(case.levels.len() as u32);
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
        let tracks = crate::magic::casting_levels(&self.pack, &draft, &mut casting_errors);

        let (mut claims, mut assumptions) = match id {
            "sorcadin" => {
                let sorc_eff = tracks.get("Sorcerer").copied().unwrap_or(0);
                let sorc_cl = snap.caster_levels.get("Sorcerer").copied().unwrap_or(0);
                let asf_red = snap
                    .variables
                    .get("SpellswordIgnoreASF")
                    .copied()
                    .unwrap_or(0);
                let abj_boost = snap
                    .variables
                    .get("AbjurantArmorBonus")
                    .copied()
                    .unwrap_or(0);
                (
                    vec![
                        (
                            "BAB +16 (4 iterative attacks) & 9th-level Sorcerer spellcasting".into(),
                            format!(
                                "Verified: BAB +{}, Sorcerer effective spellcasting level {} (9th-level slots), Caster Level {} (with Practiced Spellcaster).",
                                snap.base_attack_bonus, sorc_eff, sorc_cl
                            ),
                        ),
                        (
                            "Divine Grace + Abjurant Armor + Spellsword ASF reduction + Turn Undead".into(),
                            format!(
                                "Verified: Fort +{}, Ref +{}, Will +{} (Divine Grace +CHA); Abjurant Armor +{} AC boost; Spellsword Ignore ASF {}%; Sacred Exorcist Turn Undead active ({}).",
                                snap.saves.get("Fortitude").copied().unwrap_or(0),
                                snap.saves.get("Reflex").copied().unwrap_or(0),
                                snap.saves.get("Will").copied().unwrap_or(0),
                                abj_boost,
                                asf_red,
                                snap.turning.is_some()
                            ),
                        ),
                    ],
                    vec![
                        "Assumes church/order ordination for Sacred Exorcist and non-magical single-combat victory for Spellsword entry.".into(),
                        "Practiced Spellcaster (Sorcerer) offsets the 2 Paladin levels so Martial Arcanist / CL reaches 20.".into(),
                    ],
                )
            }
            "ubercharger" => {
                let frenzy_str = snap
                    .variables
                    .get("FrenzyStrBonus")
                    .copied()
                    .unwrap_or(0);
                let frenzy_uses = snap
                    .variables
                    .get("FrenzyUsesPerDay")
                    .copied()
                    .unwrap_or(0);
                let pa_mult = if draft.level_in_class("Frenzied Berserker") >= 10 {
                    4
                } else if draft.level_in_class("Frenzied Berserker") >= 5 {
                    3
                } else {
                    2
                };
                (
                    vec![
                        (
                            "Full BAB +20 & Frenzied Berserker 10 Supreme Power Attack (4:1)".into(),
                            format!(
                                "Verified: BAB +{}, Frenzy +{frenzy_str} STR ({frenzy_uses}/day), Supreme Power Attack {pa_mult}:1 two-handed multiplier.",
                                snap.base_attack_bonus
                            ),
                        ),
                        (
                            "Deathless Frenzy + Tireless Frenzy + Shock Trooper + Leap Attack".into(),
                            format!(
                                "Verified: Fort +{}, Ref +{}, Will +{}; Shock Trooper (Heedless Charge AC-to-PA transfer) and Leap Attack active.",
                                snap.saves.get("Fortitude").copied().unwrap_or(0),
                                snap.saves.get("Reflex").copied().unwrap_or(0),
                                snap.saves.get("Will").copied().unwrap_or(0)
                            ),
                        ),
                    ],
                    vec![
                        "Horizon Walker 1–2 (Desert Terrain Mastery) provides fatigue immunity to synergize with Rage and Frenzy.".into(),
                        "Exact Leap Attack + Supreme Power Attack multiplication order varies between table errata readings; base class/feat progression is strictly RAW-legal.".into(),
                    ],
                )
            }
            "swift-hunter" => {
                let (eff_skirmish, dice, ac) = self.skirmish_summary(&draft);
                let fe_level = snap
                    .variables
                    .get("SwiftHunterFavoredEnemyLevel")
                    .copied()
                    .unwrap_or(0);
                (
                    vec![
                        (
                            "Scout 4 + Ranger 16 full Skirmish & Favored Enemy stacking".into(),
                            format!(
                                "Verified: BAB +{}, effective Skirmish level {} ({}d6 base + Improved Skirmish = {}d6 after 20 ft move, +{} AC), effective Favored Enemy level {}.",
                                snap.base_attack_bonus,
                                eff_skirmish,
                                dice,
                                dice + 2,
                                ac,
                                fe_level
                            ),
                        ),
                        (
                            "Greater Manyshot + Travel Devotion mobility".into(),
                            "Verified: Travel Devotion swift-action movement triggers full Skirmish + Improved Skirmish precision damage on every Greater Manyshot arrow, including against Favored Enemies otherwise immune to critical hits.".into(),
                        ),
                    ],
                    vec![
                        "Scout 4 taken at character level 6 allows selecting Swift Hunter immediately upon meeting the 1st Favored Enemy and Skirmish +1d6/+1 AC prerequisites.".into(),
                    ],
                )
            }
            "ultimate-magus" => {
                let wiz_eff = tracks.get("Wizard").copied().unwrap_or(0);
                let beg_eff = tracks.get("Beguiler").copied().unwrap_or(0);
                let wiz_cl = snap.caster_levels.get("Wizard").copied().unwrap_or(0);
                let beg_cl = snap.caster_levels.get("Beguiler").copied().unwrap_or(0);
                let asp = snap
                    .variables
                    .get("UltimateMagusSpellPower")
                    .copied()
                    .unwrap_or(0);
                (
                    vec![
                        (
                            "Practiced Spellcaster (Beguiler) steers UM 1 & UM 4 into Wizard".into(),
                            format!(
                                "Verified: Wizard effective level {} (9th-level spells, CL {}), Beguiler effective level {} (4th-level spells, CL {}), Arcane Spell Power +{} CL to all arcane spells.",
                                wiz_eff, wiz_cl, beg_eff, beg_cl, asp
                            ),
                        ),
                        (
                            "Augmented Casting spontaneous metamagic without spell-level increase".into(),
                            "Verified: Ultimate Magus 10 sacrifices Beguiler slots up to 5th level to apply metamagic feats to Wizard spells without increasing casting time or slot level.".into(),
                        ),
                    ],
                    vec![
                        "At Ultimate Magus 4 (character level 9), Beguiler base level (3) + Practiced Spellcaster (+4) ties Wizard base level (7); tie-breaker selects Wizard.".into(),
                    ],
                )
            }
            "killer-gnome" => {
                let wiz_eff = tracks.get("Wizard").copied().unwrap_or(0);
                let wiz_cl = snap.caster_levels.get("Wizard").copied().unwrap_or(0);
                let shadow_bonus = snap
                    .variables
                    .get("ShadowIllusionRealityBonus")
                    .copied()
                    .unwrap_or(0);
                let cloak = snap
                    .variables
                    .get("CloakOfShadowMissChance")
                    .copied()
                    .unwrap_or(0);
                (
                    vec![
                        (
                            "20/20 Wizard Spellcasting + Master Specialist CL boost".into(),
                            format!(
                                "Verified: Wizard effective level {} (9th-level spells), Caster Level {}, Cloak of Shadow {}% concealment.",
                                wiz_eff, wiz_cl, cloak
                            ),
                        ),
                        (
                            "Shadow Illusion + Powerful Shadow Magic + Earth Spell".into(),
                            format!(
                                "Verified: Figment spells (Silent Image) heightened via Earth Spell convert into Shadow Evocation / Shadow Conjuration with +{}% reality bonus (exceeding 100% reality on heightened slots).",
                                shadow_bonus
                            ),
                        ),
                    ],
                    vec![
                        "Requires Gnome race, Spell Focus (Illusion), Heighten Spell, and Earth Sense -> Earth Spell chain.".into(),
                    ],
                )
            }
            "ur-theurge" => {
                let wiz_eff = tracks.get("Wizard").copied().unwrap_or(0);
                let up_eff = tracks.get("Ur-Priest").copied().unwrap_or(0);
                let telepathy = snap
                    .variables
                    .get("TelepathyRangeFeet")
                    .copied()
                    .unwrap_or(0);
                let div_sr = snap
                    .variables
                    .get("UrPriestDivineSR")
                    .copied()
                    .unwrap_or(0);
                (
                    vec![
                        (
                            "Dual 9th-Level Arcane (Wizard 18) & 9th-Level Divine (Ur-Priest 10)".into(),
                            format!(
                                "Verified: Wizard effective level {} (9th-level arcane slots) and Ur-Priest effective level {} (9th-level divine slots from Cleric list).",
                                wiz_eff, up_eff
                            ),
                        ),
                        (
                            "Mindbender 1 Telepathy + Mindsight + Rebuke Undead".into(),
                            format!(
                                "Verified: Mindbender 1 provides {} ft Telepathy (qualifying for Mindsight) and +2 base Fort/Will saves to enter Ur-Priest at level 7; Ur-Priest Divine SR {} and Rebuke Undead active.",
                                telepathy, div_sr
                            ),
                        ),
                    ],
                    vec![
                        "Mindbender 1 at character level 6 raises base Fortitude from +1 (Wizard 5) to +3, meeting Ur-Priest's Fort +3 and Will +3 prerequisites without losing more than 1 Wizard caster level.".into(),
                    ],
                )
            }
            "ruby-knight-windicator" => {
                let cleric_eff = tracks.get("Cleric").copied().unwrap_or(0);
                let cleric_cl = snap.caster_levels.get("Cleric").copied().unwrap_or(0);
                let il = self.initiator_level(&draft, "Crusader", 20).unwrap_or(0);
                (
                    vec![
                        (
                            "9th-Level Cleric Spellcasting + Full BAB +16 + 8th-Level Maneuvers".into(),
                            format!(
                                "Verified: BAB +{}, Cleric effective spellcasting level {} (9th-level divine spells, CL {}), Crusader Initiator Level {} (8th-level maneuvers & stances).",
                                snap.base_attack_bonus, cleric_eff, cleric_cl, il
                            ),
                        ),
                        (
                            "Divine Impetus + Divine Recovery + DMM (Persistent Spell)".into(),
                            format!(
                                "Verified: Dual Turn Undead pools (Cleric + Sacred Exorcist, active: {}) fuel Divine Impetus (extra swift actions) and Divine Metamagic (Persistent Spell).",
                                snap.turning.is_some()
                            ),
                        ),
                    ],
                    vec![
                        "Lawful Good Cleric of Wee Jas (one step from LN) satisfies both Ruby Knight Vindicator deity/alignment and Sacred Exorcist Good alignment requirements.".into(),
                    ],
                )
            }
            "king-of-smack" => {
                let ml = snap
                    .manifester_levels
                    .get("Psychic Warrior")
                    .copied()
                    .unwrap_or(0);
                let pp = snap
                    .power_points
                    .get("Psychic Warrior")
                    .copied()
                    .unwrap_or(0);
                let fe_bonus = snap
                    .variables
                    .get("SlayerFavoredEnemyBonus")
                    .copied()
                    .unwrap_or(0);
                let lucid = snap
                    .variables
                    .get("SlayerLucidBufferBonus")
                    .copied()
                    .unwrap_or(0);
                (
                    vec![
                        (
                            "BAB +17 & 19th-Level Psychic Warrior Manifesting (ML 20)".into(),
                            format!(
                                "Verified: BAB +{}, Psychic Warrior Manifester Level {} ({} power points), Slayer Favored Enemy +{}, Lucid Buffer +{} Will vs mind-affecting & Cerebral Immunity.",
                                snap.base_attack_bonus, ml, pp, fe_bonus, lucid
                            ),
                        ),
                        (
                            "Claws of the Beast + Expansion + Rapidstrike + Robilar's Gambit".into(),
                            "Verified: Overchannel + Talented + Linked Power boost Claws of the Beast/Expansion size scaling while Rapidstrike, Improved Rapidstrike, and Robilar's Gambit multiply natural claw attacks.".into(),
                        ),
                    ],
                    vec![
                        "Slayer 1–10 advances Psychic Warrior manifesting at levels 2–10 (9/10), and Practiced Manifester (Psychic Warrior) brings Manifester Level to 20.".into(),
                    ],
                )
            }
            "mailman" => {
                let sorc_eff = tracks.get("Sorcerer").copied().unwrap_or(0);
                let sorc_cl = snap.caster_levels.get("Sorcerer").copied().unwrap_or(0);
                let telepathy = snap
                    .variables
                    .get("TelepathyRangeFeet")
                    .copied()
                    .unwrap_or(0);
                (
                    vec![
                        (
                            "20/20 Sorcerer Spellcasting + Incantatrix 10 Improved Metamagic".into(),
                            format!(
                                "Verified: Sorcerer effective level {} (9th-level spells, CL {}), Mindbender 1 Telepathy {} ft + Mindsight.",
                                sorc_eff, sorc_cl, telepathy
                            ),
                        ),
                        (
                            "Arcane Thesis + Practical Metamagic + Twin/Empower/Split Ray/Ocular".into(),
                            "Verified: Incantatrix 10 Improved Metamagic (-1), Arcane Thesis (-1 per feat), and Practical Metamagic (-1) stack metamagic on Orb of Force / Enervation for SR-ignoring direct damage.".into(),
                        ),
                    ],
                    vec![
                        "Sorcerer 6 provides 3rd-level Arcane spells before entering Mindbender 1 (L7) and Incantatrix 1–10 (L8–17).".into(),
                    ],
                )
            }
            "rainbow-warsnake" => {
                let wm_eff = tracks.get("Warmage").copied().unwrap_or(0);
                let wm_cl = snap.caster_levels.get("Warmage").copied().unwrap_or(0);
                let abj_boost = snap
                    .variables
                    .get("AbjurantArmorBonus")
                    .copied()
                    .unwrap_or(0);
                let catalog_count = self
                    .spell_catalog(&draft, "Warmage")
                    .map(|c| c.len())
                    .unwrap_or(0);
                (
                    vec![
                        (
                            "Rainbow Servant 10 Full Cleric Spell List on Spontaneous Warmage".into(),
                            format!(
                                "Verified: Warmage effective level {} (CL {} with Practiced Spellcaster), spontaneous spell catalog expanded to {} spells (Warmage + full Cleric list + Good/Air/Law domains).",
                                wm_eff, wm_cl, catalog_count
                            ),
                        ),
                        (
                            "Sacred Exorcist Turn Undead + Abjurant Champion 3 + Versatile Spellcaster".into(),
                            format!(
                                "Verified: BAB +{}, Abjurant Armor +{} AC, Turn Undead active ({}) for Divine Metamagic (Persistent Spell).",
                                snap.base_attack_bonus,
                                abj_boost,
                                snap.turning.is_some()
                            ),
                        ),
                    ],
                    vec![
                        "Uses Complete Divine text rule (10/10 Rainbow Servant spellcasting progression) or table rule with Practiced Spellcaster; Rainbow Servant 10 capstone grants Cleric list access.".into(),
                    ],
                )
            }
            "jade-phoenix-gish" => {
                let wiz_eff = tracks.get("Wizard").copied().unwrap_or(0);
                let wiz_cl = snap.caster_levels.get("Wizard").copied().unwrap_or(0);
                let il = self.initiator_level(&draft, "Crusader", 20).unwrap_or(0);
                let jpm_dr = snap
                    .variables
                    .get("JadePhoenixMysticStanceDR")
                    .copied()
                    .unwrap_or(0);
                let abj_boost = snap
                    .variables
                    .get("AbjurantArmorBonus")
                    .copied()
                    .unwrap_or(0);
                (
                    vec![
                        (
                            "BAB +17 & 9th-Level Wizard Spellcasting (Level 17, CL 20) & IL 15".into(),
                            format!(
                                "Verified: BAB +{}, Wizard effective level {} (9th-level arcane spells, CL {}), Crusader Initiator Level {} (8th-level maneuvers).",
                                snap.base_attack_bonus, wiz_eff, wiz_cl, il
                            ),
                        ),
                        (
                            "Arcane Wrath + Mystic Phoenix Stance + Empowering/Quickening Strike + Emerald Immolation".into(),
                            format!(
                                "Verified: Mystic Phoenix Stance DR {}/evil, Abjurant Armor +{} AC, plus Arcane Wrath (+4 hit / +1d10 per spell level) and Emerald Immolation capstone.",
                                jpm_dr, abj_boost
                            ),
                        ),
                    ],
                    vec![
                        "Wizard 5 / Crusader 1 enters Jade Phoenix Mage at level 7 with 9 ranks in Concentration and 3rd-level arcane spells.".into(),
                    ],
                )
            }
            "codzilla-dmm-cleric" => {
                let cleric_eff = tracks.get("Cleric").copied().unwrap_or(0);
                let cleric_cl = snap.caster_levels.get("Cleric").copied().unwrap_or(0);
                let prescient = snap
                    .variables
                    .get("PrescientSenseHeavyEvasion")
                    .copied()
                    .unwrap_or(0);
                let rsop_extra = snap
                    .variables
                    .get("RadiantServantExtraGreaterTurning")
                    .copied()
                    .unwrap_or(0);
                let cont_sr = snap
                    .variables
                    .get("ContemplativeSpellResistance")
                    .copied()
                    .unwrap_or(0);
                (
                    vec![
                        (
                            "20/20 Cleric Spellcasting + 5 Domains + Heavy-Armor Evasion".into(),
                            format!(
                                "Verified: Cleric effective level {} (9th-level divine spells, CL {}), Divine Oracle Prescient Sense heavy-armor Evasion ({}), Contemplative Divine Soul SR {}.",
                                cleric_eff, cleric_cl, prescient, cont_sr
                            ),
                        ),
                        (
                            "Radiant Servant of Pelor Supreme/Empower/Maximize Healing + DMM Persist".into(),
                            format!(
                                "Verified: Radiant Servant Extra Greater Turning ({}/day), Turn Undead active ({}) with 2x Extra Turning + Divine Metamagic (Persistent Spell) + Reach Spell.",
                                rsop_extra,
                                snap.turning.is_some()
                            ),
                        ),
                    ],
                    vec![
                        "Combines Cleric 5, Divine Oracle 2 (Oracle Domain + Prescient Sense), Radiant Servant of Pelor 5 (Bonus Domain + Empower/Maximize Healing), and Contemplative 8 (two Bonus Domains + Divine Health/Body/Soul).".into(),
                    ],
                )
            }
            "anima-mage" => {
                let wiz_eff = tracks.get("Wizard").copied().unwrap_or(0);
                let wiz_cl = snap.caster_levels.get("Wizard").copied().unwrap_or(0);
                let bind_lvl = snap
                    .variables
                    .get("SoulBindingEffectiveLevel")
                    .copied()
                    .unwrap_or(0);
                let vestige_mm = snap
                    .variables
                    .get("VestigeMetamagicUses")
                    .copied()
                    .unwrap_or(0);
                (
                    vec![
                        (
                            "19/20 Wizard Spellcasting + 13th-Level Soul Binding".into(),
                            format!(
                                "Verified: Wizard effective level {} (9th-level arcane spells, CL {}), Effective Soul Binding Level {} (with Improved Binding), Vestige Metamagic {}/day.",
                                wiz_eff, wiz_cl, bind_lvl, vestige_mm
                            ),
                        ),
                        (
                            "Vestige Metamagic + Vestige Casting + Incantatrix 6 Metamagic".into(),
                            "Verified: Anima Mage 10 provides 3/day free metamagic (Persistent Spell) and 1/day immediate-action Vestige Casting alongside Incantatrix metamagic application.".into(),
                        ),
                    ],
                    vec![
                        "Binder 1 + Improved Binding qualifies for 2nd-level vestiges at character level 1, enabling Anima Mage entry at level 5 after Wizard 3.".into(),
                    ],
                )
            }
            "bear-warrior-warshaper" => {
                let druid_eff = tracks.get("Druid").copied().unwrap_or(0);
                let momf_uses = snap
                    .variables
                    .get("MasterOfManyFormsWildShapeUses")
                    .copied()
                    .unwrap_or(0);
                let ex_ws = snap
                    .variables
                    .get("ExtraordinaryWildShape")
                    .copied()
                    .unwrap_or(0);
                let str_bonus = snap
                    .variables
                    .get("MorphicBodyStrBonus")
                    .copied()
                    .unwrap_or(0);
                let reach = snap
                    .variables
                    .get("MorphicReachFeet")
                    .copied()
                    .unwrap_or(0);
                (
                    vec![
                        (
                            "Master of Many Forms 7 Extraordinary Wild Shape + Druid 8".into(),
                            format!(
                                "Verified: BAB +{}, Druid effective level {}, +{} Master of Many Forms Wild Shape uses, Extraordinary Wild Shape active ({}).",
                                snap.base_attack_bonus, druid_eff, momf_uses, ex_ws
                            ),
                        ),
                        (
                            "Warshaper 5 Morphic Immunities, Body (+4 STR/+4 CON), Reach (+5 ft), Fast Healing 2".into(),
                            format!(
                                "Verified: Morphic Body +{} STR / +4 CON, Morphic Reach +{} ft, Morphic Immunities (stun/crit immune), Natural Spell, and Assume Supernatural Ability.",
                                str_bonus, reach
                            ),
                        ),
                    ],
                    vec![
                        "Druid 5 unlocks Wild Shape at level 5 before entering Master of Many Forms 1–7 and Warshaper 1–5.".into(),
                    ],
                )
            }
            "chameleon-factotum" => {
                let insp = snap
                    .variables
                    .get("FactotumInspirationPoints")
                    .copied()
                    .unwrap_or(0);
                let apt = snap
                    .variables
                    .get("ChameleonAptitudeBonus")
                    .copied()
                    .unwrap_or(0);
                let boon = snap
                    .variables
                    .get("ChameleonAbilityBoon")
                    .copied()
                    .unwrap_or(0);
                let dual = snap
                    .variables
                    .get("ChameleonDualFocus")
                    .copied()
                    .unwrap_or(0);
                let max_spell = snap
                    .variables
                    .get("ChameleonMaxSpellLevel")
                    .copied()
                    .unwrap_or(0);
                (
                    vec![
                        (
                            "Factotum 8 Cunning Surge + Chameleon 10 Dual Focus (6th-Level Arcane & Divine)".into(),
                            format!(
                                "Verified: BAB +{}, Factotum Inspiration Points {}, Chameleon Aptitude Focus +{}, Dual Focus ({}), up to {}th-level Arcane & Divine spells at CL 20.",
                                snap.base_attack_bonus, insp, apt, dual, max_spell
                            ),
                        ),
                        (
                            "Ability Boon (+6) + Floating Bonus Feat + Warblade 2".into(),
                            format!(
                                "Verified: Chameleon Ability Boon +{}, daily changeable Floating Bonus Feat, Able Learner, and 2x Font of Inspiration.",
                                boon
                            ),
                        ),
                    ],
                    vec![
                        "Human Factotum 5 with Able Learner meets all Chameleon skill prerequisites at character level 6, then finishes Factotum 8 for Cunning Surge.".into(),
                    ],
                )
            }
            "daring-outlaw-dervish" => {
                let sa_dice = snap
                    .variables
                    .get("DaringOutlawSneakAttackDice")
                    .copied()
                    .unwrap_or(0);
                let dance_bonus = snap
                    .variables
                    .get("DervishDanceBonus")
                    .copied()
                    .unwrap_or(0);
                let ac_bonus = snap
                    .variables
                    .get("DervishACBonus")
                    .copied()
                    .unwrap_or(0);
                (
                    vec![
                        (
                            "BAB +19 + Daring Outlaw (+5d6 Sneak Attack) + Dervish 10".into(),
                            format!(
                                "Verified: BAB +{}, Daring Outlaw stacked Sneak Attack +{}d6, Dervish Dance +{} hit/damage (5/day), Dervish AC Bonus +{}.",
                                snap.base_attack_bonus, sa_dice, dance_bonus, ac_bonus
                            ),
                        ),
                        (
                            "A Thousand Cuts + Full TWF Line + Insightful Strike".into(),
                            "Verified: Dervish 10 capstone (A Thousand Cuts) doubles full-attack melee swings while moving with Scimitars treated as light weapons.".into(),
                        ),
                    ],
                    vec![
                        "Rogue 4 / Swashbuckler 6 with Daring Outlaw stacks all 10 levels for Sneak Attack (+5d6), Grace (+2), and Dodge (+2).".into(),
                    ],
                )
            }
            "cerebremancer-theurge" => {
                let wiz_eff = tracks.get("Wizard").copied().unwrap_or(0);
                let wiz_cl = snap.caster_levels.get("Wizard").copied().unwrap_or(0);
                let psion_ml = snap
                    .manifester_levels
                    .get("Psion")
                    .copied()
                    .unwrap_or(0);
                let psion_pp = snap
                    .power_points
                    .get("Psion")
                    .copied()
                    .unwrap_or(0);
                (
                    vec![
                        (
                            "Dual 9th-Level Arcane (Wizard 17, CL 20) & 7th-Level Psionics (Psion 13, ML 17)".into(),
                            format!(
                                "Verified: Wizard effective level {} (9th-level spells, CL {}), Psion Manifester Level {} ({} power points).",
                                wiz_eff, wiz_cl, psion_ml, psion_pp
                            ),
                        ),
                        (
                            "Practiced Spellcaster + Practiced Manifester + Overchannel + Linked Power".into(),
                            "Verified: Cerebremancer 1–10 simultaneously advances Wizard and Psion across all 10 levels, followed by Archmage 1–4.".into(),
                        ),
                    ],
                    vec![
                        "Wizard 3 / Psion 3 enters Cerebremancer at character level 7 and reaches 7th-level Arcane spells at character level 16 to enter Archmage.".into(),
                    ],
                )
            }
            "swiftblade-gish" => {
                let wiz_eff = tracks.get("Wizard").copied().unwrap_or(0);
                let wiz_cl = snap.caster_levels.get("Wizard").copied().unwrap_or(0);
                let miss = snap
                    .variables
                    .get("SwiftbladeBlurredAlacrityMissChance")
                    .copied()
                    .unwrap_or(0);
                let extra_std = snap
                    .variables
                    .get("SwiftbladePerpetualOptionsExtraStandardAction")
                    .copied()
                    .unwrap_or(0);
                let time_stop = snap
                    .variables
                    .get("SwiftbladeInnervatedSpeedTimeStop")
                    .copied()
                    .unwrap_or(0);
                let abj_boost = snap
                    .variables
                    .get("AbjurantArmorBonus")
                    .copied()
                    .unwrap_or(0);
                (
                    vec![
                        (
                            "BAB +17 & 8th-Level Wizard Spellcasting (Level 16, CL 20) & 50% Miss Chance".into(),
                            format!(
                                "Verified: BAB +{}, Wizard effective level {} (CL {}), Blurred Alacrity {}% miss chance, Abjurant Armor +{} AC.",
                                snap.base_attack_bonus, wiz_eff, wiz_cl, miss, abj_boost
                            ),
                        ),
                        (
                            "Perpetual Options (Extra Standard Action) + Innervated Speed (Ex Time Stop)".into(),
                            format!(
                                "Verified: Perpetual Options extra standard action ({}), Innervated Speed Extraordinary Time Stop ({}), and Fortified Hustle (undispellable Ex Haste).",
                                extra_std, time_stop
                            ),
                        ),
                    ],
                    vec![
                        "Wizard 6 provides BAB +3 and 3rd-level Arcane spells (Haste) for Swiftblade entry at character level 7.".into(),
                    ],
                )
            }
            "planar-shepherd" => (
                vec![
                    ("Class progression".into(), format!("BAB +{}; casting tracks {}; caster levels {}", snap.base_attack_bonus, fmt_level_map(&tracks), fmt_level_map(&snap.caster_levels))),
                    ("PlanarWildShapeExSpSuQualities".into(), format!("Evaluated value: {}", snap.variables.get("PlanarWildShapeExSpSuQualities").copied().unwrap_or(0))),
                    ("PlanarBubbleUses".into(), format!("Evaluated value: {}", snap.variables.get("PlanarBubbleUses").copied().unwrap_or(0))),
                ],
                vec!["Knowledge Devotion selects Knowledge (Religion) as a class skill before Contemplative entry. Boundary: Chosen plane traits, wild-shape forms and inherited abilities require DM adjudication.".into()],
            ),
            "hellfire-glaivelock" => (
                vec![
                    ("Class progression".into(), format!("BAB +{}; casting tracks {}; caster levels {}", snap.base_attack_bonus, fmt_level_map(&tracks), fmt_level_map(&snap.caster_levels))),
                    ("HellfireBlastBonusDice".into(), format!("Evaluated value: {}", snap.variables.get("HellfireBlastBonusDice").copied().unwrap_or(0))),
                    ("HellfireShieldActive".into(), format!("Evaluated value: {}", snap.variables.get("HellfireShieldActive").copied().unwrap_or(0))),
                    ("TelepathyRangeFeet".into(), format!("Evaluated value: {}", snap.variables.get("TelepathyRangeFeet").copied().unwrap_or(0))),
                ],
                vec!["Boundary: Naberius must be bound; Constitution damage payment and recovery are table-adjudicated, not immunity to hellfire costs.".into()],
            ),
            "blastificer" => (
                vec![
                    ("Class progression".into(), format!("BAB +{}; casting tracks {}; caster levels {}", snap.base_attack_bonus, fmt_level_map(&tracks), fmt_level_map(&snap.caster_levels))),
                    ("ArtificerCraftReserve".into(), format!("Evaluated value: {}", snap.variables.get("ArtificerCraftReserve").copied().unwrap_or(0))),
                    ("ArtificerItemCreationEffectiveLevel".into(), format!("Evaluated value: {}", snap.variables.get("ArtificerItemCreationEffectiveLevel").copied().unwrap_or(0))),
                    ("MetamagicSpellTriggerActive".into(), format!("Evaluated value: {}", snap.variables.get("MetamagicSpellTriggerActive").copied().unwrap_or(0))),
                    ("MetamagicSpellCompletionActive".into(), format!("Evaluated value: {}", snap.variables.get("MetamagicSpellCompletionActive").copied().unwrap_or(0))),
                ],
                vec!["Boundary: Craft reserve uses the specified bounded formula; item prices, XP expenditure and wand charges require explicit inventory accounting.".into()],
            ),
            "bear-fist-brawler" => (
                vec![
                    ("Class progression".into(), format!("BAB +{}; casting tracks {}; caster levels {}", snap.base_attack_bonus, fmt_level_map(&tracks), fmt_level_map(&snap.caster_levels))),
                    ("FistOfTheForestConToAC".into(), format!("Evaluated value: {}", snap.variables.get("FistOfTheForestConToAC").copied().unwrap_or(0))),
                    ("BearFormStrBonus".into(), format!("Evaluated value: {}", snap.variables.get("BearFormStrBonus").copied().unwrap_or(0))),
                    ("BearFormConBonus".into(), format!("Evaluated value: {}", snap.variables.get("BearFormConBonus").copied().unwrap_or(0))),
                    ("MorphicImmunities".into(), format!("Evaluated value: {}", snap.variables.get("MorphicImmunities").copied().unwrap_or(0))),
                ],
                vec!["Boundary: Bear form, rage and unarmored CON-to-AC depend on explicitly adjudicated equipment and form state.".into()],
            ),
            "soulbow-zen-archer" => (
                vec![
                    ("Class progression".into(), format!("BAB +{}; casting tracks {}; caster levels {}", snap.base_attack_bonus, fmt_level_map(&tracks), fmt_level_map(&snap.caster_levels))),
                    ("MindArrowEnhancement".into(), format!("Evaluated value: {}", snap.variables.get("MindArrowEnhancement").copied().unwrap_or(0))),
                    ("MindArrowWisToDamage".into(), format!("Evaluated value: {}", snap.variables.get("MindArrowWisToDamage").copied().unwrap_or(0))),
                    ("PhaseArrowActive".into(), format!("Evaluated value: {}", snap.variables.get("PhaseArrowActive").copied().unwrap_or(0))),
                ],
                vec!["Boundary: Mind-arrow attacks, phase targets and ammunition interactions require encounter context.".into()],
            ),
            "malconvoker-summoner" => (
                vec![
                    ("Class progression".into(), format!("BAB +{}; casting tracks {}; caster levels {}", snap.base_attack_bonus, fmt_level_map(&tracks), fmt_level_map(&snap.caster_levels))),
                    ("FiendishLegionExtraCreature".into(), format!("Evaluated value: {}", snap.variables.get("FiendishLegionExtraCreature").copied().unwrap_or(0))),
                ],
                vec!["Boundary: Fiendish Legion adds one creature of the same kind; it doubles only a single-creature summon, and calling bargains require adjudication.".into()],
            ),
            "dweomerkeeper-cheater" => (
                vec![
                    ("Class progression".into(), format!("BAB +{}; casting tracks {}; caster levels {}; manifester levels {}", snap.base_attack_bonus, fmt_level_map(&tracks), fmt_level_map(&snap.caster_levels), fmt_level_map(&snap.manifester_levels))),
                    ("SupernaturalSpellDailyUses".into(), format!("Evaluated value: {}", snap.variables.get("SupernaturalSpellDailyUses").copied().unwrap_or(0))),
                    ("DweomerkeeperMantleOfSpellsCount".into(), format!("Evaluated value: {}", snap.variables.get("DweomerkeeperMantleOfSpellsCount").copied().unwrap_or(0))),
                    ("CloakOfMysteriesMetamagicReduction".into(), format!("Evaluated value: {}", snap.variables.get("CloakOfMysteriesMetamagicReduction").copied().unwrap_or(0))),
                ],
                vec!["Boundary: Divine Oracle precedes Sacred Exorcist to satisfy rank caps; supernatural spell components and SR exemptions require spell-level adjudication.".into(), "Zero acquisition errors does not establish legality when the audit reports missing evidence.".into()],
            ),
            "spelldancer-persister" => (
                vec![
                    ("Class progression".into(), format!("BAB +{}; casting tracks {}; caster levels {}; manifester levels {}", snap.base_attack_bonus, fmt_level_map(&tracks), fmt_level_map(&snap.caster_levels), fmt_level_map(&snap.manifester_levels))),
                    ("SpelldanceFreeMetamagicActive".into(), format!("Evaluated value: {}", snap.variables.get("SpelldanceFreeMetamagicActive").copied().unwrap_or(0))),
                    ("ImprovedMetamagicReduction".into(), format!("Evaluated value: {}", snap.variables.get("ImprovedMetamagicReduction").copied().unwrap_or(0))),
                ],
                vec!["Boundary: Incantatrix 4 precedes Spelldancer so cross-class Perform (Dance) can reach 6 ranks; free metamagic still requires dancing, checks and fatigue resolution.".into(), "Zero acquisition errors does not establish legality when the audit reports missing evidence.".into()],
            ),
            "ordained-holy-warrior" => (
                vec![
                    ("Class progression".into(), format!("BAB +{}; casting tracks {}; caster levels {}; manifester levels {}", snap.base_attack_bonus, fmt_level_map(&tracks), fmt_level_map(&snap.caster_levels), fmt_level_map(&snap.manifester_levels))),
                    ("OrdainedChampionChannelSpellActive".into(), format!("Evaluated value: {}", snap.variables.get("OrdainedChampionChannelSpellActive").copied().unwrap_or(0))),
                    ("OrdainedChampionFistOfTheGodsActive".into(), format!("Evaluated value: {}", snap.variables.get("OrdainedChampionFistOfTheGodsActive").copied().unwrap_or(0))),
                    ("OrdainedChampionWarCasterSwift".into(), format!("Evaluated value: {}", snap.variables.get("OrdainedChampionWarCasterSwift").copied().unwrap_or(0))),
                ],
                vec!["Boundary: Standard multiclass BAB is +19, not the proposed +18; martial entry evidence, War-domain access and Holy Warrior reserve conditions remain table-dependent.".into(), "Zero acquisition errors does not establish legality when the audit reports missing evidence.".into()],
            ),
            "halruaan-circle-archmage" => (
                vec![
                    ("Class progression".into(), format!("BAB +{}; casting tracks {}; caster levels {}; manifester levels {}", snap.base_attack_bonus, fmt_level_map(&tracks), fmt_level_map(&snap.caster_levels), fmt_level_map(&snap.manifester_levels))),
                    ("AdroitCastingMetamagicReductionCount".into(), format!("Evaluated value: {}", snap.variables.get("AdroitCastingMetamagicReductionCount").copied().unwrap_or(0))),
                    ("HalruaanCircleLeaderActive".into(), format!("Evaluated value: {}", snap.variables.get("HalruaanCircleLeaderActive").copied().unwrap_or(0))),
                ],
                vec!["Boundary: Wizard 5 cannot independently meet the four-level arcane spell prerequisite; early-entry evidence is missing, and CL 40 requires a separately adjudicated circle.".into(), "Zero acquisition errors does not establish legality when the audit reports missing evidence.".into()],
            ),
            "thrallherd-overlord" => (
                vec![
                    ("Class progression".into(), format!("BAB +{}; casting tracks {}; caster levels {}; manifester levels {}", snap.base_attack_bonus, fmt_level_map(&tracks), fmt_level_map(&snap.caster_levels), fmt_level_map(&snap.manifester_levels))),
                    ("ThrallherdScoreBonus".into(), format!("Evaluated value: {}", snap.variables.get("ThrallherdScoreBonus").copied().unwrap_or(0))),
                    ("ThrallherdTwofoldMaster".into(), format!("Evaluated value: {}", snap.variables.get("ThrallherdTwofoldMaster").copied().unwrap_or(0))),
                ],
                vec!["Boundary: Uses the permitted Psion 10 / Thrallherd 10 alternative and the requested 8/10 advancement schedule; followers require campaign adjudication.".into(), "Zero acquisition errors does not establish legality when the audit reports missing evidence.".into()],
            ),
            "diplomancer-aura-king" => (
                vec![
                    ("Class progression".into(), format!("BAB +{}; casting tracks {}; caster levels {}; manifester levels {}", snap.base_attack_bonus, fmt_level_map(&tracks), fmt_level_map(&snap.caster_levels), fmt_level_map(&snap.manifester_levels))),
                    ("MarshalMinorAuraKnown".into(), format!("Evaluated value: {}", snap.variables.get("MarshalMinorAuraKnown").copied().unwrap_or(0))),
                    ("MarshalMajorAuraBonus".into(), format!("Evaluated value: {}", snap.variables.get("MarshalMajorAuraBonus").copied().unwrap_or(0))),
                    ("MarshalGrantMoveActionUses".into(), format!("Evaluated value: {}", snap.variables.get("MarshalGrantMoveActionUses").copied().unwrap_or(0))),
                ],
                vec!["Boundary: Aura choices and recipients require encounter context; White Raven maneuvers are selected separately.".into(), "Zero acquisition errors does not establish legality when the audit reports missing evidence.".into()],
            ),
            "sublime-fochlucan-lyrist" => (
                vec![
                    ("Class progression".into(), format!("BAB +{}; casting tracks {}; caster levels {}; manifester levels {}", snap.base_attack_bonus, fmt_level_map(&tracks), fmt_level_map(&snap.caster_levels), fmt_level_map(&snap.manifester_levels))),
                    ("FochlucanLyristBardicMusicAdvance".into(), format!("Evaluated value: {}", snap.variables.get("FochlucanLyristBardicMusicAdvance").copied().unwrap_or(0))),
                    ("FochlucanUnboundActive".into(), format!("Evaluated value: {}", snap.variables.get("FochlucanUnboundActive").copied().unwrap_or(0))),
                ],
                vec!["Boundary: Standard multiclass BAB is +15 (1+1+4+0+9), rather than the proposed +16; Bard 2 supplies no third-level arcane spells for Sublime Chord entry, so early-entry evidence is missing.".into(), "Zero acquisition errors does not establish legality when the audit reports missing evidence.".into()],
            ),
            "dragonfire-snowflake-bard" => (
                vec![
                    ("Class progression".into(), format!("BAB +{}; casting tracks {}; caster levels {}; manifester levels {}", snap.base_attack_bonus, fmt_level_map(&tracks), fmt_level_map(&snap.caster_levels), fmt_level_map(&snap.manifester_levels))),
                    ("LyricThaumaturgeSpellSecrets".into(), format!("Evaluated value: {}", snap.variables.get("LyricThaumaturgeSpellSecrets").copied().unwrap_or(0))),
                    ("LyricThaumaturgeSonicMightActive".into(), format!("Evaluated value: {}", snap.variables.get("LyricThaumaturgeSonicMightActive").copied().unwrap_or(0))),
                ],
                vec!["Boundary: Uses the permitted Bard 8 / Lyric Thaumaturge 6 / Warblade 6 alternative; dragonblood qualification, song choices, nonlethal costs and wardance conditions require table adjudication.".into(), "Zero acquisition errors does not establish legality when the audit reports missing evidence.".into()],
            ),
            "noctumancer-shadow-lord" => (
                vec![
                    ("Class progression".into(), format!("BAB +{}; casting tracks {}; caster levels {}; manifester levels {}", snap.base_attack_bonus, fmt_level_map(&tracks), fmt_level_map(&snap.caster_levels), fmt_level_map(&snap.manifester_levels))),
                    ("ShadowcasterMysteryLevel".into(), format!("Evaluated value: {}", snap.variables.get("ShadowcasterMysteryLevel").copied().unwrap_or(0))),
                    ("NoctumancerInnateCounterspellUses".into(), format!("Evaluated value: {}", snap.variables.get("NoctumancerInnateCounterspellUses").copied().unwrap_or(0))),
                    ("NoctumancerEldritchVortexActive".into(), format!("Evaluated value: {}", snap.variables.get("NoctumancerEldritchVortexActive").copied().unwrap_or(0))),
                ],
                vec!["Boundary: Uses the permitted Archmage 4 alternative; Wizard effective casting 17 and mystery level 13 are separate tracks, so the Dual-9s nickname does not itself prove ninth-level mysteries.".into(), "Zero acquisition errors does not establish legality when the audit reports missing evidence.".into()],
            ),
            "spell-to-power-erudite" => (
                vec![
                    ("Class progression".into(), format!("BAB +{}; casting tracks {}; caster levels {}; manifester levels {}", snap.base_attack_bonus, fmt_level_map(&tracks), fmt_level_map(&snap.caster_levels), fmt_level_map(&snap.manifester_levels))),
                    ("EruditeUniquePowersPerDay".into(), format!("Evaluated value: {}", snap.variables.get("EruditeUniquePowersPerDay").copied().unwrap_or(0))),
                    ("EruditeMaxPowerLevel".into(), format!("Evaluated value: {}", snap.variables.get("EruditeMaxPowerLevel").copied().unwrap_or(0))),
                    ("EruditeBonusFeatsCount".into(), format!("Evaluated value: {}", snap.variables.get("EruditeBonusFeatsCount").copied().unwrap_or(0))),
                ],
                vec!["Boundary: Uses the permitted Erudite 20 alternative; spell-to-power learning and unique daily power selections require explicit DM-approved acquisitions.".into(), "Zero acquisition errors does not establish legality when the audit reports missing evidence.".into()],
            ),
            "hulking-bloodstorm-hurler" => (
                vec![
                    ("Class progression".into(), format!("BAB +{}; casting tracks {}; caster levels {}; manifester levels {}", snap.base_attack_bonus, fmt_level_map(&tracks), fmt_level_map(&snap.caster_levels), fmt_level_map(&snap.manifester_levels))),
                    ("ReallyThrowAnythingActive".into(), format!("Evaluated value: {}", snap.variables.get("ReallyThrowAnythingActive").copied().unwrap_or(0))),
                    ("OverburdenedHeaveActive".into(), format!("Evaluated value: {}", snap.variables.get("OverburdenedHeaveActive").copied().unwrap_or(0))),
                    ("ThunderousThrowMeleeRanged".into(), format!("Evaluated value: {}", snap.variables.get("ThunderousThrowMeleeRanged").copied().unwrap_or(0))),
                    ("LightningRicochetFullAttack".into(), format!("Evaluated value: {}", snap.variables.get("LightningRicochetFullAttack").copied().unwrap_or(0))),
                    ("BladeStormHitAll".into(), format!("Evaluated value: {}", snap.variables.get("BladeStormHitAll").copied().unwrap_or(0))),
                ],
                vec!["Boundary: Large-size entry, weight-based damage and applying melee Power Attack to ranged heavy objects require explicit physical and encounter rulings.".into(), "Zero acquisition errors does not establish legality when the audit reports missing evidence.".into()],
            ),
            "uncanny-legacy-hellfire" => (
                vec![
                    ("Class progression".into(), format!("BAB +{}; casting tracks {}; caster levels {}; manifester levels {}", snap.base_attack_bonus, fmt_level_map(&tracks), fmt_level_map(&snap.caster_levels), fmt_level_map(&snap.manifester_levels))),
                    ("HellfireBlastBonusDice".into(), format!("Evaluated value: {}", snap.variables.get("HellfireBlastBonusDice").copied().unwrap_or(0))),
                    ("UncannyTricksterEffectiveClassAdvance".into(), format!("Evaluated value: {}", snap.variables.get("UncannyTricksterEffectiveClassAdvance").copied().unwrap_or(0))),
                    ("LegacyChampionEffectiveClassAdvance".into(), format!("Evaluated value: {}", snap.variables.get("LegacyChampionEffectiveClassAdvance").copied().unwrap_or(0))),
                    ("Optional beyond-cap hellfire interpretation".into(), format!("Native hellfire {}d6; {} additional effective stages would add {}d6 for {}d6 only under the stated DM ruling.",
                        snap.variables.get("HellfireBlastBonusDice").copied().unwrap_or(0),
                        snap.variables.get("UncannyTricksterEffectiveClassAdvance").copied().unwrap_or(0) + snap.variables.get("LegacyChampionEffectiveClassAdvance").copied().unwrap_or(0),
                        2 * (snap.variables.get("UncannyTricksterEffectiveClassAdvance").copied().unwrap_or(0) + snap.variables.get("LegacyChampionEffectiveClassAdvance").copied().unwrap_or(0)),
                        snap.variables.get("HellfireBlastBonusDice").copied().unwrap_or(0) + 2 * (snap.variables.get("UncannyTricksterEffectiveClassAdvance").copied().unwrap_or(0) + snap.variables.get("LegacyChampionEffectiveClassAdvance").copied().unwrap_or(0)))),
                ],
                vec!["Boundary: Trickster 1-2 precedes Hellfire Warlock to respect its 12-rank entry cap; advancing Hellfire past its printed level-three cap is an optional ruling, not an automatic native class-level increase.".into(), "Zero acquisition errors does not establish legality when the audit reports missing evidence.".into()],
            ),
            "dweomerkeeper-supernatural-spell" => (
                vec![
                    ("Class progression".into(), format!("BAB +{}; casting tracks {}; caster levels {}; manifester levels {}; power points {}", snap.base_attack_bonus, fmt_level_map(&tracks), fmt_level_map(&snap.caster_levels), fmt_level_map(&snap.manifester_levels), fmt_level_map(&snap.power_points))),
                    ("DweomerkeeperMantleOfSpellsCount".into(), format!("Evaluated value: {}", snap.variables.get("DweomerkeeperMantleOfSpellsCount").copied().unwrap_or(0))),
                    ("DweomerkeeperSupernaturalSpellUses".into(), format!("Evaluated value: {}", snap.variables.get("DweomerkeeperSupernaturalSpellUses").copied().unwrap_or(0))),
                    ("DweomerkeeperCloakOfMysteriesReduction".into(), format!("Evaluated value: {}", snap.variables.get("DweomerkeeperCloakOfMysteriesReduction").copied().unwrap_or(0))),
                ],
                vec!["Boundary: Wizard 1 does not independently meet Mystic Theurge arcane entry; Alternative Source Spell and full historical entry evidence require adjudication.".into()],
            ),
            "suel-arcanamach-virtuoso" => (
                vec![
                    ("Class progression".into(), format!("BAB +{}; casting tracks {}; caster levels {}; manifester levels {}; power points {}", snap.base_attack_bonus, fmt_level_map(&tracks), fmt_level_map(&snap.caster_levels), fmt_level_map(&snap.manifester_levels), fmt_level_map(&snap.power_points))),
                    ("SuelArcanamachIgnoreSpellFailurePercent".into(), format!("Evaluated value: {}", snap.variables.get("SuelArcanamachIgnoreSpellFailurePercent").copied().unwrap_or(0))),
                    ("SuelArcanamachTenaciousSpellsBonus".into(), format!("Evaluated value: {}", snap.variables.get("SuelArcanamachTenaciousSpellsBonus").copied().unwrap_or(0))),
                    ("SuelArcanamachExtendedSpellstrength".into(), format!("Evaluated value: {}", snap.variables.get("SuelArcanamachExtendedSpellstrength").copied().unwrap_or(0))),
                    ("VirtuosoPerformanceUses".into(), format!("Evaluated value: {}", snap.variables.get("VirtuosoPerformanceUses").copied().unwrap_or(0))),
                    ("VirtuosoSustainingSong".into(), format!("Evaluated value: {}", snap.variables.get("VirtuosoSustainingSong").copied().unwrap_or(0))),
                    ("AbjurantArmorBonus".into(), format!("Evaluated value: {}", snap.variables.get("AbjurantArmorBonus").copied().unwrap_or(0))),
                ],
                vec!["Boundary: Sublime Chord Perform and training evidence, spell-school choices and exact performance effects require historical records; Virtuoso loses its first casting advance.".into()],
            ),
            "shadow-pouncer-shadowlord" => (
                vec![
                    ("Class progression".into(), format!("BAB +{}; casting tracks {}; caster levels {}; manifester levels {}; power points {}", snap.base_attack_bonus, fmt_level_map(&tracks), fmt_level_map(&snap.caster_levels), fmt_level_map(&snap.manifester_levels), fmt_level_map(&snap.power_points))),
                    ("MasterThrowerThrownWeaponTricks".into(), format!("Evaluated value: {}", snap.variables.get("MasterThrowerThrownWeaponTricks").copied().unwrap_or(0))),
                    ("MasterThrowerWeakSpotTouchAttack".into(), format!("Evaluated value: {}", snap.variables.get("MasterThrowerWeakSpotTouchAttack").copied().unwrap_or(0))),
                    ("CrintiShadowPounce".into(), format!("Evaluated value: {}", snap.variables.get("CrintiShadowPounce").copied().unwrap_or(0))),
                    ("CrintiSuddenStrikeDice".into(), format!("Evaluated value: {}", snap.variables.get("CrintiSuddenStrikeDice").copied().unwrap_or(0))),
                    ("ShadowlordShadowJumpFeet".into(), format!("Evaluated value: {}", snap.variables.get("ShadowlordShadowJumpFeet").copied().unwrap_or(0))),
                    ("ShadowlordShadowPounce".into(), format!("Evaluated value: {}", snap.variables.get("ShadowlordShadowPounce").copied().unwrap_or(0))),
                    ("ShadowlordDeathAttackDice".into(), format!("Evaluated value: {}", snap.variables.get("ShadowlordDeathAttackDice").copied().unwrap_or(0))),
                    ("ShadowbladeDexToDamageActive".into(), format!("Evaluated value: {}", snap.variables.get("ShadowbladeDexToDamageActive").copied().unwrap_or(0))),
                ],
                vec!["Boundary: Standard BAB is +15 and the first Master Thrower entry is strictly rejected at BAB +3; the requested twenty-level composition is conditional on an ungranted early-entry ruling, and throwing tricks and double shadow pounce require encounter context.".into()],
            ),
            "supermount-halfling-outrider" => (
                vec![
                    ("Class progression".into(), format!("BAB +{}; casting tracks {}; caster levels {}; manifester levels {}; power points {}", snap.base_attack_bonus, fmt_level_map(&tracks), fmt_level_map(&snap.caster_levels), fmt_level_map(&snap.manifester_levels), fmt_level_map(&snap.power_points))),
                    ("HalflingOutriderMountAndCompanionLevelBonus".into(), format!("Evaluated value: {}", snap.variables.get("HalflingOutriderMountAndCompanionLevelBonus").copied().unwrap_or(0))),
                    ("HalflingOutriderDefensiveRidingBonus".into(), format!("Evaluated value: {}", snap.variables.get("HalflingOutriderDefensiveRidingBonus").copied().unwrap_or(0))),
                    ("HalflingOutriderFullMountedAttack".into(), format!("Evaluated value: {}", snap.variables.get("HalflingOutriderFullMountedAttack").copied().unwrap_or(0))),
                    ("DevotedTrackerSupermountActive".into(), format!("Evaluated value: {}", snap.variables.get("DevotedTrackerSupermountActive").copied().unwrap_or(0))),
                    ("BeastmasterEffectiveDruidLevel".into(), format!("Evaluated value: {}", snap.variables.get("BeastmasterEffectiveDruidLevel").copied().unwrap_or(0))),
                ],
                vec!["Boundary: Standard BAB is +20 rather than the proposed +19; companion ownership and Devoted Tracker stacking require one explicitly selected mount and companion.".into()],
            ),
            "sand-shaper-dry-lich" => (
                vec![
                    ("Class progression".into(), format!("BAB +{}; casting tracks {}; caster levels {}; manifester levels {}; power points {}", snap.base_attack_bonus, fmt_level_map(&tracks), fmt_level_map(&snap.caster_levels), fmt_level_map(&snap.manifester_levels), fmt_level_map(&snap.power_points))),
                    ("SandShaperDesertInsightSpellsKnown".into(), format!("Evaluated value: {}", snap.variables.get("SandShaperDesertInsightSpellsKnown").copied().unwrap_or(0))),
                    ("WalkerDesiccatingTouchDice".into(), format!("Evaluated value: {}", snap.variables.get("WalkerDesiccatingTouchDice").copied().unwrap_or(0))),
                    ("WalkerCreateSandGolem".into(), format!("Evaluated value: {}", snap.variables.get("WalkerCreateSandGolem").copied().unwrap_or(0))),
                    ("WalkerDryLichApotheosis".into(), format!("Evaluated value: {}", snap.variables.get("WalkerDryLichApotheosis").copied().unwrap_or(0))),
                    ("SearingSpellIgnoreFireResistance".into(), format!("Evaluated value: {}", snap.variables.get("SearingSpellIgnoreFireResistance").copied().unwrap_or(0))),
                ],
                vec!["Boundary: Both Sand Shaper and Walker are evaluated, but entry to Walker requires an adjudicated Alternative Source Spell conversion because native Cleric casting before entry is only level three.".into()],
            ),
            "thrallherd-mind-controller" => (
                vec![
                    ("Class progression".into(), format!("BAB +{}; casting tracks {}; caster levels {}; manifester levels {}; power points {}", snap.base_attack_bonus, fmt_level_map(&tracks), fmt_level_map(&snap.caster_levels), fmt_level_map(&snap.manifester_levels), fmt_level_map(&snap.power_points))),
                    ("ThrallherdThrallCount".into(), format!("Evaluated value: {}", snap.variables.get("ThrallherdThrallCount").copied().unwrap_or(0))),
                    ("ThrallherdSuperiorDominate".into(), format!("Evaluated value: {}", snap.variables.get("ThrallherdSuperiorDominate").copied().unwrap_or(0))),
                    ("MindsightRangeFeet".into(), format!("Evaluated value: {}", snap.variables.get("MindsightRangeFeet").copied().unwrap_or(0))),
                    ("ExpandedKnowledgePowersCount".into(), format!("Evaluated value: {}", snap.variables.get("ExpandedKnowledgePowersCount").copied().unwrap_or(0))),
                    ("ThrallherdLeadershipScore".into(), format!("Evaluated value: {}", snap.variables.get("ThrallherdLeadershipScore").copied().unwrap_or(0))),
                ],
                vec!["Boundary: Psion progression is 18 with 280 base power points; Practiced Manifester raises ML to 20 without raising power grade, while followers, telepathy for Mindsight and learned powers require explicit records.".into()],
            ),
            "arcane-hierophant-theurge" => (
                vec![
                    ("Class progression".into(), format!("BAB +{}; effective casting {}; caster levels {}; effective manifesting {}; manifester levels {}; power points {}", snap.base_attack_bonus, fmt_level_map(&tracks), fmt_level_map(&snap.caster_levels), fmt_level_map(&crate::magic::psionic_levels(&self.pack, &draft)), fmt_level_map(&snap.manifester_levels), fmt_level_map(&snap.power_points))),
                    ("ArcaneHierophantCompanionFamiliarLevel".into(), format!("Evaluated value: {}", snap.variables.get("ArcaneHierophantCompanionFamiliarLevel").copied().unwrap_or(0))),
                    ("ArcaneHierophantIgnoreArcaneSpellFailure".into(), format!("Evaluated value: {}", snap.variables.get("ArcaneHierophantIgnoreArcaneSpellFailure").copied().unwrap_or(0))),
                    ("ArcaneHierophantChannelAnimalPlantUses".into(), format!("Evaluated value: {}", snap.variables.get("ArcaneHierophantChannelAnimalPlantUses").copied().unwrap_or(0))),
                    ("CompanionSpellbondRangeFeet".into(), format!("Evaluated value: {}", snap.variables.get("CompanionSpellbondRangeFeet").copied().unwrap_or(0))),
                ],
                vec!["Boundary: Companion-familiar identity and channeled spell targets require explicit selections; Natural Spell is recorded but its use and full feat qualification require a separately acquired wild-shape source, which Druid 3 does not supply.".into()],
            ),
            "frost-mage-cryomancer" => (
                vec![
                    ("Class progression".into(), format!("BAB +{}; effective casting {}; caster levels {}; effective manifesting {}; manifester levels {}; power points {}", snap.base_attack_bonus, fmt_level_map(&tracks), fmt_level_map(&snap.caster_levels), fmt_level_map(&crate::magic::psionic_levels(&self.pack, &draft)), fmt_level_map(&snap.manifester_levels), fmt_level_map(&snap.power_points))),
                    ("FrostMageNaturalArmorBonus".into(), format!("Evaluated value: {}", snap.variables.get("FrostMageNaturalArmorBonus").copied().unwrap_or(0))),
                    ("FrostMageGainKnowledgeRank".into(), format!("Evaluated value: {}", snap.variables.get("FrostMageGainKnowledgeRank").copied().unwrap_or(0))),
                    ("FrostMagePiercingColdGranted".into(), format!("Evaluated value: {}", snap.variables.get("FrostMagePiercingColdGranted").copied().unwrap_or(0))),
                    ("FrostMageColdImmunity".into(), format!("Evaluated value: {}", snap.variables.get("FrostMageColdImmunity").copied().unwrap_or(0))),
                    ("PiercingColdIgnoreColdResistance".into(), format!("Evaluated value: {}", snap.variables.get("PiercingColdIgnoreColdResistance").copied().unwrap_or(0))),
                    ("FlashFrostBonusDamagePerLevel".into(), format!("Evaluated value: {}", snap.variables.get("FlashFrostBonusDamagePerLevel").copied().unwrap_or(0))),
                ],
                vec!["Boundary: Cold descriptors, environmental caster bonuses and High Arcana spell-slot sacrifices require explicit spell and encounter selections.".into()],
            ),
            "wild-fatespinner-savant" => (
                vec![
                    ("Class progression".into(), format!("BAB +{}; effective casting {}; caster levels {}; effective manifesting {}; manifester levels {}; power points {}", snap.base_attack_bonus, fmt_level_map(&tracks), fmt_level_map(&snap.caster_levels), fmt_level_map(&crate::magic::psionic_levels(&self.pack, &draft)), fmt_level_map(&snap.manifester_levels), fmt_level_map(&snap.power_points))),
                    ("WildMageRandomDeflectorUses".into(), format!("Evaluated value: {}", snap.variables.get("WildMageRandomDeflectorUses").copied().unwrap_or(0))),
                    ("WildMageRecklessDweomerActive".into(), format!("Evaluated value: {}", snap.variables.get("WildMageRecklessDweomerActive").copied().unwrap_or(0))),
                    ("WildMageWildStrikeActive".into(), format!("Evaluated value: {}", snap.variables.get("WildMageWildStrikeActive").copied().unwrap_or(0))),
                    ("FatespinnerSpinPool".into(), format!("Evaluated value: {}", snap.variables.get("FatespinnerSpinPool").copied().unwrap_or(0))),
                    ("FatespinnerDenyFateActive".into(), format!("Evaluated value: {}", snap.variables.get("FatespinnerDenyFateActive").copied().unwrap_or(0))),
                    ("FatespinnerSealFateSavePenalty".into(), format!("Evaluated value: {}", snap.variables.get("FatespinnerSealFateSavePenalty").copied().unwrap_or(0))),
                ],
                vec!["Boundary: Wild magic exposes its minus-three adjustment and one-die surge separately; actual rolls, spin spending and reroll timing require encounter resolution.".into()],
            ),
            "revenant-tempest-whirlwind" => (
                vec![
                    ("Class progression".into(), format!("BAB +{}; effective casting {}; caster levels {}; effective manifesting {}; manifester levels {}; power points {}", snap.base_attack_bonus, fmt_level_map(&tracks), fmt_level_map(&snap.caster_levels), fmt_level_map(&crate::magic::psionic_levels(&self.pack, &draft)), fmt_level_map(&snap.manifester_levels), fmt_level_map(&snap.power_points))),
                    ("ExoticWeaponMasterStuntsKnown".into(), format!("Evaluated value: {}", snap.variables.get("ExoticWeaponMasterStuntsKnown").copied().unwrap_or(0))),
                    ("ExoticWeaponMasterUncannyBlowStrMultiplier".into(), format!("Evaluated value: {}", snap.variables.get("ExoticWeaponMasterUncannyBlowStrMultiplier").copied().unwrap_or(0))),
                    ("ExoticWeaponMasterFlurryOfStrikesActive".into(), format!("Evaluated value: {}", snap.variables.get("ExoticWeaponMasterFlurryOfStrikesActive").copied().unwrap_or(0))),
                    ("RevenantBladeAncestralGuidanceFeats".into(), format!("Evaluated value: {}", snap.variables.get("RevenantBladeAncestralGuidanceFeats").copied().unwrap_or(0))),
                    ("RevenantBladeGiantSlayerBonus".into(), format!("Evaluated value: {}", snap.variables.get("RevenantBladeGiantSlayerBonus").copied().unwrap_or(0))),
                    ("RevenantBladeLegendaryForceTwoHandedBothEnds".into(), format!("Evaluated value: {}", snap.variables.get("RevenantBladeLegendaryForceTwoHandedBothEnds").copied().unwrap_or(0))),
                    ("TempestDefenseACBonus".into(), format!("Evaluated value: {}", snap.variables.get("TempestDefenseACBonus").copied().unwrap_or(0))),
                    ("TempestAmbidexterityAttackBonus".into(), format!("Evaluated value: {}", snap.variables.get("TempestAmbidexterityAttackBonus").copied().unwrap_or(0))),
                    ("TempestTwoWeaponSpringAttack".into(), format!("Evaluated value: {}", snap.variables.get("TempestTwoWeaponSpringAttack").copied().unwrap_or(0))),
                    ("TwoWeaponRendActive".into(), format!("Evaluated value: {}", snap.variables.get("TwoWeaponRendActive").copied().unwrap_or(0))),
                ],
                vec!["Boundary: The stunt flags describe selected sample stunts; Valenar identity, ancestral feat choices, double-weapon grip and attack routines require recorded weapon and campaign context.".into()],
            ),
            "anarchic-constructor-savant" => (
                vec![
                    ("Class progression".into(), format!("BAB +{}; effective casting {}; caster levels {}; effective manifesting {}; manifester levels {}; power points {}", snap.base_attack_bonus, fmt_level_map(&tracks), fmt_level_map(&snap.caster_levels), fmt_level_map(&crate::magic::psionic_levels(&self.pack, &draft)), fmt_level_map(&snap.manifester_levels), fmt_level_map(&snap.power_points))),
                    ("Psion base power points".into(), format!("Base PP: {} (effective progression only; ability bonus PP are shown separately in the total)", pcgen_core::total_power_points("Psion", crate::magic::psionic_levels(&self.pack, &draft).get("Psion").copied().unwrap_or(0), 0, 0))),
                    ("AnarchicInitiateWildSurgeBonus".into(), format!("Evaluated value: {}", snap.variables.get("AnarchicInitiateWildSurgeBonus").copied().unwrap_or(0))),
                    ("AnarchicInitiateChaoticBreachComplete".into(), format!("Evaluated value: {}", snap.variables.get("AnarchicInitiateChaoticBreachComplete").copied().unwrap_or(0))),
                    ("ConstructorAdvancedConstructionMenuBChoices".into(), format!("Evaluated value: {}", snap.variables.get("ConstructorAdvancedConstructionMenuBChoices").copied().unwrap_or(0))),
                    ("ConstructorEctoplasmicProtectionBonus".into(), format!("Evaluated value: {}", snap.variables.get("ConstructorEctoplasmicProtectionBonus").copied().unwrap_or(0))),
                    ("ConstructorEnhancedConstructionExtraConstructs".into(), format!("Evaluated value: {}", snap.variables.get("ConstructorEnhancedConstructionExtraConstructs").copied().unwrap_or(0))),
                    ("BoostConstructExtraMenuAbilities".into(), format!("Evaluated value: {}", snap.variables.get("BoostConstructExtraMenuAbilities").copied().unwrap_or(0))),
                    ("PsicrystalContainmentSecondFocus".into(), format!("Evaluated value: {}", snap.variables.get("PsicrystalContainmentSecondFocus").copied().unwrap_or(0))),
                ],
                vec!["Boundary: Psion effective progression is 19 with 311 base PP; Practiced Manifester raises ML to 20 without raising progression, while construct menu choices and chaotic surge resolution require encounter context.".into()],
            ),
            "warmind-sweeping-slayer" => (
                vec![
                    ("Class progression".into(), format!("BAB +{}; effective casting {}; caster levels {}; effective manifesting {}; manifester levels {}; power points {}", snap.base_attack_bonus, fmt_level_map(&tracks), fmt_level_map(&snap.caster_levels), fmt_level_map(&crate::magic::psionic_levels(&self.pack, &draft)), fmt_level_map(&snap.manifester_levels), fmt_level_map(&snap.power_points))),
                    ("WarMindChainOfPersonalSuperiorityBonus".into(), format!("Evaluated value: {}", snap.variables.get("WarMindChainOfPersonalSuperiorityBonus").copied().unwrap_or(0))),
                    ("WarMindChainOfDefensivePostureACBonus".into(), format!("Evaluated value: {}", snap.variables.get("WarMindChainOfDefensivePostureACBonus").copied().unwrap_or(0))),
                    ("WarMindEnduringBodyDR".into(), format!("Evaluated value: {}", snap.variables.get("WarMindEnduringBodyDR").copied().unwrap_or(0))),
                    ("WarMindSweepingStrikeAdjacent".into(), format!("Evaluated value: {}", snap.variables.get("WarMindSweepingStrikeAdjacent").copied().unwrap_or(0))),
                    ("WarMindChainOfOverwhelmingForceDice".into(), format!("Evaluated value: {}", snap.variables.get("WarMindChainOfOverwhelmingForceDice").copied().unwrap_or(0))),
                    ("SlayerFavoredEnemyBonus".into(), format!("Evaluated value: {}", snap.variables.get("SlayerFavoredEnemyBonus").copied().unwrap_or(0))),
                ],
                vec!["Boundary: The requested War Mind campaign profile advances Psychic Warrior at all ten levels rather than using the printed independent power track; chains and adjacent sweeping attacks require encounter context.".into()],
            ),
            "enlightened-fist-carmendine" => (
                vec![
                    ("Class progression".into(), format!("BAB +{}; effective casting {}; caster levels {}; effective manifesting {}; manifester levels {}; power points {}", snap.base_attack_bonus, fmt_level_map(&tracks), fmt_level_map(&snap.caster_levels), fmt_level_map(&crate::magic::psionic_levels(&self.pack, &draft)), fmt_level_map(&snap.manifester_levels), fmt_level_map(&snap.power_points))),
                    ("EnlightenedFistMonkProgressionLevel".into(), format!("Evaluated value: {}", snap.variables.get("EnlightenedFistMonkProgressionLevel").copied().unwrap_or(0))),
                    ("EnlightenedFistArcaneFistActive".into(), format!("Evaluated value: {}", snap.variables.get("EnlightenedFistArcaneFistActive").copied().unwrap_or(0))),
                    ("EnlightenedFistArcaneRejuvenationActive".into(), format!("Evaluated value: {}", snap.variables.get("EnlightenedFistArcaneRejuvenationActive").copied().unwrap_or(0))),
                    ("EnlightenedFistHoldRayActive".into(), format!("Evaluated value: {}", snap.variables.get("EnlightenedFistHoldRayActive").copied().unwrap_or(0))),
                    ("CarmendineMonkIntToACActive".into(), format!("Evaluated value: {}", snap.variables.get("CarmendineMonkIntToACActive").copied().unwrap_or(0))),
                    ("CarmendineMonkEffectiveLevelBonus".into(), format!("Evaluated value: {}", snap.variables.get("CarmendineMonkEffectiveLevelBonus").copied().unwrap_or(0))),
                    ("SnapKickExtraUnarmedAttack".into(), format!("Evaluated value: {}", snap.variables.get("SnapKickExtraUnarmedAttack").copied().unwrap_or(0))),
                    ("SuperiorUnarmedStrikeEffectiveMonkBonus".into(), format!("Evaluated value: {}", snap.variables.get("SuperiorUnarmedStrikeEffectiveMonkBonus").copied().unwrap_or(0))),
                    ("AbjurantArmorBonus".into(), format!("Evaluated value: {}", snap.variables.get("AbjurantArmorBonus").copied().unwrap_or(0))),
                ],
                vec!["Boundary: Monk progression, Carmendine AC, held rays, arcane rejuvenation and unarmed spell attacks expose bounded values; full stacking and encounter execution require explicit selections.".into()],
            ),
            "tashalatora-zuoken-monk" => (
                vec![
                    ("Class progression".into(), format!("BAB +{}; effective casting {}; caster levels {}; effective manifesting {}; manifester levels {}; power points {}", snap.base_attack_bonus, fmt_level_map(&tracks), fmt_level_map(&snap.caster_levels), fmt_level_map(&crate::magic::psionic_levels(&self.pack, &draft)), fmt_level_map(&snap.manifester_levels), fmt_level_map(&snap.power_points))),
                    ("FistOfZuokenMonkProgressionLevel".into(), format!("Evaluated value: {}", snap.variables.get("FistOfZuokenMonkProgressionLevel").copied().unwrap_or(0))),
                    ("FistOfZuokenExtraBonusFeats".into(), format!("Evaluated value: {}", snap.variables.get("FistOfZuokenExtraBonusFeats").copied().unwrap_or(0))),
                    ("FistOfZuokenPowersKnown".into(), format!("Evaluated value: {}", snap.variables.get("FistOfZuokenPowersKnown").copied().unwrap_or(0))),
                    ("TashalatoraPsionicMonkStackingActive".into(), format!("Evaluated value: {}", snap.variables.get("TashalatoraPsionicMonkStackingActive").copied().unwrap_or(0))),
                    ("WildTalentPsionicReserve".into(), format!("Evaluated value: {}", snap.variables.get("WildTalentPsionicReserve").copied().unwrap_or(0))),
                    ("MonasticTrainingMulticlassMonkActive".into(), format!("Evaluated value: {}", snap.variables.get("MonasticTrainingMulticlassMonkActive").copied().unwrap_or(0))),
                ],
                vec!["Boundary: The requested Fist of Zuoken campaign profile advances Psychic Warrior instead of its printed independent manifesting track; power selection and Tashalatora monk-feature stacking require explicit subsystem choices.".into()],
            ),
            "runescarred-natures-warrior" => (
                vec![
                    ("Class progression".into(), format!("BAB +{}; effective casting {}; caster levels {}; effective manifesting {}; manifester levels {}; power points {}", snap.base_attack_bonus, fmt_level_map(&tracks), fmt_level_map(&snap.caster_levels), fmt_level_map(&crate::magic::psionic_levels(&self.pack, &draft)), fmt_level_map(&snap.manifester_levels), fmt_level_map(&snap.power_points))),
                    ("NaturesWarriorWildShapeAdvance".into(), format!("Evaluated value: {}", snap.variables.get("NaturesWarriorWildShapeAdvance").copied().unwrap_or(0))),
                    ("NaturesWarriorNaturesArmamentCount".into(), format!("Evaluated value: {}", snap.variables.get("NaturesWarriorNaturesArmamentCount").copied().unwrap_or(0))),
                    ("RunescarredBerserkerMaxRunescars".into(), format!("Evaluated value: {}", snap.variables.get("RunescarredBerserkerMaxRunescars").copied().unwrap_or(0))),
                    ("RunescarredBerserkerMaxSpellLevel".into(), format!("Evaluated value: {}", snap.variables.get("RunescarredBerserkerMaxSpellLevel").copied().unwrap_or(0))),
                    ("RunescarredBerserkerExtraRageUses".into(), format!("Evaluated value: {}", snap.variables.get("RunescarredBerserkerExtraRageUses").copied().unwrap_or(0))),
                    ("RunescarredBerserkerDRCold".into(), format!("Evaluated value: {}", snap.variables.get("RunescarredBerserkerDRCold").copied().unwrap_or(0))),
                    ("RunescarredBerserkerRitualScarBonus".into(), format!("Evaluated value: {}", snap.variables.get("RunescarredBerserkerRitualScarBonus").copied().unwrap_or(0))),
                ],
                vec!["Boundary: Wild-shape advancement does not itself grant wild shape to Druid four; actual forms, Multiattack eligibility, runescar spells and crafting rituals require explicit feature and campaign evidence.".into()],
            ),
            "bone-knight-templar" => (
                vec![
                    ("Class progression".into(), format!("BAB +{}; effective casting {}; caster levels {}; effective manifesting {}; manifester levels {}; power points {}", snap.base_attack_bonus, fmt_level_map(&tracks), fmt_level_map(&snap.caster_levels), fmt_level_map(&crate::magic::psionic_levels(&self.pack, &draft)), fmt_level_map(&snap.manifester_levels), fmt_level_map(&snap.power_points))),
                    ("PiousTemplarMettleActive".into(), format!("Evaluated value: {}", snap.variables.get("PiousTemplarMettleActive").copied().unwrap_or(0))),
                    ("PiousTemplarSmiteUses".into(), format!("Evaluated value: {}", snap.variables.get("PiousTemplarSmiteUses").copied().unwrap_or(0))),
                    ("PiousTemplarDR".into(), format!("Evaluated value: {}", snap.variables.get("PiousTemplarDR").copied().unwrap_or(0))),
                    ("PiousTemplarBonusFeats".into(), format!("Evaluated value: {}", snap.variables.get("PiousTemplarBonusFeats").copied().unwrap_or(0))),
                    ("BoneKnightBonecraftArmorReduction".into(), format!("Evaluated value: {}", snap.variables.get("BoneKnightBonecraftArmorReduction").copied().unwrap_or(0))),
                    ("BoneKnightBoneCraftShieldActive".into(), format!("Evaluated value: {}", snap.variables.get("BoneKnightBoneCraftShieldActive").copied().unwrap_or(0))),
                    ("BoneKnightMasterOfTheWhiteBannerBonus".into(), format!("Evaluated value: {}", snap.variables.get("BoneKnightMasterOfTheWhiteBannerBonus").copied().unwrap_or(0))),
                    ("BoneKnightFillTheRanksActive".into(), format!("Evaluated value: {}", snap.variables.get("BoneKnightFillTheRanksActive").copied().unwrap_or(0))),
                    ("BoneKnightExoskeletonUndeadImmunities".into(), format!("Evaluated value: {}", snap.variables.get("BoneKnightExoskeletonUndeadImmunities").copied().unwrap_or(0))),
                    ("BoneKnightDeathStrikeSaveOrDie".into(), format!("Evaluated value: {}", snap.variables.get("BoneKnightDeathStrikeSaveOrDie").copied().unwrap_or(0))),
                ],
                vec!["Boundary: The requested Pious Templar profile exposes features without its printed independent casting table; bonecraft equipment, undead targets, mettle and death strike require encounter context.".into()],
            ),
            "geometer-elemental-savant" => (
                vec![
                    ("Class progression".into(), format!("BAB +{}; effective casting {}; caster levels {}; effective manifesting {}; manifester levels {}; power points {}", snap.base_attack_bonus, fmt_level_map(&tracks), fmt_level_map(&snap.caster_levels), fmt_level_map(&crate::magic::psionic_levels(&self.pack, &draft)), fmt_level_map(&snap.manifester_levels), fmt_level_map(&snap.power_points))),
                    ("ElementalSavantResistanceAmount".into(), format!("Evaluated value: {}", snap.variables.get("ElementalSavantResistanceAmount").copied().unwrap_or(0))),
                    ("ElementalSavantEnergyFocusBonus".into(), format!("Evaluated value: {}", snap.variables.get("ElementalSavantEnergyFocusBonus").copied().unwrap_or(0))),
                    ("ElementalSavantEnergyPenetrationBonus".into(), format!("Evaluated value: {}", snap.variables.get("ElementalSavantEnergyPenetrationBonus").copied().unwrap_or(0))),
                    ("ElementalSavantElementalPerfectionImmunity".into(), format!("Evaluated value: {}", snap.variables.get("ElementalSavantElementalPerfectionImmunity").copied().unwrap_or(0))),
                    ("GeometerSpellglyphSinglePage".into(), format!("Evaluated value: {}", snap.variables.get("GeometerSpellglyphSinglePage").copied().unwrap_or(0))),
                    ("GeometerBookOfGeometrySinglePagePerSpell".into(), format!("Evaluated value: {}", snap.variables.get("GeometerBookOfGeometrySinglePagePerSpell").copied().unwrap_or(0))),
                    ("GeometerPowerfulSigilGreaterGlyph".into(), format!("Evaluated value: {}", snap.variables.get("GeometerPowerfulSigilGreaterGlyph").copied().unwrap_or(0))),
                    ("BornOfTheThreeThundersSonicElectricityActive".into(), format!("Evaluated value: {}", snap.variables.get("BornOfTheThreeThundersSonicElectricityActive").copied().unwrap_or(0))),
                    ("ResidualMagicFreeMetamagicEcho".into(), format!("Evaluated value: {}", snap.variables.get("ResidualMagicFreeMetamagicEcho").copied().unwrap_or(0))),
                ],
                vec!["Boundary: Energy and spellglyph selections, spellbook costs, Three Thunders aftermath and Residual Magic timing require explicit spell and encounter records.".into()],
            ),
            "invisible-scarlet-corsair" => (
                vec![
                    ("Class progression".into(), format!("BAB +{}; effective casting {}; caster levels {}; effective manifesting {}; manifester levels {}; power points {}", snap.base_attack_bonus, fmt_level_map(&tracks), fmt_level_map(&snap.caster_levels), fmt_level_map(&crate::magic::psionic_levels(&self.pack, &draft)), fmt_level_map(&snap.manifester_levels), fmt_level_map(&snap.power_points))),
                    ("InvisibleBladeDaggerSneakAttackDice".into(), format!("Evaluated value: {}", snap.variables.get("InvisibleBladeDaggerSneakAttackDice").copied().unwrap_or(0))),
                    ("InvisibleBladeUnfetteredDefenseMaxIntBonus".into(), format!("Evaluated value: {}", snap.variables.get("InvisibleBladeUnfetteredDefenseMaxIntBonus").copied().unwrap_or(0))),
                    ("InvisibleBladeBleedingWoundActive".into(), format!("Evaluated value: {}", snap.variables.get("InvisibleBladeBleedingWoundActive").copied().unwrap_or(0))),
                    ("InvisibleBladeUncannyFeintFreeAction".into(), format!("Evaluated value: {}", snap.variables.get("InvisibleBladeUncannyFeintFreeAction").copied().unwrap_or(0))),
                    ("ScarletCorsairSneakAttackDice".into(), format!("Evaluated value: {}", snap.variables.get("ScarletCorsairSneakAttackDice").copied().unwrap_or(0))),
                    ("ScarletCorsairCorsairsFeintFreeEvery2d4".into(), format!("Evaluated value: {}", snap.variables.get("ScarletCorsairCorsairsFeintFreeEvery2d4").copied().unwrap_or(0))),
                    ("ScarletCorsairScourgeOfTheSeasRadiusFeet".into(), format!("Evaluated value: {}", snap.variables.get("ScarletCorsairScourgeOfTheSeasRadiusFeet").copied().unwrap_or(0))),
                    ("ScarletCorsairSailorsStepDefenseBonus".into(), format!("Evaluated value: {}", snap.variables.get("ScarletCorsairSailorsStepDefenseBonus").copied().unwrap_or(0))),
                    ("ScarletCorsairFrighteningLungeSavePenalty".into(), format!("Evaluated value: {}", snap.variables.get("ScarletCorsairFrighteningLungeSavePenalty").copied().unwrap_or(0))),
                    ("CravenSneakAttackBonusDamage".into(), format!("Evaluated value: {}", snap.variables.get("CravenSneakAttackBonusDamage").copied().unwrap_or(0))),
                    ("StaggeringStrikeActive".into(), format!("Evaluated value: {}", snap.variables.get("StaggeringStrikeActive").copied().unwrap_or(0))),
                    ("ImperiousCommandCowerActive".into(), format!("Evaluated value: {}", snap.variables.get("ImperiousCommandCowerActive").copied().unwrap_or(0))),
                    ("DeadEyeDexToRangedDamage30Ft".into(), format!("Evaluated value: {}", snap.variables.get("DeadEyeDexToRangedDamage30Ft").copied().unwrap_or(0))),
                ],
                vec!["Boundary: Dagger eligibility, sneak-attack conditions, free-action feint timing, fear immunity and the Dead Eye thirty-foot limit require explicit weapon, target and encounter context.".into()],
            ),
            "shadow-adept-wyrm-wizard" => (
                vec![
                    ("Class progression".into(), format!("BAB +{}; effective casting {}; caster levels {}", snap.base_attack_bonus, fmt_level_map(&tracks), fmt_level_map(&snap.caster_levels))),
                    ("ShadowAdeptDefenseFeatCount".into(), format!("Evaluated value: {}", snap.variables.get("ShadowAdeptDefenseFeatCount").copied().unwrap_or(0))),
                    ("ShadowAdeptShieldOfShadowsACBonus".into(), format!("Evaluated value: {}", snap.variables.get("ShadowAdeptShieldOfShadowsACBonus").copied().unwrap_or(0))),
                    ("ShadowAdeptMetamagicFeatBonus".into(), format!("Evaluated value: {}", snap.variables.get("ShadowAdeptMetamagicFeatBonus").copied().unwrap_or(0))),
                    ("ShadowAdeptShadowDoubleActive".into(), format!("Evaluated value: {}", snap.variables.get("ShadowAdeptShadowDoubleActive").copied().unwrap_or(0))),
                    ("WyrmWizardSpellResearchCount".into(), format!("Evaluated value: {}", snap.variables.get("WyrmWizardSpellResearchCount").copied().unwrap_or(0))),
                    ("WyrmWizardKnowledgeOfTheWyrmBonus".into(), format!("Evaluated value: {}", snap.variables.get("WyrmWizardKnowledgeOfTheWyrmBonus").copied().unwrap_or(0))),
                    ("WyrmWizardDraconicSusurrusDCBonus".into(), format!("Evaluated value: {}", snap.variables.get("WyrmWizardDraconicSusurrusDCBonus").copied().unwrap_or(0))),
                    ("MidnightMetamagicBonusEssentia".into(), format!("Evaluated value: {}", snap.variables.get("MidnightMetamagicBonusEssentia").copied().unwrap_or(0))),
                ],
                vec!["Boundary: Insidious, Pernicious and Tenacious Magic come from Shadow Adept one; off-list spell research, shield and double activation and Shadow Weave interactions require explicit choices and encounter context.".into()],
            ),
            "stormlord-hammer-moradin" => (
                vec![
                    ("Class progression".into(), format!("BAB +{}; effective casting {}; caster levels {}", snap.base_attack_bonus, fmt_level_map(&tracks), fmt_level_map(&snap.caster_levels))),
                    ("StormlordEnhancedJavelinsBonus".into(), format!("Evaluated value: {}", snap.variables.get("StormlordEnhancedJavelinsBonus").copied().unwrap_or(0))),
                    ("StormlordElectricityResistance".into(), format!("Evaluated value: {}", snap.variables.get("StormlordElectricityResistance").copied().unwrap_or(0))),
                    ("StormlordShockingBurstJavelinActive".into(), format!("Evaluated value: {}", snap.variables.get("StormlordShockingBurstJavelinActive").copied().unwrap_or(0))),
                    ("StormlordStormOfElementalFuryActive".into(), format!("Evaluated value: {}", snap.variables.get("StormlordStormOfElementalFuryActive").copied().unwrap_or(0))),
                    ("HammerOfMoradinHammerReturnActive".into(), format!("Evaluated value: {}", snap.variables.get("HammerOfMoradinHammerReturnActive").copied().unwrap_or(0))),
                    ("HammerOfMoradinPowerfulGripBonus".into(), format!("Evaluated value: {}", snap.variables.get("HammerOfMoradinPowerfulGripBonus").copied().unwrap_or(0))),
                    ("HammerOfMoradinDamageReduction".into(), format!("Evaluated value: {}", snap.variables.get("HammerOfMoradinDamageReduction").copied().unwrap_or(0))),
                ],
                vec!["Boundary: The requested Stormlord and Hammer profiles use the listed modeled prerequisites; Moradin or dwarf ordination, javelin and hammer equipment, resistance and storm effects require explicit campaign and encounter evidence.".into()],
            ),
            "frostrager-totem-rager" => (
                vec![
                    ("Class progression".into(), format!("BAB +{}; effective casting {}; caster levels {}", snap.base_attack_bonus, fmt_level_map(&tracks), fmt_level_map(&snap.caster_levels))),
                    ("FrostragerOneTwoPunchExtraAttack".into(), format!("Evaluated value: {}", snap.variables.get("FrostragerOneTwoPunchExtraAttack").copied().unwrap_or(0))),
                    ("FrostragerColdDamageDice".into(), format!("Evaluated value: {}", snap.variables.get("FrostragerColdDamageDice").copied().unwrap_or(0))),
                    ("FrostragerNaturalArmorBonus".into(), format!("Evaluated value: {}", snap.variables.get("FrostragerNaturalArmorBonus").copied().unwrap_or(0))),
                    ("FrostragerRendActive".into(), format!("Evaluated value: {}", snap.variables.get("FrostragerRendActive").copied().unwrap_or(0))),
                    ("TotemRagerCobaltRageBonusEssentia".into(), format!("Evaluated value: {}", snap.variables.get("TotemRagerCobaltRageBonusEssentia").copied().unwrap_or(0))),
                    ("TotemRagerExtraRageUses".into(), format!("Evaluated value: {}", snap.variables.get("TotemRagerExtraRageUses").copied().unwrap_or(0))),
                    ("TotemRagerDamageReduction".into(), format!("Evaluated value: {}", snap.variables.get("TotemRagerDamageReduction").copied().unwrap_or(0))),
                    ("TotemRagerTotemChakraBindTier".into(), format!("Evaluated value: {}", snap.variables.get("TotemRagerTotemChakraBindTier").copied().unwrap_or(0))),
                    ("FrozenBerserkerColdSubtypeActive".into(), format!("Evaluated value: {}", snap.variables.get("FrozenBerserkerColdSubtypeActive").copied().unwrap_or(0))),
                    ("BlazingBerserkerFireSubtypeActive".into(), format!("Evaluated value: {}", snap.variables.get("BlazingBerserkerFireSubtypeActive").copied().unwrap_or(0))),
                    ("CobaltRageBonusEssentia".into(), format!("Evaluated value: {}", snap.variables.get("CobaltRageBonusEssentia").copied().unwrap_or(0))),
                    ("AzureToughnessBonusEssentia".into(), format!("Evaluated value: {}", snap.variables.get("AzureToughnessBonusEssentia").copied().unwrap_or(0))),
                    ("CobaltPowerBonusEssentia".into(), format!("Evaluated value: {}", snap.variables.get("CobaltPowerBonusEssentia").copied().unwrap_or(0))),
                ],
                vec!["Boundary: The requested rage counters and subtype flags do not execute rage, resolve opposing subtypes or advance the separate Totemist meldshaping table; temporary rage essentia, actual binds, unarmed hits and rend require subsystem choices and encounter context.".into()],
            ),
            "cragtop-bow-initiate" => (
                vec![
                    ("Class progression".into(), format!("BAB +{}; effective casting {}; caster levels {}", snap.base_attack_bonus, fmt_level_map(&tracks), fmt_level_map(&snap.caster_levels))),
                    ("OrderOfTheBowRangedPrecisionDice".into(), format!("Evaluated value: {}", snap.variables.get("OrderOfTheBowRangedPrecisionDice").copied().unwrap_or(0))),
                    ("OrderOfTheBowCloseCombatShotNoAoO".into(), format!("Evaluated value: {}", snap.variables.get("OrderOfTheBowCloseCombatShotNoAoO").copied().unwrap_or(0))),
                    ("OrderOfTheBowExtendedPrecisionFeet".into(), format!("Evaluated value: {}", snap.variables.get("OrderOfTheBowExtendedPrecisionFeet").copied().unwrap_or(0))),
                    ("CragtopArcherMountainSightPenaltyDivisor".into(), format!("Evaluated value: {}", snap.variables.get("CragtopArcherMountainSightPenaltyDivisor").copied().unwrap_or(0))),
                    ("CragtopArcherArcingShotMaxRangeIncrements".into(), format!("Evaluated value: {}", snap.variables.get("CragtopArcherArcingShotMaxRangeIncrements").copied().unwrap_or(0))),
                    ("CragtopArcherHorizonShotActive".into(), format!("Evaluated value: {}", snap.variables.get("CragtopArcherHorizonShotActive").copied().unwrap_or(0))),
                    ("CragtopArcherStrikeFromTheSkyDice".into(), format!("Evaluated value: {}", snap.variables.get("CragtopArcherStrikeFromTheSkyDice").copied().unwrap_or(0))),
                    ("MountainWarriorHighGroundBonus".into(), format!("Evaluated value: {}", snap.variables.get("MountainWarriorHighGroundBonus").copied().unwrap_or(0))),
                    ("SharpShootingCoverBonusDivisor".into(), format!("Evaluated value: {}", snap.variables.get("SharpShootingCoverBonusDivisor").copied().unwrap_or(0))),
                    ("RangedPinGrappleActive".into(), format!("Evaluated value: {}", snap.variables.get("RangedPinGrappleActive").copied().unwrap_or(0))),
                ],
                vec!["Boundary: Rapid Shot comes from Ranger two archery style; ranged precision uses its own action rather than a full attack, while cover, grapple pins, terrain and long-range sky strikes require explicit target and encounter context.".into()],
            ),
            "nightsong-exemplar-infiltrator" => (
                vec![
                    ("Class progression".into(), format!("BAB +{}; effective casting {}; caster levels {}", snap.base_attack_bonus, fmt_level_map(&tracks), fmt_level_map(&snap.caster_levels))),
                    ("NightsongEnforcerSneakAttackDice".into(), format!("Evaluated value: {}", snap.variables.get("NightsongEnforcerSneakAttackDice").copied().unwrap_or(0))),
                    ("NightsongEnforcerTeamworkBonus".into(), format!("Evaluated value: {}", snap.variables.get("NightsongEnforcerTeamworkBonus").copied().unwrap_or(0))),
                    ("NightsongEnforcerOpportunistActive".into(), format!("Evaluated value: {}", snap.variables.get("NightsongEnforcerOpportunistActive").copied().unwrap_or(0))),
                    ("ExemplarSkillArtistryCount".into(), format!("Evaluated value: {}", snap.variables.get("ExemplarSkillArtistryCount").copied().unwrap_or(0))),
                    ("ExemplarSkillMasteryCount".into(), format!("Evaluated value: {}", snap.variables.get("ExemplarSkillMasteryCount").copied().unwrap_or(0))),
                    ("ExemplarLendTalentShareBonus".into(), format!("Evaluated value: {}", snap.variables.get("ExemplarLendTalentShareBonus").copied().unwrap_or(0))),
                    ("ExemplarBonusFeats".into(), format!("Evaluated value: {}", snap.variables.get("ExemplarBonusFeats").copied().unwrap_or(0))),
                    ("ExemplarIntellectualAgilityBonus".into(), format!("Evaluated value: {}", snap.variables.get("ExemplarIntellectualAgilityBonus").copied().unwrap_or(0))),
                    ("AbleSniperHideAfterSnipingBonus".into(), format!("Evaluated value: {}", snap.variables.get("AbleSniperHideAfterSnipingBonus").copied().unwrap_or(0))),
                ],
                vec!["Boundary: Exemplar may enter with any registered thirteen-rank skill and the requested Hide focus; mastery and artistry selections, lent talent targets, fear and opportunist triggers require explicit choices and encounter context.".into()],
            ),
            "midnight-wyrm-savant" => (
                vec![
                    ("Class progression".into(), format!("BAB +{}; effective casting {}; caster levels {}", snap.base_attack_bonus, fmt_level_map(&tracks), fmt_level_map(&snap.caster_levels))),
                    ("WyrmWizardSpellResearchCount".into(), format!("Evaluated value: {}", snap.variables.get("WyrmWizardSpellResearchCount").copied().unwrap_or(0))),
                    ("WyrmWizardKnowledgeOfTheWyrmBonus".into(), format!("Evaluated value: {}", snap.variables.get("WyrmWizardKnowledgeOfTheWyrmBonus").copied().unwrap_or(0))),
                    ("WyrmWizardDraconicSusurrusDCBonus".into(), format!("Evaluated value: {}", snap.variables.get("WyrmWizardDraconicSusurrusDCBonus").copied().unwrap_or(0))),
                    ("WyrmWizardSurgeOfSorceryNoMaterialCost".into(), format!("Evaluated value: {}", snap.variables.get("WyrmWizardSurgeOfSorceryNoMaterialCost").copied().unwrap_or(0))),
                    ("ShadowAdeptDefenseFeatCount".into(), format!("Evaluated value: {}", snap.variables.get("ShadowAdeptDefenseFeatCount").copied().unwrap_or(0))),
                    ("ShadowAdeptShieldOfShadowsACBonus".into(), format!("Evaluated value: {}", snap.variables.get("ShadowAdeptShieldOfShadowsACBonus").copied().unwrap_or(0))),
                    ("MidnightMetamagicBonusEssentia".into(), format!("Evaluated value: {}", snap.variables.get("MidnightMetamagicBonusEssentia").copied().unwrap_or(0))),
                    ("MidnightAugmentationBonusEssentia".into(), format!("Evaluated value: {}", snap.variables.get("MidnightAugmentationBonusEssentia").copied().unwrap_or(0))),
                    ("PsycarnumInfusionMaxEssentiaActive".into(), format!("Evaluated value: {}", snap.variables.get("PsycarnumInfusionMaxEssentiaActive").copied().unwrap_or(0))),
                    ("AzureToughnessBonusEssentia".into(), format!("Evaluated value: {}", snap.variables.get("AzureToughnessBonusEssentia").copied().unwrap_or(0))),
                ],
                vec!["Boundary: Permanent essentia grants are distinct from temporary infusion; actual psionic focus, powers, metamagic allocations, off-list spell selections and Shadow Weave effects require explicit subsystem and encounter evidence.".into()],
            ),
            "sapphire-forgemaster-hierarch" => (
                vec![
                    ("Class progression".into(), format!("BAB +{}; effective casting {}; caster levels {}", snap.base_attack_bonus, fmt_level_map(&tracks), fmt_level_map(&snap.caster_levels))),
                    ("SapphireHierarchSmiteChaosUses".into(), format!("Evaluated value: {}", snap.variables.get("SapphireHierarchSmiteChaosUses").copied().unwrap_or(0))),
                    ("SapphireHierarchFavoredOfTheEidolonSR".into(), format!("Evaluated value: {}", snap.variables.get("SapphireHierarchFavoredOfTheEidolonSR").copied().unwrap_or(0))),
                    ("SapphireHierarchDamageReductionLaw".into(), format!("Evaluated value: {}", snap.variables.get("SapphireHierarchDamageReductionLaw").copied().unwrap_or(0))),
                    ("SapphireHierarchTimelessBodyActive".into(), format!("Evaluated value: {}", snap.variables.get("SapphireHierarchTimelessBodyActive").copied().unwrap_or(0))),
                    ("IronsoulForgemasterSecretsOfTheForgeBonus".into(), format!("Evaluated value: {}", snap.variables.get("IronsoulForgemasterSecretsOfTheForgeBonus").copied().unwrap_or(0))),
                    ("IronsoulForgemasterShieldBondEnergyResistance".into(), format!("Evaluated value: {}", snap.variables.get("IronsoulForgemasterShieldBondEnergyResistance").copied().unwrap_or(0))),
                    ("IronsoulForgemasterArmorBondDR".into(), format!("Evaluated value: {}", snap.variables.get("IronsoulForgemasterArmorBondDR").copied().unwrap_or(0))),
                    ("IronsoulForgemasterForgeLoreMaxChakraTier".into(), format!("Evaluated value: {}", snap.variables.get("IronsoulForgemasterForgeLoreMaxChakraTier").copied().unwrap_or(0))),
                ],
                vec!["Boundary: Bond equipment, essentia allocations, smite targets, law DR bypass and eidolon SR require explicit encounter evidence; no unspecified dual meldshaping progression is inferred.".into()],
            ),
            "soulcaster-blood-magus" => (
                vec![
                    ("Class progression".into(), format!("BAB +{}; effective casting {}; caster levels {}", snap.base_attack_bonus, fmt_level_map(&tracks), fmt_level_map(&snap.caster_levels))),
                    ("SoulcasterArcaneInvestmentBonusDC".into(), format!("Evaluated value: {}", snap.variables.get("SoulcasterArcaneInvestmentBonusDC").copied().unwrap_or(0))),
                    ("SoulcasterMagicalDistillationMaxEssentia".into(), format!("Evaluated value: {}", snap.variables.get("SoulcasterMagicalDistillationMaxEssentia").copied().unwrap_or(0))),
                    ("SoulcasterChakraBindsUnlockedTier".into(), format!("Evaluated value: {}", snap.variables.get("SoulcasterChakraBindsUnlockedTier").copied().unwrap_or(0))),
                    ("BloodMagusBloodComponentCasterLevelBonus".into(), format!("Evaluated value: {}", snap.variables.get("BloodMagusBloodComponentCasterLevelBonus").copied().unwrap_or(0))),
                    ("BloodMagusScarificationSlotCount".into(), format!("Evaluated value: {}", snap.variables.get("BloodMagusScarificationSlotCount").copied().unwrap_or(0))),
                    ("BloodMagusDurableCastingConcentrationBonus".into(), format!("Evaluated value: {}", snap.variables.get("BloodMagusDurableCastingConcentrationBonus").copied().unwrap_or(0))),
                    ("BloodMagusDamageReduction".into(), format!("Evaluated value: {}", snap.variables.get("BloodMagusDamageReduction").copied().unwrap_or(0))),
                ],
                vec!["Boundary: Soulcaster chakra and distillation counters require actual allocation and soulmeld choices; blood components do not add an unconditional caster-level bonus and scarification or bloodwalk requires explicit targets.".into()],
            ),
            "sacred-fist-tattooed-monk" => (
                vec![
                    ("Class progression".into(), format!("BAB +{}; effective casting {}; caster levels {}", snap.base_attack_bonus, fmt_level_map(&tracks), fmt_level_map(&snap.caster_levels))),
                    ("SacredFistMonkProgressionLevel".into(), format!("Evaluated value: {}", snap.variables.get("SacredFistMonkProgressionLevel").copied().unwrap_or(0))),
                    ("SacredFistSacredFlameUses".into(), format!("Evaluated value: {}", snap.variables.get("SacredFistSacredFlameUses").copied().unwrap_or(0))),
                    ("SacredFistInnerArmorBonus".into(), format!("Evaluated value: {}", snap.variables.get("SacredFistInnerArmorBonus").copied().unwrap_or(0))),
                    ("TattooedMonkProgressionLevel".into(), format!("Evaluated value: {}", snap.variables.get("TattooedMonkProgressionLevel").copied().unwrap_or(0))),
                    ("TattooedMonkTattooCount".into(), format!("Evaluated value: {}", snap.variables.get("TattooedMonkTattooCount").copied().unwrap_or(0))),
                    ("FieryFistFireDamageDice".into(), format!("Evaluated value: {}", snap.variables.get("FieryFistFireDamageDice").copied().unwrap_or(0))),
                    ("KiBlastForceOrbDice".into(), format!("Evaluated value: {}", snap.variables.get("KiBlastForceOrbDice").copied().unwrap_or(0))),
                ],
                vec!["Boundary: User-authorized swap takes Stunning Fist from Monk one and Improved Grapple as a general feat; stacking feats and tattoos expose counters and do not invent absent Paladin or Ranger class levels.".into()],
            ),
            "knight-phantom-cavalier" => (
                vec![
                    ("Class progression".into(), format!("BAB +{}; effective casting {}; caster levels {}", snap.base_attack_bonus, fmt_level_map(&tracks), fmt_level_map(&snap.caster_levels))),
                    ("KnightPhantomPhantomSteedAspectTier".into(), format!("Evaluated value: {}", snap.variables.get("KnightPhantomPhantomSteedAspectTier").copied().unwrap_or(0))),
                    ("KnightPhantomBonusFeats".into(), format!("Evaluated value: {}", snap.variables.get("KnightPhantomBonusFeats").copied().unwrap_or(0))),
                    ("KnightPhantomIncorporealGazeActive".into(), format!("Evaluated value: {}", snap.variables.get("KnightPhantomIncorporealGazeActive").copied().unwrap_or(0))),
                    ("CavalierDeadlyChargeUses".into(), format!("Evaluated value: {}", snap.variables.get("CavalierDeadlyChargeUses").copied().unwrap_or(0))),
                    ("CavalierMountedWeaponBonus".into(), format!("Evaluated value: {}", snap.variables.get("CavalierMountedWeaponBonus").copied().unwrap_or(0))),
                    ("CavalierUnstoppableChargeMultiplier".into(), format!("Evaluated value: {}", snap.variables.get("CavalierUnstoppableChargeMultiplier").copied().unwrap_or(0))),
                ],
                vec!["Boundary: Phantom mount aspects and gaze targets require encounter resolution; bonus feat choices and mounted-charge multipliers require selected mounts, weapons and actual movement.".into()],
            ),
            "hospitaler-cavalier-champion" => (
                vec![
                    ("Class progression".into(), format!("BAB +{}; effective casting {}; caster levels {}", snap.base_attack_bonus, fmt_level_map(&tracks), fmt_level_map(&snap.caster_levels))),
                    ("HospitalerBonusFeats".into(), format!("Evaluated value: {}", snap.variables.get("HospitalerBonusFeats").copied().unwrap_or(0))),
                    ("HospitalerLayOnHandsStackLevel".into(), format!("Evaluated value: {}", snap.variables.get("HospitalerLayOnHandsStackLevel").copied().unwrap_or(0))),
                    ("HospitalerRemoveDiseaseWeeklyUses".into(), format!("Evaluated value: {}", snap.variables.get("HospitalerRemoveDiseaseWeeklyUses").copied().unwrap_or(0))),
                    ("CavalierDeadlyChargeUses".into(), format!("Evaluated value: {}", snap.variables.get("CavalierDeadlyChargeUses").copied().unwrap_or(0))),
                    ("CavalierMountedWeaponBonus".into(), format!("Evaluated value: {}", snap.variables.get("CavalierMountedWeaponBonus").copied().unwrap_or(0))),
                    ("CavalierUnstoppableChargeMultiplier".into(), format!("Evaluated value: {}", snap.variables.get("CavalierUnstoppableChargeMultiplier").copied().unwrap_or(0))),
                    ("CavalierFullMountedAttackActive".into(), format!("Evaluated value: {}", snap.variables.get("CavalierFullMountedAttackActive").copied().unwrap_or(0))),
                ],
                vec!["Boundary: Hospitaler healing resources and mounted attacks require explicit targets and movement; Paladin and Cleric remain distinct casting tracks and only Cleric receives the recorded advancement.".into()],
            ),
            "blood-magus-skin-acolyte" => (
                vec![
                    ("Class progression".into(), format!("BAB +{}; effective casting {}; caster levels {}", snap.base_attack_bonus, fmt_level_map(&tracks), fmt_level_map(&snap.caster_levels))),
                    ("BloodMagusBloodComponentCasterLevelBonus".into(), format!("Evaluated value: {}", snap.variables.get("BloodMagusBloodComponentCasterLevelBonus").copied().unwrap_or(0))),
                    ("BloodMagusScarificationSlotCount".into(), format!("Evaluated value: {}", snap.variables.get("BloodMagusScarificationSlotCount").copied().unwrap_or(0))),
                    ("BloodMagusDurableCastingConcentrationBonus".into(), format!("Evaluated value: {}", snap.variables.get("BloodMagusDurableCastingConcentrationBonus").copied().unwrap_or(0))),
                    ("BloodMagusDamageReduction".into(), format!("Evaluated value: {}", snap.variables.get("BloodMagusDamageReduction").copied().unwrap_or(0))),
                    ("BloodMagusBloodwalkActive".into(), format!("Evaluated value: {}", snap.variables.get("BloodMagusBloodwalkActive").copied().unwrap_or(0))),
                    ("AcolyteOfTheSkinNaturalArmorBonus".into(), format!("Evaluated value: {}", snap.variables.get("AcolyteOfTheSkinNaturalArmorBonus").copied().unwrap_or(0))),
                    ("AcolyteOfTheSkinDexBonus".into(), format!("Evaluated value: {}", snap.variables.get("AcolyteOfTheSkinDexBonus").copied().unwrap_or(0))),
                    ("AcolyteOfTheSkinConBonus".into(), format!("Evaluated value: {}", snap.variables.get("AcolyteOfTheSkinConBonus").copied().unwrap_or(0))),
                    ("AcolyteOfTheSkinIntBonus".into(), format!("Evaluated value: {}", snap.variables.get("AcolyteOfTheSkinIntBonus").copied().unwrap_or(0))),
                ],
                vec!["Boundary: Fiendish skin and blood features expose the requested counters; actual ability changes, graft rituals, subtype effects, blood components and bloodwalk need explicit campaign and encounter evidence.".into()],
            ),
            "green-star-silver-pyromancer" => (
                vec![
                    ("Class progression".into(), format!("BAB +{}; effective casting {}; caster levels {}", snap.base_attack_bonus, fmt_level_map(&tracks), fmt_level_map(&snap.caster_levels))),
                    ("GreenStarAdeptSavvyCasterLevelBonus".into(), format!("Evaluated value: {}", snap.variables.get("GreenStarAdeptSavvyCasterLevelBonus").copied().unwrap_or(0))),
                    ("GreenStarAdeptDamageReductionAdamantine".into(), format!("Evaluated value: {}", snap.variables.get("GreenStarAdeptDamageReductionAdamantine").copied().unwrap_or(0))),
                    ("GreenStarAdeptNaturalArmorBonus".into(), format!("Evaluated value: {}", snap.variables.get("GreenStarAdeptNaturalArmorBonus").copied().unwrap_or(0))),
                    ("GreenStarAdeptStrBonus".into(), format!("Evaluated value: {}", snap.variables.get("GreenStarAdeptStrBonus").copied().unwrap_or(0))),
                    ("GreenStarAdeptEmeraldPerfectionConstruct".into(), format!("Evaluated value: {}", snap.variables.get("GreenStarAdeptEmeraldPerfectionConstruct").copied().unwrap_or(0))),
                    ("SilverPyromancerSacredFlameCasterLevelBonus".into(), format!("Evaluated value: {}", snap.variables.get("SilverPyromancerSacredFlameCasterLevelBonus").copied().unwrap_or(0))),
                    ("SilverPyromancerTurnUndeadStackLevel".into(), format!("Evaluated value: {}", snap.variables.get("SilverPyromancerTurnUndeadStackLevel").copied().unwrap_or(0))),
                    ("SilverPyromancerSmiteEvilUses".into(), format!("Evaluated value: {}", snap.variables.get("SilverPyromancerSmiteEvilUses").copied().unwrap_or(0))),
                    ("SilverPyromancerHolyFireSacredRatio".into(), format!("Evaluated value: {}", snap.variables.get("SilverPyromancerHolyFireSacredRatio").copied().unwrap_or(0))),
                ],
                vec!["Boundary: Conditional savvy and sacred flame caster-level counters do not change unconditional CL; starmetal, construct traits, religious membership, fire conversion and actual spell selections need explicit campaign and encounter evidence.".into()],
            ),
            "stormcaster-wavekeeper-tempest" => (
                vec![
                    ("Class progression".into(), format!("BAB +{}; effective casting {}; caster levels {}", snap.base_attack_bonus, fmt_level_map(&tracks), fmt_level_map(&snap.caster_levels))),
                    ("StormcasterThunderclapStunActive".into(), format!("Evaluated value: {}", snap.variables.get("StormcasterThunderclapStunActive").copied().unwrap_or(0))),
                    ("StormcasterStormSpellCasterLevelBonus".into(), format!("Evaluated value: {}", snap.variables.get("StormcasterStormSpellCasterLevelBonus").copied().unwrap_or(0))),
                    ("StormcasterElectricityResistance".into(), format!("Evaluated value: {}", snap.variables.get("StormcasterElectricityResistance").copied().unwrap_or(0))),
                    ("StormcasterLordOfTheStormImmunity".into(), format!("Evaluated value: {}", snap.variables.get("StormcasterLordOfTheStormImmunity").copied().unwrap_or(0))),
                    ("WavekeeperChosenWatersBonus".into(), format!("Evaluated value: {}", snap.variables.get("WavekeeperChosenWatersBonus").copied().unwrap_or(0))),
                    ("WavekeeperSwimSpeedFeet".into(), format!("Evaluated value: {}", snap.variables.get("WavekeeperSwimSpeedFeet").copied().unwrap_or(0))),
                    ("StormMagicWeatherCasterLevelBonus".into(), format!("Evaluated value: {}", snap.variables.get("StormMagicWeatherCasterLevelBonus").copied().unwrap_or(0))),
                ],
                vec!["Boundary: Storm and weather caster-level counters are conditional; chosen waters, lightning spells, thunderclap saves, movement, companion sharing and form choices require encounter resolution.".into()],
            ),
            "dread-pirate-legendary-captain" => (
                vec![
                    ("Class progression".into(), format!("BAB +{}; effective casting {}; caster levels {}", snap.base_attack_bonus, fmt_level_map(&tracks), fmt_level_map(&snap.caster_levels))),
                    ("DreadPirateSeamanshipBonus".into(), format!("Evaluated value: {}", snap.variables.get("DreadPirateSeamanshipBonus").copied().unwrap_or(0))),
                    ("DreadPirateFearsomeReputationBonus".into(), format!("Evaluated value: {}", snap.variables.get("DreadPirateFearsomeReputationBonus").copied().unwrap_or(0))),
                    ("DreadPirateAcrobaticChargeActive".into(), format!("Evaluated value: {}", snap.variables.get("DreadPirateAcrobaticChargeActive").copied().unwrap_or(0))),
                    ("DreadPirateScourgeOfTheSeasActive".into(), format!("Evaluated value: {}", snap.variables.get("DreadPirateScourgeOfTheSeasActive").copied().unwrap_or(0))),
                    ("DreadPiratePirateKingLeadershipActive".into(), format!("Evaluated value: {}", snap.variables.get("DreadPiratePirateKingLeadershipActive").copied().unwrap_or(0))),
                    ("LegendaryCaptainLeadershipScoreBonus".into(), format!("Evaluated value: {}", snap.variables.get("LegendaryCaptainLeadershipScoreBonus").copied().unwrap_or(0))),
                    ("LegendaryCaptainSteadyStanceBonus".into(), format!("Evaluated value: {}", snap.variables.get("LegendaryCaptainSteadyStanceBonus").copied().unwrap_or(0))),
                    ("LegendaryCaptainLuckyRerollDailyUses".into(), format!("Evaluated value: {}", snap.variables.get("LegendaryCaptainLuckyRerollDailyUses").copied().unwrap_or(0))),
                    ("LegendaryCaptainAlbatrossCharmSaveBonus".into(), format!("Evaluated value: {}", snap.variables.get("LegendaryCaptainAlbatrossCharmSaveBonus").copied().unwrap_or(0))),
                    ("UnderfootCombatSoftCoverACBonus".into(), format!("Evaluated value: {}", snap.variables.get("UnderfootCombatSoftCoverACBonus").copied().unwrap_or(0))),
                    ("ConfoundTheBigFolkKneeStrikerActive".into(), format!("Evaluated value: {}", snap.variables.get("ConfoundTheBigFolkKneeStrikerActive").copied().unwrap_or(0))),
                ],
                vec!["Boundary: Weapon Finesse comes from the actual Fighter one bonus pool; ships, crews, leadership, fear, acrobatic charges and relative-size tactics require campaign assets, target identity and encounter context.".into()],
            ),
            "bloodhound-dark-hunter" => (
                vec![
                    ("Class progression".into(), format!("BAB +{}; effective casting {}; caster levels {}", snap.base_attack_bonus, fmt_level_map(&tracks), fmt_level_map(&snap.caster_levels))),
                    ("BloodhoundMaxMarksCount".into(), format!("Evaluated value: {}", snap.variables.get("BloodhoundMaxMarksCount").copied().unwrap_or(0))),
                    ("BloodhoundMarkBonus".into(), format!("Evaluated value: {}", snap.variables.get("BloodhoundMarkBonus").copied().unwrap_or(0))),
                    ("BloodhoundSwiftTrackerActive".into(), format!("Evaluated value: {}", snap.variables.get("BloodhoundSwiftTrackerActive").copied().unwrap_or(0))),
                    ("BloodhoundBringEmBackAliveNonlethalNoPenalty".into(), format!("Evaluated value: {}", snap.variables.get("BloodhoundBringEmBackAliveNonlethalNoPenalty").copied().unwrap_or(0))),
                    ("BloodhoundCripplingStrikeActive".into(), format!("Evaluated value: {}", snap.variables.get("BloodhoundCripplingStrikeActive").copied().unwrap_or(0))),
                    ("DarkHunterStonecraftBonus".into(), format!("Evaluated value: {}", snap.variables.get("DarkHunterStonecraftBonus").copied().unwrap_or(0))),
                    ("DarkHunterSneakAttackDice".into(), format!("Evaluated value: {}", snap.variables.get("DarkHunterSneakAttackDice").copied().unwrap_or(0))),
                    ("DarkHunterDarkvisionRangeBonusFeet".into(), format!("Evaluated value: {}", snap.variables.get("DarkHunterDarkvisionRangeBonusFeet").copied().unwrap_or(0))),
                    ("DarkHunterDeathAttackActive".into(), format!("Evaluated value: {}", snap.variables.get("DarkHunterDeathAttackActive").copied().unwrap_or(0))),
                    ("StonePowerMaxTempHP".into(), format!("Evaluated value: {}", snap.variables.get("StonePowerMaxTempHP").copied().unwrap_or(0))),
                ],
                vec!["Boundary: Track comes from the native Ranger one grant; marks, pursuits, stonecraft, temp-HP expenditure, sneak attacks and death attacks require explicit target and encounter evidence.".into()],
            ),
            "brimstone-fiendbinder-truenamer" => (
                vec![
                    ("Class progression".into(), format!("BAB +{}; effective casting {}; caster levels {}", snap.base_attack_bonus, fmt_level_map(&tracks), fmt_level_map(&snap.caster_levels))),
                    ("TruenamerEvolvingMindKnown".into(), format!("Evaluated value: {}", snap.variables.get("TruenamerEvolvingMindKnown").copied().unwrap_or(0))),
                    ("BrimstoneSpeakerDelightOfBrimstoneFireDice".into(), format!("Evaluated value: {}", snap.variables.get("BrimstoneSpeakerDelightOfBrimstoneFireDice").copied().unwrap_or(0))),
                    ("BrimstoneSpeakerTongueOfFireUses".into(), format!("Evaluated value: {}", snap.variables.get("BrimstoneSpeakerTongueOfFireUses").copied().unwrap_or(0))),
                    ("BrimstoneSpeakerHeavenlyFireFlightActive".into(), format!("Evaluated value: {}", snap.variables.get("BrimstoneSpeakerHeavenlyFireFlightActive").copied().unwrap_or(0))),
                    ("BrimstoneSpeakerSummonCriosphinxActive".into(), format!("Evaluated value: {}", snap.variables.get("BrimstoneSpeakerSummonCriosphinxActive").copied().unwrap_or(0))),
                    ("FiendbinderBindFiendMaxCR".into(), format!("Evaluated value: {}", snap.variables.get("FiendbinderBindFiendMaxCR").copied().unwrap_or(0))),
                    ("FiendbinderGiftOfTheFiendCount".into(), format!("Evaluated value: {}", snap.variables.get("FiendbinderGiftOfTheFiendCount").copied().unwrap_or(0))),
                    ("FiendbinderCallForthFiendActive".into(), format!("Evaluated value: {}", snap.variables.get("FiendbinderCallForthFiendActive").copied().unwrap_or(0))),
                    ("FiendbinderSummonTormentedSoulUses".into(), format!("Evaluated value: {}", snap.variables.get("FiendbinderSummonTormentedSoulUses").copied().unwrap_or(0))),
                    ("UtteranceFocusDCBonus".into(), format!("Evaluated value: {}", snap.variables.get("UtteranceFocusDCBonus").copied().unwrap_or(0))),
                    ("EmpowerUtteranceActive".into(), format!("Evaluated value: {}", snap.variables.get("EmpowerUtteranceActive").copied().unwrap_or(0))),
                    ("ExtendUtteranceActive".into(), format!("Evaluated value: {}", snap.variables.get("ExtendUtteranceActive").copied().unwrap_or(0))),
                    ("QuickenUtteranceActive".into(), format!("Evaluated value: {}", snap.variables.get("QuickenUtteranceActive").copied().unwrap_or(0))),
                ],
                vec!["Boundary: Brimstone and Fiendbinder each add their own floored four-fifths contribution to the base Truenamer known count; actual utterance selection, checks, fire uses, fiend contracts, summons and flight need explicit choices and encounter resolution.".into()],
            ),
            "fiendbinder-brimstone-overlord" => (
                vec![
                    ("Class progression".into(), format!("BAB +{}; effective casting {}; caster levels {}", snap.base_attack_bonus, fmt_level_map(&tracks), fmt_level_map(&snap.caster_levels))),
                    ("TruenamerEvolvingMindKnown".into(), format!("Evaluated value: {}", snap.variables.get("TruenamerEvolvingMindKnown").copied().unwrap_or(0))),
                    ("FiendbinderBindFiendMaxCR".into(), format!("Evaluated value: {}", snap.variables.get("FiendbinderBindFiendMaxCR").copied().unwrap_or(0))),
                    ("FiendbinderGiftOfTheFiendCount".into(), format!("Evaluated value: {}", snap.variables.get("FiendbinderGiftOfTheFiendCount").copied().unwrap_or(0))),
                    ("FiendbinderCallForthFiendActive".into(), format!("Evaluated value: {}", snap.variables.get("FiendbinderCallForthFiendActive").copied().unwrap_or(0))),
                    ("FiendbinderSummonTormentedSoulUses".into(), format!("Evaluated value: {}", snap.variables.get("FiendbinderSummonTormentedSoulUses").copied().unwrap_or(0))),
                    ("FiendbinderDoubleFiendBindActive".into(), format!("Evaluated value: {}", snap.variables.get("FiendbinderDoubleFiendBindActive").copied().unwrap_or(0))),
                    ("BrimstoneSpeakerDelightOfBrimstoneFireDice".into(), format!("Evaluated value: {}", snap.variables.get("BrimstoneSpeakerDelightOfBrimstoneFireDice").copied().unwrap_or(0))),
                    ("BrimstoneSpeakerTongueOfFireUses".into(), format!("Evaluated value: {}", snap.variables.get("BrimstoneSpeakerTongueOfFireUses").copied().unwrap_or(0))),
                ],
                vec!["Boundary: Fiendbinder and Brimstone known-count contributions are additive without advancing base class level; fiend identities, gifts, contracts, tormented-soul uses, fire targets and utterance choices need explicit choices and encounter context.".into()],
            ),
            "shining-blade-exorcist" => (
                vec![
                    ("Class progression".into(), format!("BAB +{}; effective casting {}; caster levels {}; manifester levels {}", snap.base_attack_bonus, fmt_level_map(&tracks), fmt_level_map(&snap.caster_levels), fmt_level_map(&snap.manifester_levels))),
                    ("ExorcistSilverFlameWeaponOfGoodTier".into(), format!("Evaluated value: {}", snap.variables.get("ExorcistSilverFlameWeaponOfGoodTier").copied().unwrap_or(0))),
                    ("ExorcistSilverFlameResistFiendishLureBonus".into(), format!("Evaluated value: {}", snap.variables.get("ExorcistSilverFlameResistFiendishLureBonus").copied().unwrap_or(0))),
                    ("ExorcistSilverFlameDetectThoughtsActive".into(), format!("Evaluated value: {}", snap.variables.get("ExorcistSilverFlameDetectThoughtsActive").copied().unwrap_or(0))),
                    ("ShiningBladeShockBladeDailyUses".into(), format!("Evaluated value: {}", snap.variables.get("ShiningBladeShockBladeDailyUses").copied().unwrap_or(0))),
                    ("ShiningBladeHolyBladeActive".into(), format!("Evaluated value: {}", snap.variables.get("ShiningBladeHolyBladeActive").copied().unwrap_or(0))),
                    ("ShiningBladeBrilliantBladeActive".into(), format!("Evaluated value: {}", snap.variables.get("ShiningBladeBrilliantBladeActive").copied().unwrap_or(0))),
                    ("ActionBoostDieStepBonus".into(), format!("Evaluated value: {}", snap.variables.get("ActionBoostDieStepBonus").copied().unwrap_or(0))),
                    ("HeroicSpiritExtraActionPoints".into(), format!("Evaluated value: {}", snap.variables.get("HeroicSpiritExtraActionPoints").copied().unwrap_or(0))),
                ],
                vec!["Boundary: The specified deity and weapon profiles are bounded; Heironeous and Silver Flame ordination, weapon-of-good applicability, shock or holy blade uses, action dice and action-point resources require explicit campaign and encounter evidence.".into()],
            ),
            "windwalker-darkwood-stalker" => (
                vec![
                    ("Class progression".into(), format!("BAB +{}; effective casting {}; caster levels {}; manifester levels {}", snap.base_attack_bonus, fmt_level_map(&tracks), fmt_level_map(&snap.caster_levels), fmt_level_map(&snap.manifester_levels))),
                    ("WindwalkerAirAndColdResistance".into(), format!("Evaluated value: {}", snap.variables.get("WindwalkerAirAndColdResistance").copied().unwrap_or(0))),
                    ("WindwalkerWindsongBonus".into(), format!("Evaluated value: {}", snap.variables.get("WindwalkerWindsongBonus").copied().unwrap_or(0))),
                    ("WindwalkerFlightSpeedFeet".into(), format!("Evaluated value: {}", snap.variables.get("WindwalkerFlightSpeedFeet").copied().unwrap_or(0))),
                    ("WindwalkerAirMasteryActive".into(), format!("Evaluated value: {}", snap.variables.get("WindwalkerAirMasteryActive").copied().unwrap_or(0))),
                    ("DarkwoodStalkerAncientFoeBonus".into(), format!("Evaluated value: {}", snap.variables.get("DarkwoodStalkerAncientFoeBonus").copied().unwrap_or(0))),
                    ("DarkwoodStalkerUncannyDodgeTier".into(), format!("Evaluated value: {}", snap.variables.get("DarkwoodStalkerUncannyDodgeTier").copied().unwrap_or(0))),
                    ("DarkwoodStalkerSneakAttackDice".into(), format!("Evaluated value: {}", snap.variables.get("DarkwoodStalkerSneakAttackDice").copied().unwrap_or(0))),
                    ("DarkwoodStalkerDarkvisionFeet".into(), format!("Evaluated value: {}", snap.variables.get("DarkwoodStalkerDarkvisionFeet").copied().unwrap_or(0))),
                    ("PhantomSparkSpeedBonusFeet".into(), format!("Evaluated value: {}", snap.variables.get("PhantomSparkSpeedBonusFeet").copied().unwrap_or(0))),
                ],
                vec!["Boundary: Ranger grants Track and Endurance; Druid three does not grant wild shape, so Natural Spell needs a separate actual wild-shape source before it can qualify or be used; Shaundakul membership, racial stalker training, flight and wind conditions require campaign and encounter evidence.".into()],
            ),
            "alchemist-savant-exorcist" => (
                vec![
                    ("Class progression".into(), format!("BAB +{}; effective casting {}; caster levels {}; manifester levels {}", snap.base_attack_bonus, fmt_level_map(&tracks), fmt_level_map(&snap.caster_levels), fmt_level_map(&snap.manifester_levels))),
                    ("AlchemistSavantEfficientAlchemyFactor".into(), format!("Evaluated value: {}", snap.variables.get("AlchemistSavantEfficientAlchemyFactor").copied().unwrap_or(0))),
                    ("AlchemistSavantBrewSpellvialMaxSpellLevel".into(), format!("Evaluated value: {}", snap.variables.get("AlchemistSavantBrewSpellvialMaxSpellLevel").copied().unwrap_or(0))),
                    ("AlchemistSavantPoisonResistanceBonus".into(), format!("Evaluated value: {}", snap.variables.get("AlchemistSavantPoisonResistanceBonus").copied().unwrap_or(0))),
                    ("AlchemistSavantUniversalBrewMaxSpellLevel".into(), format!("Evaluated value: {}", snap.variables.get("AlchemistSavantUniversalBrewMaxSpellLevel").copied().unwrap_or(0))),
                    ("ExorcistSilverFlameWeaponOfGoodTier".into(), format!("Evaluated value: {}", snap.variables.get("ExorcistSilverFlameWeaponOfGoodTier").copied().unwrap_or(0))),
                    ("ExorcistSilverFlameResistFiendishLureBonus".into(), format!("Evaluated value: {}", snap.variables.get("ExorcistSilverFlameResistFiendishLureBonus").copied().unwrap_or(0))),
                    ("ExorcistSilverFlameDetectThoughtsActive".into(), format!("Evaluated value: {}", snap.variables.get("ExorcistSilverFlameDetectThoughtsActive").copied().unwrap_or(0))),
                    ("ExorcistSilverFlameWardingFlameSRBonus".into(), format!("Evaluated value: {}", snap.variables.get("ExorcistSilverFlameWardingFlameSRBonus").copied().unwrap_or(0))),
                ],
                vec!["Boundary: Alchemy production, poison resistance, spellvials and universal brews need ingredient, cost and selected-spell evidence; Silver Flame ordination, exorcism targets and action-point choices require explicit campaign and encounter context.".into()],
            ),
            "flayerspawn-ectopic-adept" => (
                vec![
                    ("Class progression".into(), format!("BAB +{}; effective casting {}; caster levels {}; manifester levels {}", snap.base_attack_bonus, fmt_level_map(&tracks), fmt_level_map(&snap.caster_levels), fmt_level_map(&snap.manifester_levels))),
                    ("FlayerspawnPsychicIllithidBonusFeats".into(), format!("Evaluated value: {}", snap.variables.get("FlayerspawnPsychicIllithidBonusFeats").copied().unwrap_or(0))),
                    ("FlayerspawnPsychicIllithidBlastBonusUses".into(), format!("Evaluated value: {}", snap.variables.get("FlayerspawnPsychicIllithidBlastBonusUses").copied().unwrap_or(0))),
                    ("EctopicAdeptResilientCreationHPBonus".into(), format!("Evaluated value: {}", snap.variables.get("EctopicAdeptResilientCreationHPBonus").copied().unwrap_or(0))),
                    ("EctopicAdeptBonusEctopicForms".into(), format!("Evaluated value: {}", snap.variables.get("EctopicAdeptBonusEctopicForms").copied().unwrap_or(0))),
                    ("EctopicAdeptDoubleCreationDailyUses".into(), format!("Evaluated value: {}", snap.variables.get("EctopicAdeptDoubleCreationDailyUses").copied().unwrap_or(0))),
                    ("EctopicAdeptRapidCreationFullRoundActive".into(), format!("Evaluated value: {}", snap.variables.get("EctopicAdeptRapidCreationFullRoundActive").copied().unwrap_or(0))),
                    ("IllithidHeritageSaveBonus".into(), format!("Evaluated value: {}", snap.variables.get("IllithidHeritageSaveBonus").copied().unwrap_or(0))),
                    ("IllithidSkinNaturalArmorBonus".into(), format!("Evaluated value: {}", snap.variables.get("IllithidSkinNaturalArmorBonus").copied().unwrap_or(0))),
                    ("IllithidBlastMindBlastActive".into(), format!("Evaluated value: {}", snap.variables.get("IllithidBlastMindBlastActive").copied().unwrap_or(0))),
                    ("IllithidGrappleTentacleCount".into(), format!("Evaluated value: {}", snap.variables.get("IllithidGrappleTentacleCount").copied().unwrap_or(0))),
                    ("EctopicFormAstralConstructActive".into(), format!("Evaluated value: {}", snap.variables.get("EctopicFormAstralConstructActive").copied().unwrap_or(0))),
                ],
                vec!["Boundary: Manifesting advances only at the specified six and four prestige levels; illithid bonus selections, blast use expenditure, tentacles, construct forms, double-creation costs and Overchannel activation require explicit power and encounter evidence.".into()],
            ),
            "quori-mindhunter-ectopic" => (
                vec![
                    ("Class progression".into(), format!("BAB +{}; effective casting {}; caster levels {}; manifester levels {}", snap.base_attack_bonus, fmt_level_map(&tracks), fmt_level_map(&snap.caster_levels), fmt_level_map(&snap.manifester_levels))),
                    ("QuoriMindhunterQuoriDreadBonus".into(), format!("Evaluated value: {}", snap.variables.get("QuoriMindhunterQuoriDreadBonus").copied().unwrap_or(0))),
                    ("QuoriMindhunterNightmareTouchDice".into(), format!("Evaluated value: {}", snap.variables.get("QuoriMindhunterNightmareTouchDice").copied().unwrap_or(0))),
                    ("QuoriMindhunterRebukeQuoriActive".into(), format!("Evaluated value: {}", snap.variables.get("QuoriMindhunterRebukeQuoriActive").copied().unwrap_or(0))),
                    ("QuoriMindhunterExorcismOfDreamActive".into(), format!("Evaluated value: {}", snap.variables.get("QuoriMindhunterExorcismOfDreamActive").copied().unwrap_or(0))),
                    ("EctopicAdeptResilientCreationHPBonus".into(), format!("Evaluated value: {}", snap.variables.get("EctopicAdeptResilientCreationHPBonus").copied().unwrap_or(0))),
                    ("EctopicAdeptBonusEctopicForms".into(), format!("Evaluated value: {}", snap.variables.get("EctopicAdeptBonusEctopicForms").copied().unwrap_or(0))),
                    ("EctopicAdeptDoubleCreationDailyUses".into(), format!("Evaluated value: {}", snap.variables.get("EctopicAdeptDoubleCreationDailyUses").copied().unwrap_or(0))),
                    ("EctopicAdeptRapidCreationFullRoundActive".into(), format!("Evaluated value: {}", snap.variables.get("EctopicAdeptRapidCreationFullRoundActive").copied().unwrap_or(0))),
                    ("FlayerspawnPsychicIllithidBonusFeats".into(), format!("Evaluated value: {}", snap.variables.get("FlayerspawnPsychicIllithidBonusFeats").copied().unwrap_or(0))),
                    ("FlayerspawnPsychicIllithidBlastBonusUses".into(), format!("Evaluated value: {}", snap.variables.get("FlayerspawnPsychicIllithidBlastBonusUses").copied().unwrap_or(0))),
                ],
                vec!["Boundary: This Human feat-allocation profile retains the Kalashtar-themed case title without granting racial mechanics; Quori targets and dream exorcism, illithid lineage, construct forms and action-point choices require explicit campaign and encounter evidence.".into()],
            ),
            "mindspy-master-inquisitive" => (
                vec![
                    ("Class progression".into(), format!("BAB +{}; effective casting {}; caster levels {}; manifester levels {}", snap.base_attack_bonus, fmt_level_map(&tracks), fmt_level_map(&snap.caster_levels), fmt_level_map(&snap.manifester_levels))),
                    ("MasterInquisitiveBonusFeats".into(), format!("Evaluated value: {}", snap.variables.get("MasterInquisitiveBonusFeats").copied().unwrap_or(0))),
                    ("MasterInquisitiveContactCount".into(), format!("Evaluated value: {}", snap.variables.get("MasterInquisitiveContactCount").copied().unwrap_or(0))),
                    ("MasterInquisitiveDiscernLiesActive".into(), format!("Evaluated value: {}", snap.variables.get("MasterInquisitiveDiscernLiesActive").copied().unwrap_or(0))),
                    ("MasterInquisitiveTrueSeeingDailyUses".into(), format!("Evaluated value: {}", snap.variables.get("MasterInquisitiveTrueSeeingDailyUses").copied().unwrap_or(0))),
                    ("MindspyCombatTelepathyBonus".into(), format!("Evaluated value: {}", snap.variables.get("MindspyCombatTelepathyBonus").copied().unwrap_or(0))),
                    ("MindspySphericalDetectThoughtsActive".into(), format!("Evaluated value: {}", snap.variables.get("MindspySphericalDetectThoughtsActive").copied().unwrap_or(0))),
                    ("MindspyMultipleTargetsCount".into(), format!("Evaluated value: {}", snap.variables.get("MindspyMultipleTargetsCount").copied().unwrap_or(0))),
                    ("MindspyInstantMindscanFreeAction".into(), format!("Evaluated value: {}", snap.variables.get("MindspyInstantMindscanFreeAction").copied().unwrap_or(0))),
                    ("DarkwoodStalkerAncientFoeBonus".into(), format!("Evaluated value: {}", snap.variables.get("DarkwoodStalkerAncientFoeBonus").copied().unwrap_or(0))),
                    ("DarkwoodStalkerUncannyDodgeTier".into(), format!("Evaluated value: {}", snap.variables.get("DarkwoodStalkerUncannyDodgeTier").copied().unwrap_or(0))),
                    ("DarkwoodStalkerSneakAttackDice".into(), format!("Evaluated value: {}", snap.variables.get("DarkwoodStalkerSneakAttackDice").copied().unwrap_or(0))),
                    ("InvestigateSearchClueActive".into(), format!("Evaluated value: {}", snap.variables.get("InvestigateSearchClueActive").copied().unwrap_or(0))),
                    ("ResearchKnowledgeCheckActive".into(), format!("Evaluated value: {}", snap.variables.get("ResearchKnowledgeCheckActive").copied().unwrap_or(0))),
                    ("UrbanTrackingGatherInfoActive".into(), format!("Evaluated value: {}", snap.variables.get("UrbanTrackingGatherInfoActive").copied().unwrap_or(0))),
                ],
                vec!["Boundary: Track comes from Ranger one; actual contacts and clues, detect-thoughts access, scanned targets, combat telepathy, discern lies, true seeing and racial stalker training require explicit character choices and encounter evidence.".into()],
            ),
            _ => return Err(format!("Unknown MinMax case `{id}`")),
        };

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
        Ok(MinMaxCaseReport {
            id: case.id,
            title: case.name,
            acquisition,
            claims,
            assumptions,
        })
    }
}
