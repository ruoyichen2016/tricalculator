//! Declarative registry of native capability overrides over imported compatibility rules.
//!
//! When a 3.5e class feature or feat requires stateful or conditional evaluation that
//! flat imported formulas cannot express (such as armor/load eligibility, paladin/cleric
//! standing, dragon totem compatibility, or independent per-slot feat bindings), the
//! native engine subsystem owns that calculation and registers its override contract here
//! rather than scattering ad-hoc `if` chains inside `effects.rs`.

use crate::effects::normalized;
use pcgen_core::{
    tactics::{ClassFeatChoice, CrossbowKind, KnightBonusFeat},
    CharacterDraft, CompiledRulePack, EffectAction, EntityId,
};
use std::collections::BTreeMap;

/// Metadata summary of a registered native override rule for audit and testing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NativeOverrideDescriptor {
    pub id: &'static str,
    pub owner: &'static str,
    pub phase: OverridePhase,
    pub rationale: &'static str,
}

/// Execution phase at which a native override applies.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverridePhase {
    SourceRetraction,
    ActionSuppression,
    StructuralTargetSkip,
    ChoiceSlotBinding,
}

// ============================================================================
// 1. Source Entity & Grant-Edge Retraction Registry
// ============================================================================

pub(crate) struct SourceRetractionRule {
    pub id: &'static str,
    pub owner: &'static str,
    pub rationale: &'static str,
    pub matcher: SourceRetractionMatcher,
    pub retracted_when: fn(&CompiledRulePack, &CharacterDraft, &str) -> bool,
}

#[derive(Clone, Copy)]
pub(crate) enum SourceRetractionMatcher {
    /// Matches `<prefix><rest>` directly, passing `<rest>` to `retracted_when`.
    Prefix(&'static str),
    /// Matches `<prefix><ability>` against exact names, `<name>_*` numbered tiers, or `starts_with` prefixes.
    AbilitySet {
        prefixes: &'static [&'static str],
        exact: &'static [&'static str],
        tiered: &'static [&'static str],
        starts_with: &'static [&'static str],
    },
}

impl SourceRetractionMatcher {
    fn extract<'a>(&self, normalized_key: &'a str) -> Option<&'a str> {
        match self {
            Self::Prefix(prefix) => normalized_key.strip_prefix(prefix),
            Self::AbilitySet {
                prefixes,
                exact,
                tiered,
                starts_with,
            } => {
                let ability = prefixes
                    .iter()
                    .find_map(|prefix| normalized_key.strip_prefix(prefix))?;
                let matched = exact.contains(&ability)
                    || tiered.iter().any(|base| {
                        ability == *base
                            || ability
                                .strip_prefix(base)
                                .is_some_and(|rest| rest.starts_with('_'))
                    })
                    || starts_with.iter().any(|stem| ability.starts_with(stem));
                matched.then_some(ability)
            }
        }
    }
}

pub(crate) static SOURCE_RETRACTION_RULES: &[SourceRetractionRule] = &[
    SourceRetractionRule {
        id: "cleric.ex_faith_domain_ability",
        owner: "Cleric",
        rationale: "Ex-Cleric domain abilities retract unless independently granted by another class.",
        matcher: SourceRetractionMatcher::Prefix("cleric_domain_~_"),
        retracted_when: |pack, draft, domain| {
            if crate::play_queries::cleric_faith::active(draft) {
                return false;
            }
            let name = pack
                .domains
                .values()
                .find(|def| normalized(&def.id) == domain || normalized(&def.name) == domain)
                .map(|def| def.name.as_str())
                .unwrap_or(domain);
            !crate::play_queries::cleric_faith::independent_domain_grant(pack, draft, name)
        },
    },
    SourceRetractionRule {
        id: "druid.oath_or_metal_armor",
        owner: "Druid",
        rationale: "Druid supernatural/class abilities retract while violating metal-armor or oath standing; chassis and proficiencies remain.",
        matcher: SourceRetractionMatcher::AbilitySet {
            prefixes: &["druid_~_"],
            exact: &[
                "nature_sense",
                "wild_empathy",
                "animal_companion",
                "woodland_stride",
                "trackless_step",
                "resist_nature's_lure",
                "venom_immunity",
                "a_thousand_faces",
                "timeless_body",
                "spontaneous_casting",
            ],
            tiered: &[],
            starts_with: &["wild_shape"],
        },
        retracted_when: |_, draft, _| !crate::play_queries::druid_actions::druid_abilities_available(draft),
    },
    SourceRetractionRule {
        id: "spellthief.trickster_trapfinding",
        owner: "Spellthief",
        rationale: "Trickster Spellthief ACF surrenders Trapfinding at character creation.",
        matcher: SourceRetractionMatcher::AbilitySet {
            prefixes: &["spellthief_~_"],
            exact: &[],
            tiered: &["trapfinding"],
            starts_with: &[],
        },
        retracted_when: |_, draft, _| {
            draft
                .spellthief_substitutions
                .contains(&pcgen_core::spelltheft::SpellthiefSubstitution::Trickster)
        },
    },
    SourceRetractionRule {
        id: "dragon_shaman.incompatible_totem",
        owner: "Dragon Shaman",
        rationale: "Dragon Shaman class abilities retract while alignment is incompatible with the chosen dragon totem.",
        matcher: SourceRetractionMatcher::AbilitySet {
            prefixes: &["dragon_shaman_~_", "dragonshaman_~_"],
            exact: &[],
            tiered: &[
                "draconic_aura",
                "draconic_adaptation",
                "draconic_resolve",
                "natural_armor",
                "energy_immunity",
                "touch_of_vitality",
                "commune_with_dragon_spirit",
                "draconic_wings",
                "skill_focus",
            ],
            starts_with: &["breath_weapon"],
        },
        retracted_when: |pack, draft, _| {
            draft.level_in_class("Dragon Shaman") > 0
                && !crate::play_queries::dragon_aura::compatible_totem(pack, draft)
        },
    },
];

/// Returns `true` when an imported class/domain ability entity is retracted by a native standing or ACF rule.
pub(crate) fn source_retracted(pack: &CompiledRulePack, draft: &CharacterDraft, key: &str) -> bool {
    let norm = normalized(key);
    SOURCE_RETRACTION_RULES.iter().any(|rule| {
        rule.matcher
            .extract(&norm)
            .is_some_and(|detail| (rule.retracted_when)(pack, draft, detail))
    })
}

/// Returns `true` when a `domain` entity itself is unavailable due to faith loss without an independent grant.
pub(crate) fn domain_entity_retracted(
    pack: &CompiledRulePack,
    draft: &CharacterDraft,
    entity: &EntityId,
) -> bool {
    entity.entity_type.eq_ignore_ascii_case("domain")
        && !crate::play_queries::cleric_faith::domain_available(pack, draft, &entity.key)
}

/// Retracts a Cleric grant edge on faith loss while preserving shared identities granted by other classes
/// as well as weapon/armor/shield proficiencies.
pub(crate) fn grant_edge_retracted(
    draft: &CharacterDraft,
    source: Option<&EntityId>,
    target: &EntityId,
) -> bool {
    if crate::play_queries::cleric_faith::active(draft) {
        return false;
    }
    let Some(source) = source else {
        return false;
    };
    let source_key = normalized(&source.key);
    let is_cleric_source = source_key == "cleric"
        || source_key
            .strip_prefix("cleric#")
            .is_some_and(|lvl| lvl.parse::<u32>().is_ok());
    if !is_cleric_source {
        return false;
    }
    let kind = target.entity_type.to_ascii_lowercase();
    if matches!(kind.as_str(), "weaponprof" | "armorprof" | "shieldprof") {
        return false;
    }
    !matches!(
        normalized(&target.key).as_str(),
        "weapon_and_armor_proficiency" | "cleric_~_weapon_and_armor_proficiency"
    )
}

// ============================================================================
// 2. Action-Level Native Override Registry
// ============================================================================

#[derive(Clone, Copy)]
pub(crate) enum SourcePattern {
    Exact(&'static [&'static str]),
    StartsWith(&'static [&'static str]),
}

impl SourcePattern {
    fn matches(&self, normalized_key: &str) -> bool {
        match self {
            Self::Exact(keys) => keys.contains(&normalized_key),
            Self::StartsWith(prefixes) => prefixes.iter().any(|p| normalized_key.starts_with(p)),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum TargetFamily {
    /// `AC`, `AC.*`, `COMBAT.AC`, `COMBAT.AC.*`
    ArmorClassAll,
    /// `MOVEADD*`, `AC`, `COMBAT.AC`
    MovementOrBaseAc,
    /// `SAVE*`
    SavingThrows,
    /// `COMBAT.TOHIT.FINESSEABLE`
    FinesseAttack,
}

impl TargetFamily {
    pub(crate) fn matches(self, raw_target: &str) -> bool {
        let upper = raw_target.to_ascii_uppercase();
        match self {
            Self::ArmorClassAll => {
                upper == "AC"
                    || upper == "COMBAT.AC"
                    || upper.starts_with("AC.")
                    || upper.starts_with("COMBAT.AC.")
            }
            Self::MovementOrBaseAc => {
                upper.starts_with("MOVEADD") || upper == "AC" || upper == "COMBAT.AC"
            }
            Self::SavingThrows => upper.starts_with("SAVE"),
            Self::FinesseAttack => upper == "COMBAT.TOHIT.FINESSEABLE",
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) enum ActionIntercept {
    /// Suppresses `Modify` and `ModifyFormula` actions targeting `TargetFamily`.
    Targets(TargetFamily),
    /// Suppresses `ModifyVariable` (when all names match) and `ModifyFormula` (when target matches).
    TurningVariables(&'static [&'static str]),
    /// Suppresses individual variable names inside `ModifyVariable` without dropping sibling targets.
    PerVariableNames(&'static [&'static str]),
    /// Suppresses `Choose`, `Modify`, and `ModifyFormula` when a feat is owned solely via native class slots.
    ChooseAndModifiers,
}

pub(crate) struct ActionOverrideRule {
    pub id: &'static str,
    pub owner: &'static str,
    pub rationale: &'static str,
    pub structural_skip: bool,
    pub source: SourcePattern,
    pub active_when: fn(&CompiledRulePack, &CharacterDraft) -> bool,
    pub intercept: ActionIntercept,
}

fn has_only_class_slot_skill_focus(pack: &CompiledRulePack, draft: &CharacterDraft) -> bool {
    let scout_slots = crate::bonus_feats::scout_bonus_feat_levels(pack);
    let dragon_slots = crate::bonus_feats::dragon_shaman_skill_focus_levels(pack);
    let favored_soul_slots = crate::bonus_feats::favored_soul_deity_weapon_levels(pack);
    let has_class_slot = draft.scout_bonus_feats.iter().any(|(level, record)| {
        scout_slots.contains(level)
            && draft.level_in_class("Scout") >= *level
            && record.feat_name.eq_ignore_ascii_case("Skill Focus")
    }) || draft.dragon_skill_focus.iter().any(|(level, _)| {
        dragon_slots.contains(level) && draft.level_in_class("Dragon Shaman") >= *level
    }) || draft
        .class_play
        .divine
        .favored_soul_alternative_feats
        .iter()
        .any(|(level, record)| {
            favored_soul_slots.contains(level)
                && draft.level_in_class("Favored Soul") >= *level
                && record
                    .acquisition
                    .feat_name
                    .eq_ignore_ascii_case("Skill Focus")
        });
    let has_general_feat = draft.abilities.iter().any(|(_, id)| {
        id.eq_ignore_ascii_case("skill_focus") || id.eq_ignore_ascii_case("Skill Focus")
    });
    has_class_slot && !has_general_feat
}

pub(crate) static ACTION_OVERRIDE_RULES: &[ActionOverrideRule] = &[
    ActionOverrideRule {
        id: "cleric.ex_faith_turning_variables",
        owner: "Cleric",
        rationale: "Turn/Rebuke Undead base variables do not advance from Cleric while faith is inactive.",
        structural_skip: false,
        source: SourcePattern::Exact(&["turn_or_rebuke_undead"]),
        active_when: |_, draft| !crate::play_queries::cleric_faith::active(draft),
        intercept: ActionIntercept::TurningVariables(&["turnlevelbase", "turndamageplusbase"]),
    },
    ActionOverrideRule {
        id: "paladin.standing_turning_variables",
        owner: "Paladin",
        rationale: "Paladin turning contribution is conditional on current standing; sibling classes remain independent.",
        structural_skip: false,
        source: SourcePattern::Exact(&["paladin_~_turn_undead"]),
        active_when: |_, _| true,
        intercept: ActionIntercept::PerVariableNames(&["turnlevelbase", "turndamageplusbase"]),
    },
    ActionOverrideRule {
        id: "dragon_shaman.natural_armor",
        owner: "Dragon Shaman",
        rationale: "Dragon Shaman natural armor bonus is evaluated natively with totem eligibility and stacking.",
        structural_skip: false,
        source: SourcePattern::StartsWith(&[
            "dragon_shaman_~_natural_armor",
            "dragonshaman_~_natural_armor",
        ]),
        active_when: |_, _| true,
        intercept: ActionIntercept::Targets(TargetFamily::ArmorClassAll),
    },
    ActionOverrideRule {
        id: "feat.ascetic_mage_ac",
        owner: "Ascetic Mage",
        rationale: "Ascetic Mage Charisma-to-AC substitution is resolved natively to avoid double-counting Wisdom.",
        structural_skip: false,
        source: SourcePattern::Exact(&["ascetic_mage"]),
        active_when: |_, _| true,
        intercept: ActionIntercept::Targets(TargetFamily::ArmorClassAll),
    },
    ActionOverrideRule {
        id: "feat.slot_scoped_skill_focus",
        owner: "Skill Focus (Class Slots)",
        rationale: "Each native class-slot Skill Focus binds its own skill rather than sharing one imported CHOOSE value.",
        structural_skip: false,
        source: SourcePattern::Exact(&["skill_focus"]),
        active_when: has_only_class_slot_skill_focus,
        intercept: ActionIntercept::ChooseAndModifiers,
    },
    ActionOverrideRule {
        id: "paladin.divine_grace_saves",
        owner: "Paladin",
        rationale: "Divine Grace saving-throw bonus is applied natively with Paladin code-of-conduct standing.",
        structural_skip: false,
        source: SourcePattern::Exact(&["paladin_~_divine_grace"]),
        active_when: |_, draft| draft.level_in_class("Paladin") > 0,
        intercept: ActionIntercept::Targets(TargetFamily::SavingThrows),
    },
    ActionOverrideRule {
        id: "monk.fast_movement_and_ac",
        owner: "Monk",
        rationale: "Monk speed and AC progression are applied natively with armor, shield, and load eligibility.",
        structural_skip: false,
        source: SourcePattern::Exact(&["monk_~_fast_movement", "monk_~_ac_bonus"]),
        active_when: |_, draft| draft.level_in_class("Monk") > 0,
        intercept: ActionIntercept::Targets(TargetFamily::MovementOrBaseAc),
    },
    ActionOverrideRule {
        id: "barbarian.fast_movement",
        owner: "Barbarian",
        rationale: "Barbarian fast movement is applied natively with heavy-armor and load eligibility.",
        structural_skip: false,
        source: SourcePattern::Exact(&["barbarian_~_fast_movement"]),
        active_when: |_, draft| draft.level_in_class("Barbarian") > 0,
        intercept: ActionIntercept::Targets(TargetFamily::MovementOrBaseAc),
    },
    ActionOverrideRule {
        id: "ninja.ac_bonus",
        owner: "Ninja",
        rationale: "Ninja Wisdom-based AC bonus is applied natively with unarmored/unencumbered checks.",
        structural_skip: false,
        source: SourcePattern::Exact(&["ninja_~_ac_bonus"]),
        active_when: |_, draft| draft.level_in_class("Ninja") > 0,
        intercept: ActionIntercept::Targets(TargetFamily::MovementOrBaseAc),
    },
    ActionOverrideRule {
        id: "feat.weapon_finesse_attack",
        owner: "Weapon Finesse",
        rationale: "Weapon Finesse Dexterity substitution and shield ACP penalty are resolved per-attack natively.",
        structural_skip: true,
        source: SourcePattern::Exact(&["weapon_finesse"]),
        active_when: |_, _| true,
        intercept: ActionIntercept::Targets(TargetFamily::FinesseAttack),
    },
];

fn action_target(action: &EffectAction) -> Option<&str> {
    match action {
        EffectAction::Modify { modifier } => Some(modifier.target.as_str()),
        EffectAction::ModifyFormula { target, .. } => Some(target.as_str()),
        _ => None,
    }
}

/// Returns `true` when an entire `EffectAction` is superseded by a non-structural native override rule.
pub(crate) fn action_suppressed(
    pack: &CompiledRulePack,
    draft: &CharacterDraft,
    source_entity: Option<&EntityId>,
    action: &EffectAction,
) -> bool {
    let Some(source) = source_entity else {
        return false;
    };
    let source_key = normalized(&source.key);
    ACTION_OVERRIDE_RULES.iter().any(|rule| {
        if rule.structural_skip
            || !rule.source.matches(&source_key)
            || !(rule.active_when)(pack, draft)
        {
            return false;
        }
        match rule.intercept {
            ActionIntercept::Targets(family) => {
                action_target(action).is_some_and(|target| family.matches(target))
            }
            ActionIntercept::TurningVariables(vars) => match action {
                EffectAction::ModifyVariable { names, .. } => {
                    !names.is_empty()
                        && names
                            .iter()
                            .all(|name| vars.iter().any(|v| name.eq_ignore_ascii_case(v)))
                }
                EffectAction::ModifyFormula { target, .. } => {
                    vars.iter().any(|v| target.eq_ignore_ascii_case(v))
                }
                _ => false,
            },
            ActionIntercept::PerVariableNames(_) => false,
            ActionIntercept::ChooseAndModifiers => matches!(
                action,
                EffectAction::Choose { .. }
                    | EffectAction::Modify { .. }
                    | EffectAction::ModifyFormula { .. }
            ),
        }
    })
}

/// Returns `true` when an individual variable target inside `EffectAction::ModifyVariable` is suppressed.
pub(crate) fn variable_target_suppressed(
    pack: &CompiledRulePack,
    draft: &CharacterDraft,
    source_entity: Option<&EntityId>,
    variable_name: &str,
) -> bool {
    let Some(source) = source_entity else {
        return false;
    };
    let source_key = normalized(&source.key);
    ACTION_OVERRIDE_RULES.iter().any(|rule| {
        !rule.structural_skip
            && rule.source.matches(&source_key)
            && (rule.active_when)(pack, draft)
            && matches!(rule.intercept, ActionIntercept::PerVariableNames(vars) if vars.iter().any(|v| variable_name.eq_ignore_ascii_case(v)))
    })
}

/// Returns `true` when a `Modify` / `ModifyFormula` target is counted as a structural skip.
pub(crate) fn structural_target_suppressed(source_entity: Option<&EntityId>, target: &str) -> bool {
    let Some(source) = source_entity else {
        return false;
    };
    let source_key = normalized(&source.key);
    ACTION_OVERRIDE_RULES.iter().any(|rule| {
        rule.structural_skip
            && rule.source.matches(&source_key)
            && matches!(rule.intercept, ActionIntercept::Targets(family) if family.matches(target))
    })
}

// ============================================================================
// 3. Native Class-Slot Choice Binding Providers
// ============================================================================

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum ChoiceSlotMode {
    /// Emits choices and stops further generic `draft.choices` lookup for this `CHOOSE` effect.
    Exclusive,
    /// Emits class-slot choices while still allowing independent general-feat `draft.choices` bindings.
    Additive,
}

pub(crate) struct ChoiceSlotProvider {
    pub id: &'static str,
    pub owner: &'static str,
    pub rationale: &'static str,
    pub mode: ChoiceSlotMode,
    pub collect: fn(&CompiledRulePack, &CharacterDraft, &EntityId) -> Vec<String>,
}

pub(crate) static CHOICE_SLOT_PROVIDERS: &[ChoiceSlotProvider] = &[
    ChoiceSlotProvider {
        id: "cleric.war_domain_weapon_feats",
        owner: "Cleric (War Domain)",
        rationale: "War domain binds deity's favored weapon to Weapon Focus and Martial Weapon Proficiency.",
        mode: ChoiceSlotMode::Additive,
        collect: |_, draft, entity| {
            crate::play_queries::cleric_war::active_grant(draft)
                .filter(|record| {
                    entity.key == record.focus_feat
                        || record.martial_feat.as_ref() == Some(&entity.key)
                })
                .map(|record| vec![record.weapon.clone()])
                .unwrap_or_default()
        },
    },
    ChoiceSlotProvider {
        id: "scout.rapid_reload",
        owner: "Scout",
        rationale: "Scout bonus-feat Rapid Reload binds its recorded crossbow kind.",
        mode: ChoiceSlotMode::Exclusive,
        collect: |pack, draft, entity| {
            if !entity.key.eq_ignore_ascii_case("rapid_reload") {
                return Vec::new();
            }
            let scout_slots = crate::bonus_feats::scout_bonus_feat_levels(pack);
            draft
                .scout_bonus_feats
                .iter()
                .filter(|(level, _)| {
                    scout_slots.contains(level) && draft.level_in_class("Scout") >= **level
                })
                .filter_map(|(_, record)| match &record.choice {
                    Some(ClassFeatChoice::Crossbow { kind })
                        if record.feat_name.eq_ignore_ascii_case("Rapid Reload") =>
                    {
                        let label = match kind {
                            CrossbowKind::Hand => "Hand",
                            CrossbowKind::Light => "Light",
                            CrossbowKind::Heavy => "Heavy",
                        };
                        Some(format!("Crossbow ({label})"))
                    }
                    _ => None,
                })
                .collect()
        },
    },
    ChoiceSlotProvider {
        id: "hexblade.spell_focus",
        owner: "Hexblade",
        rationale: "Hexblade bonus-feat Spell Focus / Greater Spell Focus binds its chosen school per slot.",
        mode: ChoiceSlotMode::Exclusive,
        collect: |pack, draft, entity| {
            let lower = entity.key.to_ascii_lowercase();
            if !matches!(
                lower.as_str(),
                "spell_focus" | "greater_spell_focus" | "spell focus" | "greater spell focus"
            ) {
                return Vec::new();
            }
            let hexblade_slots = crate::bonus_feats::hexblade_bonus_feat_levels(pack);
            draft
                .hexblade_bonus_feats
                .iter()
                .filter(|(level, record)| {
                    hexblade_slots.contains(level)
                        && draft.level_in_class("Hexblade") >= **level
                        && record.feat_id == entity.key
                })
                .filter_map(|(_, record)| match &record.choice {
                    Some(ClassFeatChoice::School { name }) => Some(name.clone()),
                    _ => None,
                })
                .collect()
        },
    },
    ChoiceSlotProvider {
        id: "knight.weapon_focus_lance",
        owner: "Knight",
        rationale: "Knight mounted bonus feat binds Lance to Weapon Focus.",
        mode: ChoiceSlotMode::Additive,
        collect: |pack, draft, entity| {
            let knight_slots = crate::bonus_feats::knight_bonus_feat_levels(pack);
            let active = entity.key.eq_ignore_ascii_case("weapon_focus")
                && draft.knight_bonus_feats.iter().any(|(level, choice)| {
                    knight_slots.contains(level)
                        && draft.level_in_class("Knight") >= *level
                        && choice.feat == KnightBonusFeat::WeaponFocusLance
                });
            if active {
                vec!["Lance".into()]
            } else {
                Vec::new()
            }
        },
    },
    ChoiceSlotProvider {
        id: "favored_soul.deity_weapon_feats",
        owner: "Favored Soul",
        rationale: "Favored Soul deity weapon feats bind the recorded deity weapon unless replaced by Deity's Favor.",
        mode: ChoiceSlotMode::Additive,
        collect: |pack, draft, entity| {
            if draft.class_play.divine.favored_soul_deitys_favor.is_some() {
                return Vec::new();
            }
            let favored_soul_slots = crate::bonus_feats::favored_soul_deity_weapon_levels(pack);
            draft
                .class_play
                .divine.favored_soul_weapon_feats
                .iter()
                .filter(|(level, record)| {
                    favored_soul_slots.contains(level)
                        && draft.level_in_class("Favored Soul") >= **level
                        && record.feat_id == entity.key
                })
                .map(|(_, record)| record.weapon.clone())
                .collect()
        },
    },
];

/// Seeds pre-loop `skill_focus` choice bindings contributed by native class features.
pub(crate) fn seed_skill_focus_bindings(
    pack: &CompiledRulePack,
    draft: &CharacterDraft,
    choice_bindings: &mut BTreeMap<String, Vec<String>>,
) {
    if crate::play_queries::dragon_aura::compatible_totem(pack, draft) {
        let dragon_slots = crate::bonus_feats::dragon_shaman_skill_focus_levels(pack);
        let skills: Vec<String> = draft
            .dragon_skill_focus
            .iter()
            .filter(|(level, _)| {
                dragon_slots.contains(level) && draft.level_in_class("Dragon Shaman") >= **level
            })
            .map(|(_, skill)| skill.clone())
            .collect();
        if !skills.is_empty() {
            choice_bindings
                .entry("skill_focus".into())
                .or_default()
                .extend(skills);
        }
    }
    let favored_soul_slots = crate::bonus_feats::favored_soul_deity_weapon_levels(pack);
    for (level, record) in &draft.class_play.divine.favored_soul_alternative_feats {
        if favored_soul_slots.contains(level)
            && draft.level_in_class("Favored Soul") >= *level
            && record
                .acquisition
                .feat_name
                .eq_ignore_ascii_case("Skill Focus")
        {
            if let Some(ClassFeatChoice::Skill { name }) = &record.acquisition.choice {
                choice_bindings
                    .entry("skill_focus".into())
                    .or_default()
                    .push(name.clone());
            }
        }
    }
    if draft.level_in_class("Marshal") > 0 {
        choice_bindings
            .entry("skill_focus".into())
            .or_default()
            .push("Diplomacy".into());
    }
}

/// Applies registered native class-slot choice providers, returning `true` when an `Exclusive`
/// provider handled the choice completely and `apply_choose` should return early.
pub(crate) fn apply_native_slot_choices(
    pack: &CompiledRulePack,
    draft: &CharacterDraft,
    source_entity: Option<&EntityId>,
    mut record: impl FnMut(String),
) -> bool {
    let Some(entity) = source_entity else {
        return false;
    };
    for provider in CHOICE_SLOT_PROVIDERS {
        let choices = (provider.collect)(pack, draft, entity);
        if choices.is_empty() {
            continue;
        }
        for choice in choices {
            record(choice);
        }
        if provider.mode == ChoiceSlotMode::Exclusive {
            return true;
        }
    }
    false
}

/// Returns `true` when an additive native choice binding already satisfied `source_entity`,
/// so `apply_choose` must not emit an `unresolved choice` diagnostic when `draft.choices` has no entry.
pub(crate) fn additive_choice_satisfied(
    draft: &CharacterDraft,
    source_entity: Option<&EntityId>,
    choice_bindings: &BTreeMap<String, Vec<String>>,
) -> bool {
    let Some(entity) = source_entity else {
        return false;
    };
    if let Some(record) = crate::play_queries::cleric_war::active_grant(draft) {
        if entity.key == record.focus_feat || record.martial_feat.as_ref() == Some(&entity.key) {
            return true;
        }
    }
    normalized(&entity.key) == "weapon_focus"
        && choice_bindings
            .get("weapon_focus")
            .is_some_and(|choices| !choices.is_empty())
}

/// Lists all registered native override rules for audit and contract testing.
pub fn registered_overrides() -> Vec<NativeOverrideDescriptor> {
    let mut out = Vec::with_capacity(
        SOURCE_RETRACTION_RULES.len() + ACTION_OVERRIDE_RULES.len() + CHOICE_SLOT_PROVIDERS.len(),
    );
    for r in SOURCE_RETRACTION_RULES {
        out.push(NativeOverrideDescriptor {
            id: r.id,
            owner: r.owner,
            phase: OverridePhase::SourceRetraction,
            rationale: r.rationale,
        });
    }
    for r in ACTION_OVERRIDE_RULES {
        out.push(NativeOverrideDescriptor {
            id: r.id,
            owner: r.owner,
            phase: if r.structural_skip {
                OverridePhase::StructuralTargetSkip
            } else {
                OverridePhase::ActionSuppression
            },
            rationale: r.rationale,
        });
    }
    for p in CHOICE_SLOT_PROVIDERS {
        out.push(NativeOverrideDescriptor {
            id: p.id,
            owner: p.owner,
            phase: OverridePhase::ChoiceSlotBinding,
            rationale: p.rationale,
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use pcgen_core::{AdvancementFrame, Provenance};
    use std::collections::BTreeSet;

    #[test]
    fn registry_ids_are_unique_and_documented() {
        let descriptors = registered_overrides();
        assert!(descriptors.len() >= 19);
        let mut seen = BTreeSet::new();
        for d in descriptors {
            assert!(!d.id.trim().is_empty());
            assert!(!d.owner.trim().is_empty());
            assert!(!d.rationale.trim().is_empty());
            assert!(seen.insert(d.id), "duplicate native override id `{}`", d.id);
        }
    }

    #[test]
    fn target_families_match_expected_runtime_targets() {
        assert!(TargetFamily::ArmorClassAll.matches("AC"));
        assert!(TargetFamily::ArmorClassAll.matches("AC.NaturalArmor"));
        assert!(TargetFamily::ArmorClassAll.matches("COMBAT.AC"));
        assert!(TargetFamily::ArmorClassAll.matches("combat.ac.dodge"));
        assert!(!TargetFamily::ArmorClassAll.matches("MOVEADD"));

        assert!(TargetFamily::MovementOrBaseAc.matches("MOVEADD.TYPE.Walk"));
        assert!(TargetFamily::MovementOrBaseAc.matches("AC"));
        assert!(TargetFamily::MovementOrBaseAc.matches("COMBAT.AC"));
        assert!(!TargetFamily::MovementOrBaseAc.matches("AC.NaturalArmor"));

        assert!(TargetFamily::SavingThrows.matches("SAVE.Fortitude"));
        assert!(!TargetFamily::SavingThrows.matches("COMBAT.AC"));

        assert!(TargetFamily::FinesseAttack.matches("COMBAT.TOHIT.FINESSEABLE"));
        assert!(!TargetFamily::FinesseAttack.matches("COMBAT.TOHIT"));
    }

    #[test]
    fn class_gated_action_overrides_respect_class_levels_and_per_variable_scope() {
        let pack = CompiledRulePack::default();
        let mut draft = CharacterDraft::default();
        let monk_speed = EntityId::new("35e", "rsrd", "ability", "Monk ~ Fast Movement");
        let move_mod = EffectAction::ModifyFormula {
            target: "MOVEADD.TYPE.Walk".into(),
            expression: "10".into(),
            bonus_type: None,
            stack_key: None,
            condition: None,
            source: Provenance::new("rsrd", "test"),
        };
        assert!(!action_suppressed(
            &pack,
            &draft,
            Some(&monk_speed),
            &move_mod
        ));
        draft
            .advancement
            .push(AdvancementFrame::single(1, "Monk", 1, 8, 0));
        assert!(action_suppressed(
            &pack,
            &draft,
            Some(&monk_speed),
            &move_mod
        ));

        let paladin_turn = EntityId::new("35e", "rsrd", "ability", "Paladin ~ Turn Undead");
        assert!(variable_target_suppressed(
            &pack,
            &draft,
            Some(&paladin_turn),
            "TurnLevelBase"
        ));
        assert!(!variable_target_suppressed(
            &pack,
            &draft,
            Some(&paladin_turn),
            "UnrelatedPool"
        ));

        let finesse = EntityId::new("35e", "rsrd", "feat", "Weapon Finesse");
        assert!(structural_target_suppressed(
            Some(&finesse),
            "COMBAT.TOHIT.FINESSEABLE"
        ));
    }
}
