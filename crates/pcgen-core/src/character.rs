//! Persisted character inputs.  Derived values are never stored here.

use crate::AdvancementFrame;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MonkBonusFeat {
    ImprovedGrapple,
    StunningFist,
    CombatReflexes,
    DeflectArrows,
    ImprovedDisarm,
    ImprovedTrip,
}
impl MonkBonusFeat {
    pub fn class_level(self) -> u32 {
        match self {
            Self::ImprovedGrapple | Self::StunningFist => 1,
            Self::CombatReflexes | Self::DeflectArrows => 2,
            Self::ImprovedDisarm | Self::ImprovedTrip => 6,
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Self::ImprovedGrapple => "Improved Grapple",
            Self::StunningFist => "Stunning Fist",
            Self::CombatReflexes => "Combat Reflexes",
            Self::DeflectArrows => "Deflect Arrows",
            Self::ImprovedDisarm => "Improved Disarm",
            Self::ImprovedTrip => "Improved Trip",
        }
    }
    pub fn form_key(self) -> &'static str {
        match self {
            Self::ImprovedGrapple => "improved_grapple",
            Self::StunningFist => "stunning_fist",
            Self::CombatReflexes => "combat_reflexes",
            Self::DeflectArrows => "deflect_arrows",
            Self::ImprovedDisarm => "improved_disarm",
            Self::ImprovedTrip => "improved_trip",
        }
    }
    pub fn from_name(name: &str) -> Option<Self> {
        let trimmed = name.trim();
        [
            Self::ImprovedGrapple,
            Self::StunningFist,
            Self::CombatReflexes,
            Self::DeflectArrows,
            Self::ImprovedDisarm,
            Self::ImprovedTrip,
        ]
        .into_iter()
        .find(|feat| {
            feat.name().eq_ignore_ascii_case(trimmed)
                || feat.form_key().eq_ignore_ascii_case(trimmed)
        })
    }
}

/// Derived class summary, used by runtime aggregation and export.
#[derive(Debug, Clone, PartialEq)]
pub struct ClassLevelSummary {
    pub class_id: String,
    pub level: u32,
    /// Per-level HP rolls from the `.pcg` draft.
    pub hit_points_by_level: Vec<Option<i32>>,
    pub experience_gained: i32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DraftSpell {
    pub name: String,
    #[serde(default)]
    pub level: u32,
    #[serde(default)]
    pub class_id: Option<String>,
    #[serde(default)]
    pub times_memorized: u32,
    /// Spellbook/preparation label. Casting a prepared spell requires an explicit
    /// positive preparation count; absence never supplies a prepared copy.
    #[serde(default)]
    pub book: Option<String>,
}

/// Native acquisition record: named skills and the capacity when selected.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SkillMasterySelection {
    pub skills: Vec<String>,
    pub intelligence_modifier_at_selection: i32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CharacterDraft {
    #[serde(default)]
    pub creation_bonus_languages: BTreeMap<u32, crate::magic::CreationBonusLanguage>,
    #[serde(default)]
    pub wu_jen_spell_secrets: BTreeMap<u32, crate::magic::WuJenSpellSecret>,
    #[serde(default)]
    pub extra_wu_jen_spell_secrets: BTreeMap<u32, crate::magic::ExtraWuJenSpellSecret>,
    #[serde(default)]
    pub wu_jen_book_acquisitions: BTreeMap<u32, crate::magic::WuJenBookAcquisition>,
    /// Native taboo text, keyed by its class acquisition level (including 1).
    #[serde(default)]
    pub wu_jen_taboos: BTreeMap<u32, String>,
    #[serde(default)]
    pub wu_jen_elemental_mastery: Option<crate::magic::WuJenElement>,
    #[serde(default)]
    pub knight_bonus_feats: BTreeMap<u32, crate::tactics::KnightFeatAcquisition>,
    #[serde(default)]
    pub scout_bonus_feats: BTreeMap<u32, crate::tactics::ClassFeatAcquisition>,
    #[serde(default)]
    pub hexblade_bonus_feats: BTreeMap<u32, crate::tactics::ClassFeatAcquisition>,
    #[serde(default)]
    pub animal_companion: Option<crate::druid::AnimalCompanionSelection>,
    /// Native Monk bonus selections, keyed by Monk class level (1, 2 or 6).
    #[serde(default)]
    pub monk_bonus_feats: BTreeMap<u32, MonkBonusFeat>,
    /// Current preparations are separate from historical spell knowledge.
    #[serde(default)]
    pub preparations: Vec<DraftSpell>,
    #[serde(default)]
    pub build_history: Option<crate::build::BuildHistory>,
    #[serde(default)]
    pub martial_training: crate::martial::MartialTraining,
    #[serde(default)]
    pub feat_acquired_at: BTreeMap<String, u32>,
    #[serde(default)]
    pub domain_level_rulings: BTreeMap<String, crate::class_play::DomainLevelRuling>,
    #[serde(default)]
    pub class_play: crate::class_play::ClassPlay,
    pub id: String,
    pub name: String,
    pub race_id: String,
    pub campaign: String,
    #[serde(default)]
    pub alignment: String,
    /// PCGen `GENDER:`.  40 of the 42 vendored `.pcg` files carry one, and it
    /// was dropped on import, so `PREGENDER` could never be evaluated.
    #[serde(default)]
    pub gender: String,
    /// PCGen `CHARACTERTYPE:` — `PC`, `NPC` or `Monster`, for
    /// `PRECHARACTERTYPE`.  18 of the 42 vendored `.pcg` files declare one.
    #[serde(default = "default_character_type")]
    pub character_type: String,
    pub stats: BTreeMap<String, i32>,
    #[serde(default)]
    pub advancement: Vec<AdvancementFrame>,
    #[serde(default)]
    pub skills: BTreeMap<String, f64>,
    #[serde(default)]
    pub spells: Vec<DraftSpell>,
    #[serde(default)]
    pub equipment: Vec<String>,
    /// Equipment modifiers attached to equipped items, keyed by item name
    /// (lower-cased).  Populated from `.pcg` `EQMOD=` customization data.
    #[serde(default)]
    pub equipment_modifiers: BTreeMap<String, Vec<String>>,
    /// Base item name for customised equipment, keyed by item name (lower-cased).
    #[serde(default)]
    pub equipment_base_items: BTreeMap<String, String>,
    /// `OUTPUTNAME:` display name per item, keyed by item name (lower-cased).
    #[serde(default)]
    pub equipment_display_names: BTreeMap<String, String>,
    /// Where each item sits in the character's equip set, keyed by item name
    /// (lower-cased): `primary`, `secondary`, `both`, `two_hands` or `neither`.
    ///
    /// Comes from the `.pcg`'s `EQUIPSET:` rows.  Only `PREEQUIPTWOWEAPON` reads
    /// it so far; the hand slots are still derived from each item definition's
    /// `WIELD`, and moving them here would change what existing `PREEQUIP*`
    /// requirements mean.
    #[serde(default)]
    pub equip_slots: BTreeMap<String, String>,
    #[serde(default)]
    pub abilities: Vec<(String, String)>,
    /// Applied creature templates (PCGen `TEMPLATE:` / `.pcg`).
    #[serde(default)]
    pub templates: Vec<String>,
    /// Chronologically ordered acquired templates with explicit acquisition character level.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub acquired_templates: Vec<crate::creature_body::AcquiredTemplateStep>,
    /// Selected Alternate Racial Trait (ART) patch IDs applied to the race's `traits.*` `SlotTree`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub racial_trait_patches: Vec<String>,
    /// Explicitly activated temporary states (PCGen `TEMPBONUS` sources).
    #[serde(default)]
    pub active_states: Vec<String>,
    #[serde(default)]
    pub choices: BTreeMap<String, String>,
    /// One-based acquired Skill Mastery slot; independent of imported choice strings.
    #[serde(default)]
    pub skill_mastery: BTreeMap<u32, SkillMasterySelection>,
    #[serde(default)]
    pub spellthief_replacements: BTreeMap<u32, crate::spelltheft::SpellthiefReplacement>,
    #[serde(default)]
    pub hexblade_spell_replacements: BTreeMap<u32, crate::hexblade::HexbladeSpellReplacement>,
    #[serde(default)]
    pub hexblade_familiar_rituals: Vec<crate::hexblade::HexbladeFamiliarRitual>,
    #[serde(default)]
    pub hexblade_familiar_losses: Vec<crate::hexblade::HexbladeFamiliarLoss>,
    #[serde(default)]
    pub hexblade_familiar_departure: Option<crate::hexblade::HexbladeFamiliarDeparture>,
    #[serde(default)]
    pub spellthief_substitutions:
        std::collections::BTreeSet<crate::spelltheft::SpellthiefSubstitution>,
    #[serde(default)]
    pub draconic_auras: std::collections::BTreeSet<crate::dragon_aura::DraconicAura>,
    #[serde(default)]
    pub dragon_skill_focus: BTreeMap<u32, String>,
    #[serde(default)]
    pub dragon_totem_rituals: Vec<crate::dragon_aura::TotemRitual>,
    #[serde(default)]
    pub warlock_energy_resistance: Option<[crate::magic::Energy; 2]>,
    #[serde(default)]
    pub warlock_imbue_item: crate::warlock::ImbueItemLedger,
    #[serde(default)]
    pub warlock_invocations: BTreeMap<u32, crate::warlock::InvocationAcquisition>,
    #[serde(default)]
    pub favored_enemies: Vec<crate::favored_enemy::FavoredEnemyAcquisition>,
    /// Companions owned by the character, as `(type, master class level)`.
    #[serde(default)]
    pub companions: Vec<DraftCompanion>,
    /// Selected subclass per class id, used by `PRESUBCLASS`.
    #[serde(default)]
    pub class_subclasses: BTreeMap<String, String>,
    /// Top-level deity for non-gestalt `.pcg` drafts.
    #[serde(default)]
    pub deity: Option<String>,
    #[serde(default)]
    pub divine_mind_patron: Option<DivineMindPatron>,
    #[serde(default)]
    pub divine_mind_mantles: BTreeMap<u32, DivineMindMantle>,
    #[serde(default)]
    pub divine_mind_powers: BTreeMap<u32, DivineMindPower>,
    #[serde(default)]
    pub ardent_learning: BTreeMap<u32, crate::ardent::ArdentLearningLevel>,
    #[serde(default)]
    pub ardent_mantles: BTreeMap<u32, crate::ardent::ArdentMantle>,
    #[serde(default)]
    pub ardent_powers: BTreeMap<u32, crate::ardent::ArdentPower>,
    #[serde(default)]
    pub magic_skill_reconciliations: Vec<crate::magic_mantle::MagicSkillReconciliation>,
    #[serde(default)]
    pub ardent_priority: BTreeMap<u32, crate::ardent::ArdentPriorityDecision>,
    /// Top-level domains for non-gestalt `.pcg` drafts.
    #[serde(default)]
    pub domains: Vec<String>,
    /// Deity-allowed domain catalog (`DEITYDOMAINS`), validation only.
    #[serde(default)]
    pub deity_domains: Vec<String>,
    /// Optional per-character [`crate::rule_lens::HorizonLens`] override; defaults
    /// to the active campaign profile's `HorizonLens` when `None`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub horizon_lens: Option<crate::rule_lens::HorizonLens>,
    /// Optional active [`crate::coords::LensId`] (core tabletop or external extension).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_lens_id: Option<crate::coords::LensId>,
    /// Minimal external extension pins required by symbols referenced on this character.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub required_extensions: Vec<crate::extensions::ExtensionPin>,
    /// Unified permanent, daily, and encounter-leased decision bindings.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub decisions: Vec<crate::decisions::DecisionRecord>,
    /// Keyed fractional Favored Class Bonus selections.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fcb_choices: Vec<crate::decisions::FcbChoice>,
    /// Canonical 8-table encounter runtime ledger.
    #[serde(default, skip_serializing_if = "is_default_encounter_ledger")]
    pub encounter_ledger: crate::encounter_ledger::EncounterLedger,
    /// Turn-persisted weapon grip and shield/buckler topology.
    #[serde(default, skip_serializing_if = "is_default_wield_topology")]
    pub wield_topology: crate::weapon_modes::WieldTopology,
    /// 3-stratum acyclic subordinate entities (Animal Companions, Familiars, Eidolons, etc.).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub subordinates: Vec<crate::subordinates::SubordinateEntity>,
}

fn is_default_encounter_ledger(ledger: &crate::encounter_ledger::EncounterLedger) -> bool {
    *ledger == crate::encounter_ledger::EncounterLedger::default()
}

fn is_default_wield_topology(topology: &crate::weapon_modes::WieldTopology) -> bool {
    *topology == crate::weapon_modes::WieldTopology::default()
}

/// One companion owned by the master (familiar, special mount, ...).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DraftCompanion {
    /// Companion type matching `CompanionModDefinition.companion_type`,
    /// e.g. `Familiar` or `Special Mount`.
    pub companion_type: String,
    /// Explicit level for companion types with no data-defined master variable.
    pub master_level: u32,
    /// Selected companion race/key, used to match `PRERACE` rows
    /// (e.g. `Companion ~ Ape`).
    #[serde(default)]
    pub race_id: Option<String>,
}

impl DraftCompanion {
    pub fn new(companion_type: impl Into<String>, master_level: u32) -> Self {
        Self {
            companion_type: companion_type.into(),
            master_level,
            race_id: None,
        }
    }

    pub fn with_race(mut self, race_id: impl Into<String>) -> Self {
        self.race_id = Some(race_id.into());
        self
    }
}

/// The character type PCGen assumes when a character does not declare one.
///
/// See [`crate::vocab::DEFAULT_CHARACTER_TYPE`] for why it is a constant here
/// rather than read from the game mode.
pub fn default_character_type() -> String {
    crate::vocab::DEFAULT_CHARACTER_TYPE.to_string()
}

impl Default for CharacterDraft {
    fn default() -> Self {
        Self {
            preparations: Vec::new(),
            build_history: None,
            feat_acquired_at: BTreeMap::new(),
            domain_level_rulings: BTreeMap::new(),
            martial_training: Default::default(),
            class_play: Default::default(),
            id: "draft".to_string(),
            name: "Unnamed".to_string(),
            race_id: "Human".to_string(),
            campaign: "3e".to_string(),
            alignment: "N".to_string(),
            gender: String::new(),
            character_type: default_character_type(),
            stats: BTreeMap::new(),
            advancement: Vec::new(),
            skills: BTreeMap::new(),
            spells: Vec::new(),
            equipment: Vec::new(),
            equipment_modifiers: BTreeMap::new(),
            equipment_base_items: BTreeMap::new(),
            equipment_display_names: BTreeMap::new(),
            equip_slots: BTreeMap::new(),
            abilities: Vec::new(),
            templates: Vec::new(),
            acquired_templates: Vec::new(),
            racial_trait_patches: Vec::new(),
            active_states: Vec::new(),
            choices: BTreeMap::new(),
            skill_mastery: BTreeMap::new(),
            wu_jen_spell_secrets: BTreeMap::new(),
            extra_wu_jen_spell_secrets: BTreeMap::new(),
            wu_jen_book_acquisitions: BTreeMap::new(),
            creation_bonus_languages: BTreeMap::new(),
            wu_jen_taboos: BTreeMap::new(),
            wu_jen_elemental_mastery: None,
            spellthief_replacements: BTreeMap::new(),
            hexblade_spell_replacements: BTreeMap::new(),
            hexblade_familiar_rituals: Vec::new(),
            hexblade_familiar_losses: Vec::new(),
            hexblade_familiar_departure: None,
            spellthief_substitutions: Default::default(),
            draconic_auras: Default::default(),
            dragon_skill_focus: Default::default(),
            dragon_totem_rituals: Default::default(),
            warlock_energy_resistance: None,
            warlock_imbue_item: Default::default(),
            warlock_invocations: BTreeMap::new(),
            monk_bonus_feats: BTreeMap::new(),
            knight_bonus_feats: BTreeMap::new(),
            scout_bonus_feats: BTreeMap::new(),
            hexblade_bonus_feats: BTreeMap::new(),
            favored_enemies: Vec::new(),
            companions: Vec::new(),
            animal_companion: None,
            class_subclasses: BTreeMap::new(),
            deity: None,
            divine_mind_patron: None,
            divine_mind_mantles: BTreeMap::new(),
            divine_mind_powers: BTreeMap::new(),
            ardent_learning: BTreeMap::new(),
            ardent_mantles: BTreeMap::new(),
            ardent_powers: BTreeMap::new(),
            magic_skill_reconciliations: Vec::new(),
            ardent_priority: BTreeMap::new(),
            domains: Vec::new(),
            deity_domains: Vec::new(),
            horizon_lens: None,
            active_lens_id: None,
            required_extensions: Vec::new(),
            decisions: Vec::new(),
            fcb_choices: Vec::new(),
            encounter_ledger: Default::default(),
            wield_topology: Default::default(),
            subordinates: Vec::new(),
        }
    }
}

/// Upper bound on per-level hit-point slots allocated by [`CharacterDraft::class_levels`]
/// so malformed or adversarial save files with huge `class_level` values cannot exhaust memory.
pub const MAX_TRACKED_CLASS_LEVEL: u32 = 1_000;

impl CharacterDraft {
    pub fn total_level(&self) -> u32 {
        self.advancement.len() as u32
    }

    /// Resolve this character's effective [`crate::rule_lens::HorizonLens`] using
    /// the canonical precedence rule: explicit per-character override if set, otherwise
    /// the active campaign profile's default `HorizonLens`.
    pub fn effective_horizon_lens<'a>(
        &'a self,
        campaign_default: &'a crate::rule_lens::HorizonLens,
    ) -> &'a crate::rule_lens::HorizonLens {
        crate::rule_lens::resolve_horizon_lens(campaign_default, self.horizon_lens.as_ref())
    }

    /// Collect every external extension symbol referenced anywhere on this character.
    ///
    /// Pure tabletop characters always return an empty set so save files carry
    /// `required_extensions: []` even when optional extension packs are mounted.
    pub fn referenced_external_symbols(&self) -> std::collections::BTreeSet<String> {
        let mut symbols = std::collections::BTreeSet::new();
        let mut push_if_ext = |sym: &str| {
            if crate::extensions::is_external_symbol(sym) {
                symbols.insert(sym.to_string());
            }
        };

        if let Some(lens_id) = &self.active_lens_id {
            push_if_ext(lens_id.as_str());
        }
        if let Some(horizon) = &self.horizon_lens {
            push_if_ext(horizon.skill_cut.cut_id.as_str());
        }
        for decision in &self.decisions {
            push_if_ext(decision.slot_path.as_str());
            for val in decision.binding.values() {
                push_if_ext(val);
            }
            for peer in &decision.distinct_from {
                push_if_ext(peer.as_str());
            }
        }
        for fcb in &self.fcb_choices {
            push_if_ext(fcb.class_family.as_str());
            push_if_ext(fcb.option_id.as_str());
            if let Some(target) = &fcb.target {
                match target {
                    crate::decisions::FcbChoiceTarget::Channel(ch) => push_if_ext(ch.as_str()),
                    crate::decisions::FcbChoiceTarget::DecisionBudget(path) => {
                        push_if_ext(path.as_str());
                    }
                }
            }
        }
        for sub in &self.subordinates {
            collect_subordinate_external_symbols(sub, &mut push_if_ext);
        }
        for step in &self.acquired_templates {
            push_if_ext(step.template_id.as_str());
        }
        for patch_id in &self.racial_trait_patches {
            push_if_ext(patch_id.as_str());
        }
        symbols
    }

    pub fn is_gestalt(&self) -> bool {
        self.advancement.iter().any(|frame| frame.is_gestalt())
    }

    pub fn level_in_class(&self, class_id: &str) -> u32 {
        self.advancement
            .iter()
            .flat_map(|frame| &frame.lanes)
            .filter(|lane| class_ids_match(&lane.class_id, class_id))
            .map(|lane| lane.class_level)
            .max()
            .unwrap_or(0)
    }

    /// A read-only projection of the advancement chain; never persisted.
    pub fn class_levels(&self) -> Vec<ClassLevelSummary> {
        let mut classes: BTreeMap<String, ClassLevelSummary> = BTreeMap::new();
        for frame in &self.advancement {
            for lane in &frame.lanes {
                let entry = classes
                    .entry(normalize_class_id(&lane.class_id))
                    .or_insert_with(|| ClassLevelSummary {
                        class_id: lane.class_id.clone(),
                        level: 0,
                        hit_points_by_level: Vec::new(),
                        experience_gained: 0,
                    });
                entry.level = entry.level.max(lane.class_level);
                let tracked_len = entry.level.min(MAX_TRACKED_CLASS_LEVEL) as usize;
                entry.hit_points_by_level.resize(tracked_len, None);
                if lane.class_level > 0 && (lane.class_level as usize) <= tracked_len {
                    entry.hit_points_by_level[lane.class_level as usize - 1] =
                        lane.hit_points_gained;
                }
                entry.experience_gained = entry
                    .experience_gained
                    .saturating_add(lane.experience_gained);
            }
        }
        classes.into_values().collect()
    }
}

/// Class IDs appear in two spellings: PCGen display names (`Charlie Class`)
/// and stable `EntityId` keys (`charlie_class`).  Treat them as equivalent.
fn class_ids_match(left: &str, right: &str) -> bool {
    left.eq_ignore_ascii_case(right) || normalize_class_id(left) == normalize_class_id(right)
}

fn normalize_class_id(value: &str) -> String {
    value.trim().to_ascii_lowercase().replace(' ', "_")
}

fn collect_subordinate_external_symbols(
    sub: &crate::subordinates::SubordinateEntity,
    push_if_ext: &mut impl FnMut(&str),
) {
    if let Some(track) = &sub.scaling_track {
        push_if_ext(track.as_str());
    }
    for grant in &sub.master_grants {
        for (ch, _) in &grant.channel_modifiers {
            push_if_ext(ch.as_str());
        }
    }
    for nested in &sub.nested_subordinates {
        collect_subordinate_external_symbols(nested, push_if_ext);
    }
}

impl CharacterDraft {
    pub fn prepared_copies(&self, track: &str, spell: &str) -> crate::CoreResult<u32> {
        let matches = |s: &&DraftSpell| {
            s.name.eq_ignore_ascii_case(spell)
                && s.class_id
                    .as_deref()
                    .is_some_and(|id| class_ids_match(id, track))
        };
        let mut explicit = false;
        let mut copies = 0u32;
        for prep in self.preparations.iter().filter(matches) {
            explicit = true;
            copies = copies
                .checked_add(prep.times_memorized)
                .ok_or_else(|| crate::CoreError::overflow("Preparation count overflow"))?;
        }
        // Even zero explicit preparations override legacy knowledge entries.
        // Every matching row contributes; row order cannot change availability.
        if explicit {
            return Ok(copies);
        }
        self.spells
            .iter()
            .filter(matches)
            .try_fold(0u32, |n, s| n.checked_add(s.times_memorized))
            .ok_or_else(|| crate::CoreError::overflow("Preparation count overflow"))
    }
}

/// CPsi patron identity is separate from another class's deity/domain track.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DivineMindPatron {
    pub deity: String,
    pub deity_alignment: String,
    pub character_alignment: String,
    pub character_level: u32,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DivineMindMantle {
    pub mantle: String,
    pub deity: String,
    pub character_level: u32,
    pub source: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DivineMindPower {
    pub power: String,
    pub mantle: String,
    pub power_level: u32,
    pub acquisition_class_level: u32,
    pub character_level: u32,
    pub source: String,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::advancement::{AdvancementFrame, AdvancementLane, LaneId};

    #[test]
    fn class_levels_caps_hp_allocation_and_saturates_xp() {
        let mut draft = CharacterDraft::default();
        draft.advancement.push(AdvancementFrame::new(
            1,
            vec![AdvancementLane::new(
                LaneId::primary(),
                "Fighter",
                u32::MAX,
                10,
                i32::MAX,
            )],
        ));
        draft.advancement.push(AdvancementFrame::new(
            2,
            vec![AdvancementLane::new(
                LaneId::primary(),
                "Fighter",
                1,
                8,
                1_000,
            )],
        ));
        let levels = draft.class_levels();
        assert_eq!(levels.len(), 1);
        assert_eq!(
            levels[0].hit_points_by_level.len(),
            MAX_TRACKED_CLASS_LEVEL as usize
        );
        assert_eq!(levels[0].hit_points_by_level[0], Some(8));
        assert_eq!(levels[0].experience_gained, i32::MAX);
    }

    #[test]
    fn draft_horizon_override_and_external_symbol_collection() {
        let mut draft = CharacterDraft::default();
        let campaign_default = crate::rule_lens::HorizonLens::dnd35();
        assert_eq!(
            draft.effective_horizon_lens(&campaign_default),
            &campaign_default
        );
        assert!(draft.referenced_external_symbols().is_empty());

        let custom_cut = format!(
            "{}:sample_pack:custom_cut",
            crate::extensions::EXTERNAL_SYMBOL_NAMESPACE
        );
        let mut override_horizon = crate::rule_lens::HorizonLens::pf1_core();
        override_horizon.skill_cut = crate::rule_lens::SkillCutLens::new(custom_cut.clone());
        draft.horizon_lens = Some(override_horizon.clone());
        draft.active_lens_id = Some(crate::coords::LensId::new(custom_cut.clone()));
        assert_eq!(
            draft.effective_horizon_lens(&campaign_default),
            &override_horizon
        );
        assert_eq!(
            draft.referenced_external_symbols(),
            std::collections::BTreeSet::from([custom_cut])
        );
    }
}
