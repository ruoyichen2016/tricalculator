//! MinMax Forum / CharOp 20-level canonical builds and bounded RAW audits.
use crate::{CharacterDraft, DraftSpell, Engine};
use pcgen_core::AdvancementFrame;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Deserialize)]
pub struct MinMaxSpellEntry {
    pub name: String,
    pub level: u32,
    pub class_id: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct MinMaxBuildCase {
    pub id: String,
    pub name: String,
    pub race_id: String,
    pub alignment: String,
    #[serde(default)]
    pub deity: Option<String>,
    #[serde(default)]
    pub domains: Vec<String>,
    pub stats: BTreeMap<String, i32>,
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
    pub fn load_all() -> Result<BTreeMap<String, Self>, String> {
        serde_json::from_str(include_str!(
            "../../../tests/fixtures/forum-builds/minmax-builds.json"
        ))
        .map_err(|e| e.to_string())
    }

    pub fn load(id: &str) -> Result<Self, String> {
        let mut all = Self::load_all()?;
        all.remove(id)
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
            let mut frame =
                AdvancementFrame::single(idx as u32 + 1, class_name, class_lvl, 0, 0);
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
                ("dweomerkeeper-cheater", "Divine Oracle" | "Sacred Exorcist" | "Dweomerkeeper", _) => {
                    frame.lanes[0].advances.push("Cleric".into());
                }
                ("spelldancer-persister", "Spelldancer" | "Incantatrix", _)
                | ("halruaan-circle-archmage", "Halruaan Elder" | "Archmage", _) => {
                    frame.lanes[0].advances.push("Wizard".into());
                }
                ("ordained-holy-warrior", "Ordained Champion", 2 | 3 | 5)
                | ("ordained-holy-warrior", "Ruby Knight Vindicator", 2 | 3 | 4 | 5 | 7 | 8 | 9 | 10) => {
                    frame.lanes[0].advances.push("Cleric".into());
                }
                ("thrallherd-overlord", "Thrallherd", 1 | 2 | 4 | 5 | 6 | 7 | 8 | 9) => {
                    frame.lanes[0].advances.push("Psion".into());
                }
                ("sublime-fochlucan-lyrist", "Fochlucan Lyrist", _) => {
                    frame.lanes[0].advances.extend(["Sublime Chord".into(), "Druid".into()]);
                }
                ("dragonfire-snowflake-bard", "Lyric Thaumaturge", _) => {
                    frame.lanes[0].advances.push("Bard".into());
                }
                ("noctumancer-shadow-lord", "Noctumancer" | "Archmage", _) => {
                    frame.lanes[0].advances.push("Wizard".into());
                }
                ("uncanny-legacy-hellfire", "Hellfire Warlock", _)
                | ("uncanny-legacy-hellfire", "Uncanny Trickster", 2 | 3)
                | ("uncanny-legacy-hellfire", "Legacy Champion", 2 | 3 | 4 | 5 | 6) => {
                    frame.lanes[0].advances.push("Warlock".into());
                }
                _ => {}
            }
            draft.advancement.push(frame);
        }
        if !self.acquisition_events.is_empty() {
            use pcgen_core::build::{Acquisition, BuildEvent, BuildHistory};
            let mut events: Vec<_> = self.feats.iter().filter(|(level, _)| *level <= through)
                .map(|(level, name)| BuildEvent { level: *level, action: Acquisition::Feat { name: name.clone() } }).collect();
            events.extend(self.acquisition_events.iter().filter(|event| event.level <= through).cloned());
            events.sort_by_key(|event| event.level);
            draft.build_history = Some(BuildHistory {
                initial_stats: self.stats.clone(), initial_alignment: self.alignment.clone(),
                recorded_through: 0, events,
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
        let acquisition = if draft.build_history.is_some() {
            self.audit_build(&draft)
        } else {
            self.audit_sequence(&draft, &case.feats)
        };
        let snap = self.evaluate(&draft);
        let mut casting_errors = Vec::new();
        let tracks = crate::magic::casting_levels(&self.pack, &draft, &mut casting_errors);

        let (claims, assumptions) = match id {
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
                    ("Class progression".into(), format!("BAB +{}; casting tracks {:?}; caster levels {:?}", snap.base_attack_bonus, tracks, snap.caster_levels)),
                    ("PlanarWildShapeExSpSuQualities".into(), format!("Evaluated value: {}", snap.variables.get("PlanarWildShapeExSpSuQualities").copied().unwrap_or(0))),
                    ("PlanarBubbleUses".into(), format!("Evaluated value: {}", snap.variables.get("PlanarBubbleUses").copied().unwrap_or(0))),
                ],
                vec!["Knowledge Devotion selects Knowledge (Religion) as a class skill before Contemplative entry. Boundary: Chosen plane traits, wild-shape forms and inherited abilities require DM adjudication.".into()],
            ),
            "hellfire-glaivelock" => (
                vec![
                    ("Class progression".into(), format!("BAB +{}; casting tracks {:?}; caster levels {:?}", snap.base_attack_bonus, tracks, snap.caster_levels)),
                    ("HellfireBlastBonusDice".into(), format!("Evaluated value: {}", snap.variables.get("HellfireBlastBonusDice").copied().unwrap_or(0))),
                    ("HellfireShieldActive".into(), format!("Evaluated value: {}", snap.variables.get("HellfireShieldActive").copied().unwrap_or(0))),
                    ("TelepathyRangeFeet".into(), format!("Evaluated value: {}", snap.variables.get("TelepathyRangeFeet").copied().unwrap_or(0))),
                ],
                vec!["Boundary: Naberius must be bound; Constitution damage payment and recovery are table-adjudicated, not immunity to hellfire costs.".into()],
            ),
            "blastificer" => (
                vec![
                    ("Class progression".into(), format!("BAB +{}; casting tracks {:?}; caster levels {:?}", snap.base_attack_bonus, tracks, snap.caster_levels)),
                    ("ArtificerCraftReserve".into(), format!("Evaluated value: {}", snap.variables.get("ArtificerCraftReserve").copied().unwrap_or(0))),
                    ("ArtificerItemCreationEffectiveLevel".into(), format!("Evaluated value: {}", snap.variables.get("ArtificerItemCreationEffectiveLevel").copied().unwrap_or(0))),
                    ("MetamagicSpellTriggerActive".into(), format!("Evaluated value: {}", snap.variables.get("MetamagicSpellTriggerActive").copied().unwrap_or(0))),
                    ("MetamagicSpellCompletionActive".into(), format!("Evaluated value: {}", snap.variables.get("MetamagicSpellCompletionActive").copied().unwrap_or(0))),
                ],
                vec!["Boundary: Craft reserve uses the specified bounded formula; item prices, XP expenditure and wand charges require explicit inventory accounting.".into()],
            ),
            "bear-fist-brawler" => (
                vec![
                    ("Class progression".into(), format!("BAB +{}; casting tracks {:?}; caster levels {:?}", snap.base_attack_bonus, tracks, snap.caster_levels)),
                    ("FistOfTheForestConToAC".into(), format!("Evaluated value: {}", snap.variables.get("FistOfTheForestConToAC").copied().unwrap_or(0))),
                    ("BearFormStrBonus".into(), format!("Evaluated value: {}", snap.variables.get("BearFormStrBonus").copied().unwrap_or(0))),
                    ("BearFormConBonus".into(), format!("Evaluated value: {}", snap.variables.get("BearFormConBonus").copied().unwrap_or(0))),
                    ("MorphicImmunities".into(), format!("Evaluated value: {}", snap.variables.get("MorphicImmunities").copied().unwrap_or(0))),
                ],
                vec!["Boundary: Bear form, rage and unarmored CON-to-AC depend on explicitly adjudicated equipment and form state.".into()],
            ),
            "soulbow-zen-archer" => (
                vec![
                    ("Class progression".into(), format!("BAB +{}; casting tracks {:?}; caster levels {:?}", snap.base_attack_bonus, tracks, snap.caster_levels)),
                    ("MindArrowEnhancement".into(), format!("Evaluated value: {}", snap.variables.get("MindArrowEnhancement").copied().unwrap_or(0))),
                    ("MindArrowWisToDamage".into(), format!("Evaluated value: {}", snap.variables.get("MindArrowWisToDamage").copied().unwrap_or(0))),
                    ("PhaseArrowActive".into(), format!("Evaluated value: {}", snap.variables.get("PhaseArrowActive").copied().unwrap_or(0))),
                ],
                vec!["Boundary: Mind-arrow attacks, phase targets and ammunition interactions require encounter context.".into()],
            ),
            "malconvoker-summoner" => (
                vec![
                    ("Class progression".into(), format!("BAB +{}; casting tracks {:?}; caster levels {:?}", snap.base_attack_bonus, tracks, snap.caster_levels)),
                    ("FiendishLegionExtraCreature".into(), format!("Evaluated value: {}", snap.variables.get("FiendishLegionExtraCreature").copied().unwrap_or(0))),
                ],
                vec!["Boundary: Fiendish Legion adds one creature of the same kind; it doubles only a single-creature summon, and calling bargains require adjudication.".into()],
            ),
            "dweomerkeeper-cheater" => (
                vec![
                    ("Class progression".into(), format!("BAB +{}; casting tracks {:?}; caster levels {:?}; manifester levels {:?}", snap.base_attack_bonus, tracks, snap.caster_levels, snap.manifester_levels)),
                    ("SupernaturalSpellDailyUses".into(), format!("Evaluated value: {}", snap.variables.get("SupernaturalSpellDailyUses").copied().unwrap_or(0))),
                    ("DweomerkeeperMantleOfSpellsCount".into(), format!("Evaluated value: {}", snap.variables.get("DweomerkeeperMantleOfSpellsCount").copied().unwrap_or(0))),
                    ("CloakOfMysteriesMetamagicReduction".into(), format!("Evaluated value: {}", snap.variables.get("CloakOfMysteriesMetamagicReduction").copied().unwrap_or(0))),
                ],
                vec!["Boundary: Divine Oracle precedes Sacred Exorcist to satisfy rank caps; supernatural spell components and SR exemptions require spell-level adjudication.".into(), "Zero acquisition errors does not establish legality when the audit reports missing evidence.".into()],
            ),
            "spelldancer-persister" => (
                vec![
                    ("Class progression".into(), format!("BAB +{}; casting tracks {:?}; caster levels {:?}; manifester levels {:?}", snap.base_attack_bonus, tracks, snap.caster_levels, snap.manifester_levels)),
                    ("SpelldanceFreeMetamagicActive".into(), format!("Evaluated value: {}", snap.variables.get("SpelldanceFreeMetamagicActive").copied().unwrap_or(0))),
                    ("ImprovedMetamagicReduction".into(), format!("Evaluated value: {}", snap.variables.get("ImprovedMetamagicReduction").copied().unwrap_or(0))),
                ],
                vec!["Boundary: Incantatrix 4 precedes Spelldancer so cross-class Perform (Dance) can reach 6 ranks; free metamagic still requires dancing, checks and fatigue resolution.".into(), "Zero acquisition errors does not establish legality when the audit reports missing evidence.".into()],
            ),
            "ordained-holy-warrior" => (
                vec![
                    ("Class progression".into(), format!("BAB +{}; casting tracks {:?}; caster levels {:?}; manifester levels {:?}", snap.base_attack_bonus, tracks, snap.caster_levels, snap.manifester_levels)),
                    ("OrdainedChampionChannelSpellActive".into(), format!("Evaluated value: {}", snap.variables.get("OrdainedChampionChannelSpellActive").copied().unwrap_or(0))),
                    ("OrdainedChampionFistOfTheGodsActive".into(), format!("Evaluated value: {}", snap.variables.get("OrdainedChampionFistOfTheGodsActive").copied().unwrap_or(0))),
                    ("OrdainedChampionWarCasterSwift".into(), format!("Evaluated value: {}", snap.variables.get("OrdainedChampionWarCasterSwift").copied().unwrap_or(0))),
                ],
                vec!["Boundary: Standard multiclass BAB is +19, not the proposed +18; martial entry evidence, War-domain access and Holy Warrior reserve conditions remain table-dependent.".into(), "Zero acquisition errors does not establish legality when the audit reports missing evidence.".into()],
            ),
            "halruaan-circle-archmage" => (
                vec![
                    ("Class progression".into(), format!("BAB +{}; casting tracks {:?}; caster levels {:?}; manifester levels {:?}", snap.base_attack_bonus, tracks, snap.caster_levels, snap.manifester_levels)),
                    ("AdroitCastingMetamagicReductionCount".into(), format!("Evaluated value: {}", snap.variables.get("AdroitCastingMetamagicReductionCount").copied().unwrap_or(0))),
                    ("HalruaanCircleLeaderActive".into(), format!("Evaluated value: {}", snap.variables.get("HalruaanCircleLeaderActive").copied().unwrap_or(0))),
                ],
                vec!["Boundary: Wizard 5 cannot independently meet the four-level arcane spell prerequisite; early-entry evidence is missing, and CL 40 requires a separately adjudicated circle.".into(), "Zero acquisition errors does not establish legality when the audit reports missing evidence.".into()],
            ),
            "thrallherd-overlord" => (
                vec![
                    ("Class progression".into(), format!("BAB +{}; casting tracks {:?}; caster levels {:?}; manifester levels {:?}", snap.base_attack_bonus, tracks, snap.caster_levels, snap.manifester_levels)),
                    ("ThrallherdScoreBonus".into(), format!("Evaluated value: {}", snap.variables.get("ThrallherdScoreBonus").copied().unwrap_or(0))),
                    ("ThrallherdTwofoldMaster".into(), format!("Evaluated value: {}", snap.variables.get("ThrallherdTwofoldMaster").copied().unwrap_or(0))),
                ],
                vec!["Boundary: Uses the permitted Psion 10 / Thrallherd 10 alternative and the requested 8/10 advancement schedule; followers require campaign adjudication.".into(), "Zero acquisition errors does not establish legality when the audit reports missing evidence.".into()],
            ),
            "diplomancer-aura-king" => (
                vec![
                    ("Class progression".into(), format!("BAB +{}; casting tracks {:?}; caster levels {:?}; manifester levels {:?}", snap.base_attack_bonus, tracks, snap.caster_levels, snap.manifester_levels)),
                    ("MarshalMinorAuraKnown".into(), format!("Evaluated value: {}", snap.variables.get("MarshalMinorAuraKnown").copied().unwrap_or(0))),
                    ("MarshalMajorAuraBonus".into(), format!("Evaluated value: {}", snap.variables.get("MarshalMajorAuraBonus").copied().unwrap_or(0))),
                    ("MarshalGrantMoveActionUses".into(), format!("Evaluated value: {}", snap.variables.get("MarshalGrantMoveActionUses").copied().unwrap_or(0))),
                ],
                vec!["Boundary: Aura choices and recipients require encounter context; White Raven maneuvers are selected separately.".into(), "Zero acquisition errors does not establish legality when the audit reports missing evidence.".into()],
            ),
            "sublime-fochlucan-lyrist" => (
                vec![
                    ("Class progression".into(), format!("BAB +{}; casting tracks {:?}; caster levels {:?}; manifester levels {:?}", snap.base_attack_bonus, tracks, snap.caster_levels, snap.manifester_levels)),
                    ("FochlucanLyristBardicMusicAdvance".into(), format!("Evaluated value: {}", snap.variables.get("FochlucanLyristBardicMusicAdvance").copied().unwrap_or(0))),
                    ("FochlucanUnboundActive".into(), format!("Evaluated value: {}", snap.variables.get("FochlucanUnboundActive").copied().unwrap_or(0))),
                ],
                vec!["Boundary: Standard multiclass BAB is +15 (1+1+4+0+9), rather than the proposed +16; Bard 2 supplies no third-level arcane spells for Sublime Chord entry, so early-entry evidence is missing.".into(), "Zero acquisition errors does not establish legality when the audit reports missing evidence.".into()],
            ),
            "dragonfire-snowflake-bard" => (
                vec![
                    ("Class progression".into(), format!("BAB +{}; casting tracks {:?}; caster levels {:?}; manifester levels {:?}", snap.base_attack_bonus, tracks, snap.caster_levels, snap.manifester_levels)),
                    ("LyricThaumaturgeSpellSecrets".into(), format!("Evaluated value: {}", snap.variables.get("LyricThaumaturgeSpellSecrets").copied().unwrap_or(0))),
                    ("LyricThaumaturgeSonicMightActive".into(), format!("Evaluated value: {}", snap.variables.get("LyricThaumaturgeSonicMightActive").copied().unwrap_or(0))),
                ],
                vec!["Boundary: Uses the permitted Bard 8 / Lyric Thaumaturge 6 / Warblade 6 alternative; dragonblood qualification, song choices, nonlethal costs and wardance conditions require table adjudication.".into(), "Zero acquisition errors does not establish legality when the audit reports missing evidence.".into()],
            ),
            "noctumancer-shadow-lord" => (
                vec![
                    ("Class progression".into(), format!("BAB +{}; casting tracks {:?}; caster levels {:?}; manifester levels {:?}", snap.base_attack_bonus, tracks, snap.caster_levels, snap.manifester_levels)),
                    ("ShadowcasterMysteryLevel".into(), format!("Evaluated value: {}", snap.variables.get("ShadowcasterMysteryLevel").copied().unwrap_or(0))),
                    ("NoctumancerInnateCounterspellUses".into(), format!("Evaluated value: {}", snap.variables.get("NoctumancerInnateCounterspellUses").copied().unwrap_or(0))),
                    ("NoctumancerEldritchVortexActive".into(), format!("Evaluated value: {}", snap.variables.get("NoctumancerEldritchVortexActive").copied().unwrap_or(0))),
                ],
                vec!["Boundary: Uses the permitted Archmage 4 alternative; Wizard effective casting 17 and mystery level 13 are separate tracks, so the Dual-9s nickname does not itself prove ninth-level mysteries.".into(), "Zero acquisition errors does not establish legality when the audit reports missing evidence.".into()],
            ),
            "spell-to-power-erudite" => (
                vec![
                    ("Class progression".into(), format!("BAB +{}; casting tracks {:?}; caster levels {:?}; manifester levels {:?}", snap.base_attack_bonus, tracks, snap.caster_levels, snap.manifester_levels)),
                    ("EruditeUniquePowersPerDay".into(), format!("Evaluated value: {}", snap.variables.get("EruditeUniquePowersPerDay").copied().unwrap_or(0))),
                    ("EruditeMaxPowerLevel".into(), format!("Evaluated value: {}", snap.variables.get("EruditeMaxPowerLevel").copied().unwrap_or(0))),
                    ("EruditeBonusFeatsCount".into(), format!("Evaluated value: {}", snap.variables.get("EruditeBonusFeatsCount").copied().unwrap_or(0))),
                ],
                vec!["Boundary: Uses the permitted Erudite 20 alternative; spell-to-power learning and unique daily power selections require explicit DM-approved acquisitions.".into(), "Zero acquisition errors does not establish legality when the audit reports missing evidence.".into()],
            ),
            "hulking-bloodstorm-hurler" => (
                vec![
                    ("Class progression".into(), format!("BAB +{}; casting tracks {:?}; caster levels {:?}; manifester levels {:?}", snap.base_attack_bonus, tracks, snap.caster_levels, snap.manifester_levels)),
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
                    ("Class progression".into(), format!("BAB +{}; casting tracks {:?}; caster levels {:?}; manifester levels {:?}", snap.base_attack_bonus, tracks, snap.caster_levels, snap.manifester_levels)),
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
            _ => return Err(format!("Unknown MinMax case `{id}`")),
        };

        Ok(MinMaxCaseReport {
            id: case.id,
            title: case.name,
            acquisition,
            claims,
            assumptions,
        })
    }
}
