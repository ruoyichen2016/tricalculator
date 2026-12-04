//! Stage 6: Typed bonus aggregation (class features, spells, auras, forms, encounter state) and Armor Class.

use super::super::Engine;
use super::core_stats::{CoreStatsContext, EquipmentDefenseContext};
use crate::bonuses::{BonusGroup, BonusPolicy};
use crate::draft::CharacterDraft;
use crate::effects::{EffectState, TypedBonus};
use pcgen_core::domain::EquipmentDefinition;
use std::collections::BTreeMap;

pub(super) struct ArmorClassSummary {
    pub(super) armor_class: i32,
    pub(super) touch_ac: i32,
    pub(super) flat_footed_ac: i32,
}

pub(super) struct TypedBonusContext<'a> {
    pub(super) draft: &'a CharacterDraft,
    pub(super) effect_state: &'a EffectState,
    pub(super) stats: &'a BTreeMap<String, i32>,
    pub(super) equipment: &'a [EquipmentDefinition],
    pub(super) all_spell_typed_bonuses: &'a [TypedBonus],
    pub(super) against_spell: bool,
    pub(super) elemental_mastery: bool,
    pub(super) spirit_form: bool,
    pub(super) running_denies_dex: bool,
}

impl Engine {
    /// Assemble all typed bonuses from effects, native class features, bonus feats,
    /// spells, auras, alternate forms, and encounter states in deterministic precedence order.
    pub(super) fn collect_all_typed_bonuses(&self, ctx: &TypedBonusContext<'_>) -> Vec<TypedBonus> {
        let mut all_typed_bonuses = ctx.effect_state.typed_bonuses.clone();
        self.push_draconic_and_class_skill_bonuses(ctx, &mut all_typed_bonuses);
        push_spell_save_and_prepared_bonuses(ctx, &mut all_typed_bonuses);
        self.push_stealth_and_bonus_feat_bonuses(ctx, &mut all_typed_bonuses);
        self.push_aura_divine_and_druid_bonuses(ctx, &mut all_typed_bonuses);
        apply_form_and_encounter_bonus_overrides(ctx, &mut all_typed_bonuses);
        all_typed_bonuses
    }

    fn push_draconic_and_class_skill_bonuses(
        &self,
        ctx: &TypedBonusContext<'_>,
        all_typed_bonuses: &mut Vec<TypedBonus>,
    ) {
        let draft = ctx.draft;
        let dragon_level = draft.level_in_class("Dragon Shaman");
        if dragon_level >= 7
            && crate::play_queries::dragon_aura::compatible_totem(&self.pack, draft)
        {
            all_typed_bonuses.push(TypedBonus {
                target: "AC".into(),
                value: (1 + (dragon_level - 7) / 5).min(3) as i32,
                bonus_type: Some("NaturalArmor".into()),
                stack_key: Some("stack".into()),
            });
        }
        all_typed_bonuses.extend(crate::play_queries::dragon_aura::skill_bonuses(
            &self.pack, draft,
        ));
        if crate::play_queries::dragon_aura::compatible_totem(self.pack(), draft) {
            let dragon_slots = crate::bonus_feats::dragon_shaman_skill_focus_levels(self.pack());
            for (level, skill) in &draft.dragon_skill_focus {
                if dragon_slots.contains(level) && draft.level_in_class("Dragon Shaman") >= *level {
                    all_typed_bonuses.push(TypedBonus {
                        target: format!("SKILL.{skill}"),
                        value: 3,
                        bonus_type: None,
                        stack_key: Some(format!("native_dragon_skill_focus_{skill}")),
                    });
                }
            }
        }
        all_typed_bonuses.extend(crate::play_queries::spellthief::spellskill_bonuses(draft));
        all_typed_bonuses.extend(crate::play_queries::native_powers::skill_bonuses(
            &draft.class_play,
        ));
        all_typed_bonuses.extend(crate::play_queries::native_powers::attack_bonuses(
            &draft.class_play,
        ));
        all_typed_bonuses.extend(crate::play_queries::samurai::skill_bonuses(draft));
        all_typed_bonuses.extend(crate::play_queries::warlock_skill_invocations::bonuses(
            draft,
            *ctx.stats.get("CHA").unwrap_or(&10),
        ));
        let grace = crate::play_queries::swashbuckler::grace(draft, ctx.equipment);
        if grace > 0 {
            all_typed_bonuses.push(TypedBonus {
                target: "SAVE.Reflex".into(),
                value: grace,
                bonus_type: Some("Competence".into()),
                stack_key: None,
            });
        }
    }

    fn push_stealth_and_bonus_feat_bonuses(
        &self,
        ctx: &TypedBonusContext<'_>,
        all_typed_bonuses: &mut Vec<TypedBonus>,
    ) {
        let draft = ctx.draft;
        let acrobatics = crate::play_queries::ninja::acrobatics(draft);
        let ki_will =
            crate::play_queries::ninja_ki::will_bonus(draft, *ctx.stats.get("WIS").unwrap_or(&10));
        if ki_will > 0 {
            all_typed_bonuses.push(TypedBonus {
                target: "SAVE.Will".into(),
                value: ki_will,
                bonus_type: None,
                stack_key: Some("native_ninja_ki_will".into()),
            });
        }
        if acrobatics > 0 {
            for skill in ["Climb", "Jump", "Tumble"] {
                all_typed_bonuses.push(TypedBonus {
                    target: format!("SKILL.{skill}"),
                    value: acrobatics,
                    bonus_type: None,
                    stack_key: Some("native_ninja_acrobatics".into()),
                });
            }
        }
        let scout_slots = crate::bonus_feats::scout_bonus_feat_levels(self.pack());
        for (level, record) in &draft.scout_bonus_feats {
            if scout_slots.contains(level)
                && draft.level_in_class("Scout") >= *level
                && record.feat_name.eq_ignore_ascii_case("Skill Focus")
            {
                if let Some(pcgen_core::tactics::ClassFeatChoice::Skill { name }) = &record.choice {
                    all_typed_bonuses.push(TypedBonus {
                        target: format!("SKILL.{name}"),
                        value: 3,
                        bonus_type: None,
                        stack_key: Some(format!("native_scout_skill_focus_{name}")),
                    });
                }
            }
        }
        let favored_soul_slots = crate::bonus_feats::favored_soul_deity_weapon_levels(self.pack());
        for (level, record) in &draft.class_play.divine.favored_soul_alternative_feats {
            if favored_soul_slots.contains(level)
                && draft.level_in_class("Favored Soul") >= *level
                && record
                    .acquisition
                    .feat_name
                    .eq_ignore_ascii_case("Skill Focus")
            {
                if let Some(pcgen_core::tactics::ClassFeatChoice::Skill { name }) =
                    &record.acquisition.choice
                {
                    all_typed_bonuses.push(TypedBonus {
                        target: format!("SKILL.{name}"),
                        value: 3,
                        bonus_type: None,
                        stack_key: Some(format!("native_favored_soul_skill_focus_{name}")),
                    });
                }
            }
        }
        let battle_fortitude = crate::play_queries::scout::battle_fortitude(draft, ctx.equipment);
        let skirmish_ac = crate::play_queries::scout::skirmish_ac(draft, ctx.equipment);
        if skirmish_ac > 0 {
            all_typed_bonuses.push(TypedBonus {
                target: "COMBAT.AC".into(),
                value: skirmish_ac,
                bonus_type: Some("Competence".into()),
                stack_key: None,
            });
        }
        if battle_fortitude > 0 {
            for target in ["SAVE.Fortitude", "INITIATIVE"] {
                all_typed_bonuses.push(TypedBonus {
                    target: target.into(),
                    value: battle_fortitude,
                    bonus_type: Some("Competence".into()),
                    stack_key: None,
                });
            }
        }
    }

    fn push_aura_divine_and_druid_bonuses(
        &self,
        ctx: &TypedBonusContext<'_>,
        all_typed_bonuses: &mut Vec<TypedBonus>,
    ) {
        let draft = ctx.draft;
        if crate::play_queries::bard_greatness::active(&draft.class_play, "self") {
            all_typed_bonuses.push(TypedBonus {
                target: "SAVE.Fortitude".into(),
                value: 1,
                bonus_type: Some("Competence".into()),
                stack_key: None,
            });
        }
        // CPsi p.16: Initiative Boost is extraordinary and has no focus cost.
        // "Intelligence bonus" supplies no negative contribution for low INT.
        if draft.level_in_class("Lurk") >= 6 {
            let intellect = ctx.stats.get("INT").copied().unwrap_or(10);
            let bonus = (intellect - 10).div_euclid(2).max(0);
            if bonus > 0 {
                all_typed_bonuses.push(TypedBonus {
                    target: "INITIATIVE".into(),
                    value: bonus,
                    bonus_type: None,
                    stack_key: Some("native_lurk_initiative_boost".into()),
                });
            }
        }
        all_typed_bonuses.extend(crate::play_queries::divine_mind::basic_aura_self_bonuses(
            &self.pack, draft,
        ));
        let divine_grace = crate::play_queries::paladin::divine_grace_bonus(
            draft,
            *ctx.stats.get("CHA").unwrap_or(&10),
        );
        if divine_grace > 0 {
            all_typed_bonuses.push(TypedBonus {
                target: "SAVE.Fortitude,Reflex,Will".into(),
                value: divine_grace,
                bonus_type: None,
                stack_key: Some("native_divine_grace".into()),
            });
        }
        let monk_ac = unarmored_class_armor_class_bonus(
            draft,
            ctx.equipment,
            *ctx.stats.get("WIS").unwrap_or(&10),
            *ctx.stats.get("CHA").unwrap_or(&10),
            self.selected_class_pair_feat(draft, "Ascetic Mage"),
        );
        if monk_ac > 0 {
            all_typed_bonuses.push(TypedBonus {
                target: "COMBAT.AC".into(),
                value: monk_ac,
                bonus_type: None,
                stack_key: Some("native_monk_ninja_ac".into()),
            });
        }
        let faces_bonus = crate::play_queries::druid_actions::thousand_faces_disguise_bonus(draft);
        if faces_bonus > 0 {
            all_typed_bonuses.push(TypedBonus {
                target: "SKILL.Disguise".into(),
                value: faces_bonus,
                bonus_type: None,
                stack_key: Some("druid_thousand_faces".into()),
            });
        }
        if let Some(movement) = crate::play_queries::druid_actions::shape_movement(draft) {
            for (mode, skill) in [("swim", "Swim"), ("climb", "Climb")] {
                if movement.get(mode).is_some_and(|speed| *speed > 0) {
                    all_typed_bonuses.push(TypedBonus {
                        target: format!("SKILL.{skill}"),
                        value: 8,
                        bonus_type: Some("Racial".into()),
                        stack_key: None,
                    });
                }
            }
        }
    }
}

fn push_spell_save_and_prepared_bonuses(
    ctx: &TypedBonusContext<'_>,
    all_typed_bonuses: &mut Vec<TypedBonus>,
) {
    let draft = ctx.draft;
    if ctx.against_spell
        && !draft
            .class_play
            .combat
            .tactics
            .spellthief_supernatural_suppressed
    {
        let bonus = match draft.level_in_class("Spellthief") {
            0..=1 => 0,
            2..=10 => 1,
            11..=19 => 2,
            _ => 3,
        };
        if bonus > 0 {
            for save in ["Fortitude", "Reflex", "Will"] {
                all_typed_bonuses.push(TypedBonus {
                    target: format!("SAVE.{save}"),
                    value: bonus,
                    bonus_type: Some("Competence".into()),
                    stack_key: None,
                });
            }
        }
    }
    all_typed_bonuses.extend(ctx.all_spell_typed_bonuses.iter().cloned());
    if ctx.elemental_mastery
        && draft.level_in_class("Wu Jen") >= 6
        && draft.wu_jen_elemental_mastery.is_some()
    {
        for save in ["Fortitude", "Reflex", "Will"] {
            all_typed_bonuses.push(TypedBonus {
                target: format!("SAVE.{save}"),
                value: 2,
                bonus_type: Some("Competence".into()),
                stack_key: None,
            });
        }
    }
}

fn apply_form_and_encounter_bonus_overrides(
    ctx: &TypedBonusContext<'_>,
    all_typed_bonuses: &mut Vec<TypedBonus>,
) {
    let draft = ctx.draft;
    if let Some(anatomy) = crate::play_queries::druid_actions::active_shape(draft)
        .and_then(|shape| shape.form.anatomy.as_ref())
    {
        // Replace the intrinsic natural-armor group; retain separately
        // typed enhancement modifiers to natural armor.
        all_typed_bonuses.retain(|bonus| {
            let kind = bonus
                .bonus_type
                .as_deref()
                .unwrap_or("")
                .to_ascii_lowercase()
                .replace([' ', '_'], "");
            !matches!(kind.as_str(), "natural" | "naturalarmor")
        });
        all_typed_bonuses.push(TypedBonus {
            target: "AC".into(),
            value: anatomy.natural_armor as i32,
            bonus_type: Some("NaturalArmor".into()),
            stack_key: None,
        });
    }
    if let Some(rage) = &draft.class_play.scene.encounter.rage {
        all_typed_bonuses.push(TypedBonus {
            target: "SAVE.Will".into(),
            value: rage.will_bonus,
            bonus_type: Some("Morale".into()),
            stack_key: None,
        });
    }
    if let Some(c) = draft
        .class_play
        .combat
        .tactics
        .fighting
        .as_ref()
        .filter(|c| {
            crate::play_queries::knight_defense::lawful(draft)
                && c.expires > draft.class_play.scene.encounter.seconds
        })
    {
        all_typed_bonuses.push(TypedBonus {
            target: "SAVE.Will".into(),
            value: c.bonus,
            bonus_type: Some("Morale".into()),
            stack_key: None,
        });
    }
    if ctx.spirit_form {
        // Remove only AC bonuses: unrelated armor-typed skill/save effects
        // must not disappear. Explicit force armor/shields remain separate.
        all_typed_bonuses.retain(|bonus| {
            if !bonus.target.eq_ignore_ascii_case("AC")
                && !bonus.target.eq_ignore_ascii_case("COMBAT.AC")
            {
                return true;
            }
            let kind = bonus
                .bonus_type
                .as_deref()
                .unwrap_or("")
                .to_ascii_lowercase()
                .replace([' ', '_'], "");
            bonus.value <= 0
                || kind.contains("force")
                || !(kind.contains("armor") || kind.contains("natural") || kind.contains("shield"))
        });
        let charisma = (*ctx.stats.get("CHA").unwrap_or(&10) - 10)
            .div_euclid(2)
            .max(1);
        all_typed_bonuses.push(TypedBonus {
            target: "AC".into(),
            value: charisma,
            bonus_type: Some("Deflection".into()),
            stack_key: None,
        });
    }
    if ctx.running_denies_dex {
        all_typed_bonuses.retain(|bonus| {
            !bonus
                .bonus_type
                .as_deref()
                .unwrap_or("")
                .to_ascii_lowercase()
                .contains("dodge")
        });
    }
}

pub(super) fn can_retain_dex_flat_footed(
    draft: &CharacterDraft,
    effect_state: &EffectState,
) -> bool {
    let uncanny_dodge = draft.level_in_class("Barbarian") >= 2
        || draft.level_in_class("Rogue") >= 4
        || draft.level_in_class("Scout") >= 2
        || effect_state.active_abilities.iter().any(|ability| {
            let ability = ability.to_ascii_lowercase();
            ability.contains("retain_dex") || ability.contains("uncanny_dodge")
        });
    let unable_to_retain_dex = draft
        .class_play
        .scene
        .actors
        .get("self")
        .is_some_and(|actor| actor.dead || actor.unconscious)
        || draft
            .class_play
            .scene
            .protections
            .get("self")
            .is_some_and(|protection| protection.helpless)
        || ["immobilized", "helpless", "paralyzed", "bound", "stunned"]
            .iter()
            .any(|condition| {
                crate::play_queries::combat::condition(&draft.class_play, "self", condition)
            });
    uncanny_dodge && !unable_to_retain_dex
}

pub(super) fn compute_armor_class(
    draft: &CharacterDraft,
    core: &CoreStatsContext,
    defense: &EquipmentDefenseContext,
    all_typed_bonuses: &[TypedBonus],
    retain_dex_flat_footed: bool,
) -> ArmorClassSummary {
    let (mut effect_ac, mut effect_touch, mut effect_flat) = ac_bonus_components(all_typed_bonuses);
    let positive_shields = all_typed_bonuses
        .iter()
        .filter(|bonus| {
            bonus.value > 0
                && bonus
                    .bonus_type
                    .as_deref()
                    .is_some_and(|kind| kind.eq_ignore_ascii_case("shield"))
        })
        .cloned()
        .collect::<Vec<_>>();
    let (typed_shield, _, _) = ac_bonus_components(&positive_shields);
    let overlap = defense.shield_bonus.max(0).min(typed_shield.max(0));
    effect_ac -= overlap;
    effect_flat -= overlap;
    if crate::play_queries::native_charge::active(&draft.class_play) {
        effect_ac -= 2;
        effect_touch -= 2;
        effect_flat -= 2;
    }
    if draft.class_play.scene.encounter.rage.is_some() {
        effect_ac -= 2;
        effect_touch -= 2;
        effect_flat -= 2;
    }
    let armor_class = 10
        + defense.armor_bonus
        + defense.shield_bonus
        + defense.dex_bonus
        + core.size_modifier
        + effect_ac;
    let touch_ac =
        10 + if defense.running_denies_dex {
            core.dex_mod.min(0)
        } else {
            core.dex_mod
        } + core.size_modifier
            + effect_touch;
    let flat_footed_dex = if retain_dex_flat_footed {
        defense.dex_bonus
    } else {
        defense.dex_bonus.min(0)
    };
    let flat_footed_ac = 10
        + defense.armor_bonus
        + defense.shield_bonus
        + flat_footed_dex
        + core.size_modifier
        + effect_flat;
    ArmorClassSummary {
        armor_class,
        touch_ac,
        flat_footed_ac,
    }
}

fn unarmored_class_armor_class_bonus(
    draft: &CharacterDraft,
    equipment: &[EquipmentDefinition],
    wisdom: i32,
    charisma: i32,
    ascetic_mage: bool,
) -> i32 {
    // CAd Ninja AC explicitly does not stack with Monk AC. Select the
    // greater complete class contribution rather than adding Wisdom twice.
    let monk = draft.level_in_class("Monk");
    let monk_ac_level = monk.saturating_add(if ascetic_mage && monk > 0 {
        draft.level_in_class("Sorcerer")
    } else {
        0
    });
    let level = monk_ac_level.max(draft.level_in_class("Ninja"));
    if level == 0
        || draft
            .class_play
            .combat
            .land_movement
            .as_ref()
            .is_some_and(|context| context.load != pcgen_core::movement::LoadCategory::Light)
        || equipment.iter().any(|item| {
            item.type_tags
                .iter()
                .any(|tag| tag.eq_ignore_ascii_case("Armor") || tag.eq_ignore_ascii_case("Shield"))
                && !item.location.as_deref().is_some_and(|location| {
                    location.eq_ignore_ascii_case("Carried")
                        || location.eq_ignore_ascii_case("Not Carried")
                })
        })
        || draft
            .class_play
            .scene
            .actors
            .get("self")
            .is_some_and(|actor| actor.dead || actor.unconscious)
        || draft
            .class_play
            .scene
            .protections
            .get("self")
            .is_some_and(|protection| protection.helpless)
        || ["immobilized", "helpless", "paralyzed", "bound"]
            .iter()
            .any(|condition| {
                crate::play_queries::combat::condition(&draft.class_play, "self", condition)
            })
    {
        return 0;
    }
    let ability = if ascetic_mage { charisma } else { wisdom };
    (ability - 10).div_euclid(2).max(0) + (level.min(20) / 5) as i32
}

pub(crate) fn save_bonus_components(bonus: &TypedBonus) -> Vec<String> {
    let upper = bonus.target.to_ascii_uppercase();
    if !upper.starts_with("SAVE") {
        return Vec::new();
    }
    let body = bonus
        .target
        .split_once('.')
        .map(|(_, body)| body)
        .unwrap_or("");
    body.split([',', '|'])
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .map(|part| {
            let name = part.rsplit('.').next().unwrap_or(part).trim();
            let mut chars = name.chars();
            match chars.next() {
                Some(first) => {
                    first.to_ascii_uppercase().to_string() + &chars.as_str().to_ascii_lowercase()
                }
                None => String::new(),
            }
        })
        .filter(|part| !part.is_empty())
        .collect()
}

pub(crate) fn skill_bonus_components(bonus: &TypedBonus) -> Vec<String> {
    let upper = bonus.target.to_ascii_uppercase();
    if !upper.starts_with("SKILL") {
        return Vec::new();
    }
    let body = bonus
        .target
        .split_once('.')
        .map(|(_, body)| body)
        .unwrap_or("");
    body.split([',', '|'])
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .map(str::to_string)
        .collect()
}

pub(crate) fn attack_bonus_targets(bonus: &TypedBonus) -> Vec<String> {
    // Equivalent generic attack aliases must compete in one typed stack.
    let upper = match bonus.target.to_ascii_uppercase().as_str() {
        "COMBAT.TOHIT" => "TOHIT".to_string(),
        "COMBAT.TOHIT.MELEE" => "TOHIT.MELEE".to_string(),
        "COMBAT.TOHIT.RANGED" => "TOHIT.RANGED".to_string(),
        other => other.to_string(),
    };
    if upper.contains("TOHIT")
        || upper.starts_with("WEAPON")
        || upper.starts_with("ATTACK")
        || upper.starts_with("COMBAT.ATTACK")
    {
        vec![upper]
    } else {
        Vec::new()
    }
}

pub(crate) fn ac_bonus_components(bonuses: &[TypedBonus]) -> (i32, i32, i32) {
    let mut groups: BTreeMap<String, (String, BonusGroup)> = BTreeMap::new();
    for bonus in bonuses {
        let upper = bonus.target.to_ascii_uppercase();
        if upper != "AC" && upper != "COMBAT.AC" {
            continue;
        }
        let bonus_type = bonus
            .bonus_type
            .as_deref()
            .unwrap_or("")
            .to_ascii_lowercase();
        let policy = BonusPolicy::of(bonus.stack_key.as_deref(), &bonus_type);
        let group_key = policy.group(&bonus_type);
        groups
            .entry(group_key)
            .or_insert_with(|| (bonus_type.clone(), BonusGroup::default()))
            .1
            .add(policy, bonus.value);
    }

    let mut armor_class = 0;
    let mut touch_ac = 0;
    let mut flat_footed_ac = 0;
    for (bonus_type, group) in groups.into_values() {
        let value = group.total();
        if bonus_type.contains("armor")
            || bonus_type.contains("shield")
            || bonus_type.contains("natural")
        {
            armor_class += value;
            flat_footed_ac += value;
        } else if bonus_type.contains("dodge") {
            armor_class += value;
            touch_ac += value;
        } else {
            armor_class += value;
            touch_ac += value;
            flat_footed_ac += value;
        }
    }
    (armor_class, touch_ac, flat_footed_ac)
}
