//! Pure-Rust PF1 rule-pack projection from an inclusive `CompiledRulePack`.
//!
//! Enables `pcgen-engine-cases` tests (which do not depend on `pcgen-import`) to construct
//! pure PF1 (`pf1_crb` + `pf1_advanced`) and PF1-preferred hybrid packs directly from the
//! compiled `bahamut_inclusive` workspace pack while preserving exact compiled entities,
//! `SlotTree`s, `MagicTrackIR`s, lifted class skills, and built-in `RuleLens`es.

use pcgen_core::coords::{LensId, ScalingTrackId};
use pcgen_core::{CompiledEntity, CompiledRulePack, EffectAction, EntityCategory, EntityId};
use std::collections::BTreeMap;

const PF1_SUFFIX: &str = " (PF1)";
const PF1_KEY_SUFFIX: &str = "_(pf1)";

fn is_pf1_book(book_id: &str) -> bool {
    book_id == "pf1_crb" || book_id == "pf1_advanced"
}

fn strip_pf1_suffix(value: &str) -> String {
    value
        .strip_suffix(PF1_SUFFIX)
        .or_else(|| value.strip_suffix(PF1_KEY_SUFFIX))
        .map_or_else(|| value.to_string(), ToString::to_string)
}

fn is_owned_pf1_entry(pack: &CompiledRulePack, kind: &str, key: &str) -> bool {
    pack.entity_books
        .get(&format!("{kind}:{key}"))
        .is_some_and(|book| is_pf1_book(book))
}

fn strip_pf1_formula_suffix(raw: &str) -> String {
    raw.replace("_20_28pf1_29", "")
        .replace("_20_28PF1_29", "")
        .replace("_PF1", "")
        .replace(" (PF1)", "")
}

fn canonicalize_pf1_entity(entity: &CompiledEntity) -> CompiledEntity {
    let mut cloned = entity.clone();
    let canonical_key = strip_pf1_suffix(&cloned.id.key);
    let canonical_name = strip_pf1_suffix(&cloned.name);
    cloned.id = EntityId::new(
        &cloned.id.ruleset,
        &cloned.id.source,
        &cloned.id.entity_type,
        canonical_key,
    );
    cloned.name = canonical_name;
    for effect in &mut cloned.effects {
        match &mut effect.action {
            EffectAction::ModifyFormula {
                target, expression, ..
            } => {
                *target = strip_pf1_formula_suffix(target);
                *expression = strip_pf1_formula_suffix(expression);
            }
            EffectAction::ModifyVariable {
                names, expression, ..
            } => {
                for name in names.iter_mut() {
                    *name = strip_pf1_formula_suffix(name);
                }
                *expression = strip_pf1_formula_suffix(expression);
            }
            _ => {}
        }
    }
    cloned
}

fn project_classes(
    source: &CompiledRulePack,
    out: &mut CompiledRulePack,
    include_35e_hybrid: bool,
) {
    if include_35e_hybrid {
        out.classes = source.classes.clone();
        out.progressions = source.progressions.clone();
        out.slot_trees = source.slot_trees.clone();
        out.magic_tracks = source.magic_tracks.clone();
        out.lifted_class_skills = source.lifted_class_skills.clone();
    }

    for (raw_id, class_def) in &source.classes {
        if !is_owned_pf1_entry(source, "class", raw_id) {
            continue;
        }
        let canonical = strip_pf1_suffix(raw_id);
        let mut promoted = class_def.clone();
        promoted.id = canonical.clone();
        promoted.name = strip_pf1_suffix(&promoted.name);
        promoted.serves_as = None;
        if raw_id != &canonical {
            out.classes.remove(raw_id);
            out.progressions.remove(raw_id);
            out.slot_trees.remove(raw_id);
            out.magic_tracks.remove(raw_id);
            out.lifted_class_skills.remove(raw_id);
        }
        out.classes.insert(canonical.clone(), promoted);
        if let Some(prog) = source.progressions.get(raw_id) {
            out.progressions.insert(canonical.clone(), prog.clone());
        }
        if let Some(tree) = source.slot_trees.get(raw_id) {
            let mut next_tree = tree.clone();
            next_tree.class_id = canonical.clone();
            for node in next_tree.nodes.values_mut() {
                if let pcgen_core::slot_algebra::SlotPayload::MagicTrack(spec) = &mut node.payload {
                    spec.track_key = spec
                        .track_key
                        .strip_suffix("_pf1")
                        .map_or_else(|| spec.track_key.clone(), ToString::to_string);
                    spec.spell_list_id = strip_pf1_suffix(&spec.spell_list_id);
                    spec.table_level_track = ScalingTrackId::magic_table_level(&spec.track_key);
                    spec.caster_level_track = ScalingTrackId::magic_caster_level(&spec.track_key);
                }
            }
            out.slot_trees.insert(canonical.clone(), next_tree);
        }
        if let Some(track) = source.magic_tracks.get(raw_id) {
            let mut next_track = track.clone();
            next_track.track_key = next_track
                .track_key
                .strip_suffix("_pf1")
                .map_or_else(|| next_track.track_key.clone(), ToString::to_string);
            next_track.spell_list_id = strip_pf1_suffix(&next_track.spell_list_id);
            next_track.table_level_track = ScalingTrackId::magic_table_level(&next_track.track_key);
            next_track.caster_level_track =
                ScalingTrackId::magic_caster_level(&next_track.track_key);
            out.magic_tracks.insert(canonical.clone(), next_track);
        }
        if let Some(&mask) = source.lifted_class_skills.get(raw_id) {
            out.lifted_class_skills.insert(canonical, mask);
        }
    }
}

fn project_races_and_equipment(
    source: &CompiledRulePack,
    out: &mut CompiledRulePack,
    include_35e_hybrid: bool,
) {
    if include_35e_hybrid {
        out.races = source.races.clone();
        out.equipment = source.equipment.clone();
        out.abilities = source.abilities.clone();
        out.spells = source.spells.clone();
    }

    for (raw_id, race) in &source.races {
        if !is_owned_pf1_entry(source, "race", raw_id) {
            continue;
        }
        let canonical = strip_pf1_suffix(raw_id);
        let mut promoted = race.clone();
        promoted.id = canonical.clone();
        promoted.name = strip_pf1_suffix(&promoted.name);
        if raw_id != &canonical {
            out.races.remove(raw_id);
        }
        out.races.insert(canonical, promoted);
    }

    for (raw_id, item) in &source.equipment {
        if !is_owned_pf1_entry(source, "equipment", raw_id) {
            continue;
        }
        let canonical = strip_pf1_suffix(raw_id);
        let mut promoted = item.clone();
        promoted.id = canonical.clone();
        promoted.name = strip_pf1_suffix(&promoted.name);
        if raw_id != &canonical {
            out.equipment.remove(raw_id);
        }
        out.equipment.insert(canonical, promoted);
    }

    for (raw_id, feat) in &source.abilities {
        if !is_owned_pf1_entry(source, "feat", raw_id)
            && !is_owned_pf1_entry(source, "feat", &feat.name)
        {
            continue;
        }
        let canonical = strip_pf1_suffix(raw_id);
        let mut promoted = feat.clone();
        promoted.id = canonical.clone();
        promoted.name = strip_pf1_suffix(&promoted.name);
        if raw_id != &canonical {
            out.abilities.remove(raw_id);
        }
        out.abilities.insert(canonical, promoted);
    }

    for (raw_id, spell) in &source.spells {
        if !is_owned_pf1_entry(source, "spell", raw_id) {
            continue;
        }
        let canonical = strip_pf1_suffix(raw_id);
        let mut promoted = spell.clone();
        promoted.id = canonical.clone();
        promoted.name = strip_pf1_suffix(&promoted.name);
        if raw_id != &canonical {
            if let Some(base_spell) = source.spells.get(&canonical) {
                for (cls_id, &lvl) in &base_spell.class_levels {
                    if out.classes.contains_key(cls_id) {
                        promoted.class_levels.entry(cls_id.clone()).or_insert(lvl);
                    }
                }
            }
            out.spells.remove(raw_id);
        }
        out.spells.insert(canonical, promoted);
    }
}

fn project_entities_and_variants(
    source: &CompiledRulePack,
    out: &mut CompiledRulePack,
    include_35e_hybrid: bool,
) {
    let mut pf1_keys: BTreeMap<(EntityCategory, String), CompiledEntity> = BTreeMap::new();
    for entity in &source.entities {
        let is_pf1 = is_pf1_book(&entity.id.source)
            || entity
                .facts
                .get("SourceBookId")
                .is_some_and(|b| is_pf1_book(b));
        if is_pf1 {
            let promoted = canonicalize_pf1_entity(entity);
            let norm_key = promoted.name.to_ascii_lowercase();
            let category = promoted.category.clone();
            pf1_keys.insert((category, norm_key), promoted);
        }
    }

    let mut entities = Vec::new();
    if include_35e_hybrid {
        for entity in &source.entities {
            let is_pf1 = is_pf1_book(&entity.id.source)
                || entity
                    .facts
                    .get("SourceBookId")
                    .is_some_and(|b| is_pf1_book(b));
            if is_pf1 {
                continue;
            }
            let norm_key = entity.name.to_ascii_lowercase();
            if pf1_keys.contains_key(&(entity.category.clone(), norm_key)) {
                continue;
            }
            entities.push(entity.clone());
        }
    }
    entities.extend(pf1_keys.into_values());
    out.entities = entities;

    for (var_id, var_def) in &source.variants {
        let keep = include_35e_hybrid || is_owned_pf1_entry(source, "variant", var_id);
        if keep && var_def.kind.as_deref() != Some("edition_variant") {
            out.variants.insert(var_id.clone(), var_def.clone());
        }
    }
}

/// Projects a clean PF1 (or PF1-preferred 3.5e/PF1 hybrid) [`CompiledRulePack`] from an
/// inclusive pack such as `bahamut_inclusive.toml`.
pub fn project_pf1_rule_pack(
    source: &CompiledRulePack,
    include_35e_hybrid: bool,
    default_lens: &str,
) -> CompiledRulePack {
    let ability_categories = if include_35e_hybrid {
        source.ability_categories.clone()
    } else {
        source
            .ability_categories
            .iter()
            .filter(|(id, cat)| {
                id.eq_ignore_ascii_case("FEAT")
                    || id.eq_ignore_ascii_case("Special Ability")
                    || id.starts_with("pf1_")
                    || cat
                        .pool
                        .as_deref()
                        .is_none_or(|f| !f.starts_with("NativePool_"))
            })
            .map(|(id, cat)| {
                let mut next = cat.clone();
                if let Some(formula) = &mut next.pool {
                    *formula = strip_pf1_formula_suffix(formula);
                }
                (strip_pf1_formula_suffix(id), next)
            })
            .collect()
    };

    let mut out = CompiledRulePack {
        maneuvers: if include_35e_hybrid {
            source.maneuvers.clone()
        } else {
            BTreeMap::new()
        },
        header: source.header.clone(),
        skills: source.skills.clone(),
        ability_categories,
        companion_mods: source.companion_mods.clone(),
        sizes: source.sizes.clone(),
        stats: source.stats.clone(),
        alignments: source.alignments.clone(),
        rule_lenses: source.rule_lenses.clone(),
        skill_cuts: source.skill_cuts.clone(),
        default_lens_id: Some(LensId::new(default_lens)),
        ..CompiledRulePack::default()
    };

    project_classes(source, &mut out, include_35e_hybrid);
    project_races_and_equipment(source, &mut out, include_35e_hybrid);
    project_entities_and_variants(source, &mut out, include_35e_hybrid);
    out
}
