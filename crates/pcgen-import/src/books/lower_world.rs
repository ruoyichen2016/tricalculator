//! Lowering passes for domains, deities, equipment, equipment modifiers, templates, and companion mods.

use super::compile::CompileContext;
use super::manifest_schema::BookManifestFile;
use super::supersede::{format_citation, record_provenance, SupersessionRequest};
use crate::error::ImportError;
use pcgen_core::*;
use std::collections::BTreeMap;

pub(super) fn lower_domains(
    pack: &mut CompiledRulePack,
    book: &BookManifestFile,
) -> Result<usize, ImportError> {
    let mut count = 0usize;
    for dom in &book.domains {
        let citation = format_citation(book, dom.page);
        let mut def = DomainDefinition::new(&dom.id, &dom.name);
        def.granted_power = Some(dom.granted_power.clone());
        for (lvl_str, spell_name) in &dom.spells {
            let lvl = lvl_str.parse::<u32>().map_err(|_| {
                ImportError::validation(format!(
                    "{}: invalid domain spell level '{lvl_str}'",
                    dom.id
                ))
            })?;
            def.domain_spells.push(DomainSpell {
                level: lvl,
                name: spell_name.clone(),
            });
            def.spell_list.push(spell_name.clone());
        }
        def.domain_spells.sort_by_key(|s| s.level);
        record_provenance(pack, "domain", &dom.id, &book.id, citation);
        pack.domains.insert(dom.id.clone(), def);
        count += 1;
    }
    Ok(count)
}

pub(super) fn lower_deities(pack: &mut CompiledRulePack, book: &BookManifestFile) -> usize {
    let mut count = 0usize;
    for deity in &book.deities {
        let citation = format_citation(book, deity.page);
        let mut def = DeityDefinition::new(&deity.id, &deity.name);
        def.alignment = Some(deity.alignment.clone());
        def.domains = deity.domains.clone();
        def.favored_weapon = deity.favored_weapon.clone();
        def.pantheon = deity.pantheon.clone();
        def.valid_for_deity = Some(true);
        def.valid_for_follower = Some(true);
        record_provenance(pack, "deity", &deity.id, &book.id, citation);
        pack.deities.insert(deity.id.clone(), def);
        count += 1;
    }
    count
}

pub(super) fn lower_equipment(
    pack: &mut CompiledRulePack,
    ctx: &CompileContext<'_>,
    book: &BookManifestFile,
    badge: &str,
) -> usize {
    let mut count = 0usize;
    for item in &book.equipment {
        let citation = format_citation(book, item.page);
        let already_present = pack.equipment.contains_key(&item.id);
        let Some(resolved) = ctx
            .supersessions
            .resolve(
                pack,
                ctx.legacy_policy,
                SupersessionRequest {
                    book_id: &book.id,
                    edition_badge: badge,
                    kind: "equipment",
                    id: &item.id,
                    name: &item.name,
                    citation: &citation,
                    already_present,
                },
                || item.summary.clone(),
            )
            .into_resolved()
        else {
            continue;
        };

        let mut def = EquipmentDefinition::new(&resolved.effective_id, &resolved.effective_name);
        def.cost_gp = item.cost_gp;
        def.weight_lb = item.weight_lb;
        def.armor_bonus = item.armor_bonus;
        def.max_dex_bonus = item.max_dex_bonus;
        def.armor_check_penalty = item.armor_check_penalty;
        def.arcane_failure_percent = item.arcane_failure_percent;
        def.type_tags = item.type_tags.clone();
        def.damage = item.damage.clone();
        def.crit_mult = item.crit_mult.clone();
        def.crit_range = item.crit_range;
        def.wield = item.wield.clone();
        def.base_item = item.base_item.clone();
        def.slots = item.slots;
        def.slot = item.slot;
        def.proficiency = item.proficiency.clone();
        def.material = item.material.clone();
        def.composition = item.composition.clone();
        def.equipment_mods = item.equipment_mods.clone();
        def.alternate_equipment_mods = item.alternate_equipment_mods.clone();
        let migrated_effects =
            ctx.migrations
                .migrate_effects(&item.effects, &book.edition, ctx.legacy_policy);
        if !migrated_effects.is_empty() {
            pack.entities.push(CompiledEntity {
                id: EntityId::new(ctx.ruleset, &book.id, "equipment", &resolved.effective_id),
                category: EntityCategory::Equipment,
                name: resolved.effective_name.clone(),
                type_tags: def.type_tags.clone(),
                effects: migrated_effects,
                requirements: Vec::new(),
                legacy_tags: Vec::new(),
                unsupported_tags: Vec::new(),
                source: citation.clone(),
                ability_category: None,
                temporary_value: None,
                facts: BTreeMap::new(),
                traits: Default::default(),
                metadata: Default::default(),
            });
        }
        record_provenance(
            pack,
            "equipment",
            &resolved.effective_id,
            &book.id,
            citation,
        );
        pack.equipment.insert(resolved.effective_id, def);
        count += 1;
    }
    count
}

pub(super) fn lower_equipment_modifiers(
    pack: &mut CompiledRulePack,
    ctx: &CompileContext<'_>,
    book: &BookManifestFile,
    badge: &str,
) -> usize {
    let mut count = 0usize;
    for em in &book.equipment_modifiers {
        let citation = format_citation(book, em.page);
        let already_present = pack.equipment_modifiers.contains_key(&em.id);
        let Some(resolved) = ctx
            .supersessions
            .resolve(
                pack,
                ctx.legacy_policy,
                SupersessionRequest {
                    book_id: &book.id,
                    edition_badge: badge,
                    kind: "equipmod",
                    id: &em.id,
                    name: &em.name,
                    citation: &citation,
                    already_present,
                },
                || em.summary.clone(),
            )
            .into_resolved()
        else {
            continue;
        };

        let mut def =
            EquipmentModifierDefinition::new(&resolved.effective_id, &resolved.effective_name);
        def.cost_gp = em.cost_gp;
        def.weight_lb = em.weight_lb;
        def.armor_bonus = em.armor_bonus;
        def.plus = em.plus;
        def.max_dex_bonus_delta = em.max_dex_bonus_delta;
        def.armor_check_penalty_delta = em.armor_check_penalty_delta;
        def.arcane_failure_delta = em.arcane_failure_delta;
        def.type_tags = em.type_tags.clone();
        def.item_types = em.item_types.clone();
        def.armor_types = em.armor_types.clone();
        def.replaces = em.replaces.clone();
        def.charges = em.charges.clone();
        def.summary = em.summary.clone();
        def.traits.spell_resistance = em.spell_resistance.clone();
        def.traits.damage_reduction = em
            .damage_reduction
            .iter()
            .map(|dr| {
                ctx.migrations.migrate_damage_reduction(
                    &dr.to_damage_reduction(),
                    &book.edition,
                    ctx.legacy_policy,
                )
            })
            .collect();
        let migrated_effects =
            ctx.migrations
                .migrate_effects(&em.effects, &book.edition, ctx.legacy_policy);
        let migrated_reqs =
            ctx.migrations
                .migrate_predicates(&em.requirements, &book.edition, ctx.legacy_policy);
        if !migrated_effects.is_empty() || !migrated_reqs.is_empty() {
            pack.entities.push(CompiledEntity {
                id: EntityId::new(ctx.ruleset, &book.id, "equipmod", &resolved.effective_id),
                category: EntityCategory::Equipment,
                name: resolved.effective_name.clone(),
                type_tags: def.type_tags.clone(),
                effects: migrated_effects,
                requirements: migrated_reqs,
                legacy_tags: Vec::new(),
                unsupported_tags: Vec::new(),
                source: citation.clone(),
                ability_category: None,
                temporary_value: None,
                facts: BTreeMap::new(),
                traits: def.traits.clone(),
                metadata: Default::default(),
            });
        }
        record_provenance(pack, "equipmod", &resolved.effective_id, &book.id, citation);
        pack.equipment_modifiers.insert(resolved.effective_id, def);
        count += 1;
    }
    count
}

pub(super) fn lower_templates(
    pack: &mut CompiledRulePack,
    ctx: &CompileContext<'_>,
    book: &BookManifestFile,
    badge: &str,
) -> usize {
    let mut count = 0usize;
    for tmpl in &book.templates {
        let playability = tmpl.playability.unwrap_or(if tmpl.playable == Some(false) {
            RacePlayability::NonPlayable
        } else {
            RacePlayability::Playable
        });
        let citation = format_citation(book, tmpl.page);
        let already_present = pack.templates.contains_key(&tmpl.id);
        let Some(resolved) = ctx
            .supersessions
            .resolve(
                pack,
                ctx.legacy_policy,
                SupersessionRequest {
                    book_id: &book.id,
                    edition_badge: badge,
                    kind: "template",
                    id: &tmpl.id,
                    name: &tmpl.name,
                    citation: &citation,
                    already_present,
                },
                || tmpl.summary.clone(),
            )
            .into_resolved()
        else {
            continue;
        };

        let mut def = TemplateDefinition::new(&resolved.effective_id, &resolved.effective_name);
        def.kind = tmpl.kind;
        def.playability = playability;
        def.level_adjustment = match playability {
            RacePlayability::NonPlayable => None,
            _ => tmpl.level_adjustment,
        };
        def.ability_adjustments = tmpl.ability_adjustments.clone();
        def.cr_adjustment = tmpl.cr_adjustment;
        def.racial_hd = tmpl.racial_hd;
        def.type_override = tmpl.type_override.clone();
        def.type_rewrite = tmpl.type_rewrite.clone();
        def.ability_rules = tmpl.ability_rules.clone();
        def.size_transform = tmpl.size_transform.clone();
        def.hit_die_transform = tmpl.hit_die_transform;
        def.movement_transforms = tmpl.movement_transforms.clone();
        def.cr_formula_hint = tmpl.cr_formula_hint.clone();
        def.requires_living = tmpl.requires_living;
        def.allowed_base_types = tmpl.allowed_base_types.clone();
        def.summary = tmpl.summary.clone();
        def.type_tags = tmpl.type_tags.clone();
        def.hit_die_override = tmpl.hit_die_override.clone();
        def.add_levels = tmpl.add_levels.clone();
        def.stat_minimums = tmpl.stat_minimums.clone();
        def.traits.race_type = tmpl
            .type_rewrite
            .clone()
            .or_else(|| tmpl.type_override.clone());
        def.traits.subtypes = tmpl.subtypes.clone();
        def.traits.vision = tmpl.vision.clone();
        def.traits.spell_resistance = tmpl
            .spell_resistance
            .as_deref()
            .map(|sr| pcgen_ir::formula::normalize_pcgen_formula(sr, None));
        def.traits.natural_attacks = tmpl.natural_attacks.clone();
        def.traits.damage_reduction = tmpl
            .damage_reduction
            .iter()
            .map(|dr| {
                ctx.migrations.migrate_damage_reduction(
                    &dr.to_damage_reduction(),
                    &book.edition,
                    ctx.legacy_policy,
                )
            })
            .collect();

        let mut effects =
            ctx.migrations
                .migrate_effects(&tmpl.effects, &book.edition, ctx.legacy_policy);
        let mut emitted_stat_deltas = std::collections::BTreeSet::new();
        for (stat, adj) in &tmpl.ability_adjustments {
            if *adj != 0 {
                let upper = stat.trim().to_ascii_uppercase();
                emitted_stat_deltas.insert(upper.clone());
                effects.push(Effect {
                    phase: EffectPhase::Template,
                    condition: None,
                    action: EffectAction::Modify {
                        modifier: Modifier::add(format!("STAT.{upper}"), *adj).with_source(
                            Provenance::new(
                                &citation,
                                format!("{} ability adjustment", resolved.effective_name),
                            ),
                        ),
                    },
                    source: Provenance::new(
                        &citation,
                        format!("{} template", resolved.effective_name),
                    ),
                });
            }
        }
        for (stat, rule) in &tmpl.ability_rules {
            if let AbilityRule::Delta(adj) = *rule {
                let upper = stat.trim().to_ascii_uppercase();
                if adj != 0 && emitted_stat_deltas.insert(upper.clone()) {
                    effects.push(Effect {
                        phase: EffectPhase::Template,
                        condition: None,
                        action: EffectAction::Modify {
                            modifier: Modifier::add(format!("STAT.{upper}"), adj).with_source(
                                Provenance::new(
                                    &citation,
                                    format!("{} ability adjustment", resolved.effective_name),
                                ),
                            ),
                        },
                        source: Provenance::new(
                            &citation,
                            format!("{} template", resolved.effective_name),
                        ),
                    });
                }
            }
        }

        let entity = CompiledEntity {
            id: EntityId::new(ctx.ruleset, &book.id, "template", &resolved.effective_id),
            category: EntityCategory::Template,
            name: resolved.effective_name.clone(),
            type_tags: def.type_tags.clone(),
            effects,
            requirements: ctx.migrations.migrate_predicates(
                &tmpl.requirements,
                &book.edition,
                ctx.legacy_policy,
            ),
            legacy_tags: Vec::new(),
            unsupported_tags: Vec::new(),
            source: citation.clone(),
            ability_category: None,
            temporary_value: None,
            facts: BTreeMap::new(),
            traits: def.traits.clone(),
            metadata: Default::default(),
        };

        record_provenance(pack, "template", &resolved.effective_id, &book.id, citation);
        pack.templates.insert(resolved.effective_id, def);
        pack.entities.push(entity);
        count += 1;
    }
    count
}

pub(super) fn lower_companion_mods(
    pack: &mut CompiledRulePack,
    ctx: &CompileContext<'_>,
    book: &BookManifestFile,
) -> usize {
    let mut count = 0usize;
    for cm in &book.companion_mods {
        let citation = format_citation(book, cm.page);
        let mut def = CompanionModDefinition::new(&cm.id, &cm.companion_type);
        def.master_variable = cm.master_variable.clone();
        def.master_level = cm.master_level;
        def.hit_dice_bonus = cm.hit_dice_bonus;
        def.spell_resistance = cm.spell_resistance.clone();
        def.abilities = cm.abilities.clone();
        def.race_names = cm.races.clone();
        def.traits.vision = cm.vision.clone();
        def.traits.natural_attacks = cm.natural_attacks.clone();
        def.traits.damage_reduction = cm
            .damage_reduction
            .iter()
            .map(|dr| {
                ctx.migrations.migrate_damage_reduction(
                    &dr.to_damage_reduction(),
                    &book.edition,
                    ctx.legacy_policy,
                )
            })
            .collect();
        def.bonuses = cm.bonuses.clone();

        pack.entity_books
            .entry(format!("companion_mod:{}", cm.id))
            .or_insert_with(|| book.id.clone());
        pack.entity_citations
            .entry(format!("companion_mod:{}", cm.id))
            .or_insert(citation);
        pack.companion_mods
            .entry(cm.id.clone())
            .or_default()
            .push(def);
        count += 1;
    }
    count
}
