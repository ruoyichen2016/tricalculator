//! Lowering passes for Vancian spells, non-Vancian magic subsystems, and martial maneuvers.

use super::compile::CompileContext;
use super::manifest_schema::BookManifestFile;
use super::supersede::{format_citation, record_provenance, SupersessionRequest};
use pcgen_core::martial::Maneuver;
use pcgen_core::*;

pub(super) fn lower_spells(
    pack: &mut CompiledRulePack,
    ctx: &CompileContext<'_>,
    book: &BookManifestFile,
    badge: &str,
) -> usize {
    let mut count = 0usize;
    for spell in &book.spells {
        let citation = format_citation(book, spell.page);
        let already_present = pack.spells.contains_key(&spell.id);
        let Some(resolved) = ctx
            .supersessions
            .resolve(
                pack,
                ctx.legacy_policy,
                SupersessionRequest {
                    book_id: &book.id,
                    edition_badge: badge,
                    kind: "spell",
                    id: &spell.id,
                    name: &spell.name,
                    citation: &citation,
                    already_present,
                },
                || spell.summary.clone(),
            )
            .into_resolved()
        else {
            continue;
        };

        let mut def = SpellDefinition::new(&resolved.effective_id, &resolved.effective_name);
        def.school = spell.school.clone();
        def.subschool = spell.subschool.clone();
        def.descriptors = spell.descriptors.clone();
        def.class_levels = spell.class_levels.clone();
        def.level = spell.class_levels.values().copied().min().unwrap_or(0);
        def.domains = spell.domains.clone();
        def.is_psionic = false;
        def.profile = spell.profile.clone();
        record_provenance(pack, "spell", &resolved.effective_id, &book.id, citation);
        pack.spells.insert(resolved.effective_id, def);
        count += 1;
    }
    count
}

pub(super) fn lower_powers(pack: &mut CompiledRulePack, book: &BookManifestFile) -> usize {
    let mut count = 0usize;
    for power in &book.powers {
        let citation = format_citation(book, power.page);
        let def = PowerDefinition {
            id: power.id.clone(),
            name: power.name.clone(),
            discipline: power.discipline.clone(),
            subdiscipline: power.subdiscipline.clone(),
            descriptors: power.descriptors.clone(),
            classes: power.classes.clone(),
            display: power.display.clone(),
            manifesting_time: power.manifesting_time.clone(),
            range: power.range.clone(),
            target_or_area: power.target_or_area.clone(),
            duration: power.duration.clone(),
            saving_throw: power.saving_throw.clone(),
            power_resistance: power.power_resistance,
            power_points: power.power_points,
            augment: power.augment.clone(),
            xp_cost: power.xp_cost.clone(),
            summary: power.summary.clone(),
            page: power.page,
        };
        record_provenance(pack, "power", &power.id, &book.id, citation);
        pack.powers.insert(power.id.clone(), def);
        count += 1;
    }
    count
}

pub(super) fn lower_soulmelds(pack: &mut CompiledRulePack, book: &BookManifestFile) -> usize {
    let mut count = 0usize;
    for sm in &book.soulmelds {
        let citation = format_citation(book, sm.page);
        let def = SoulmeldDefinition {
            id: sm.id.clone(),
            name: sm.name.clone(),
            classes: sm.classes.clone(),
            descriptors: sm.descriptors.clone(),
            chakras: sm.chakras.clone(),
            alignment_restrictions: sm.alignment_restrictions.clone(),
            saving_throw: sm.saving_throw.clone(),
            spell_resistance: sm.spell_resistance,
            essentia_capacity_note: sm.essentia_capacity_note.clone(),
            essentia_effect: sm.essentia_effect.clone(),
            chakra_effects: sm.chakra_effects.clone(),
            summary: sm.summary.clone(),
            page: sm.page,
        };
        record_provenance(pack, "soulmeld", &sm.id, &book.id, citation);
        pack.soulmelds.insert(sm.id.clone(), def);
        count += 1;
    }
    count
}

pub(super) fn lower_invocations(pack: &mut CompiledRulePack, book: &BookManifestFile) -> usize {
    let mut count = 0usize;
    for inv in &book.invocations {
        let citation = format_citation(book, inv.page);
        let def = InvocationDefinition {
            id: inv.id.clone(),
            name: inv.name.clone(),
            classes: inv.classes.clone(),
            grade: inv.grade,
            equivalent_level: inv.equivalent_level,
            blast_shape: inv.blast_shape,
            blast_essence: inv.blast_essence,
            breath_effect: inv.breath_effect,
            duration: inv.duration.clone(),
            saving_throw: inv.saving_throw.clone(),
            spell_resistance: inv.spell_resistance,
            summary: inv.summary.clone(),
            page: inv.page,
        };
        record_provenance(pack, "invocation", &inv.id, &book.id, citation);
        pack.invocations.insert(inv.id.clone(), def);
        count += 1;
    }
    count
}

pub(super) fn lower_vestiges(pack: &mut CompiledRulePack, book: &BookManifestFile) -> usize {
    let mut count = 0usize;
    for v in &book.vestiges {
        let citation = format_citation(book, v.page);
        let def = VestigeDefinition {
            id: v.id.clone(),
            name: v.name.clone(),
            level: v.level,
            binding_dc: v.binding_dc,
            special_requirement: v.special_requirement.clone(),
            sign: v.sign.clone(),
            influence: v.influence.clone(),
            granted_abilities: v.granted_abilities.clone(),
            alignment_note: v.alignment_note.clone(),
            summary: v.summary.clone(),
            page: v.page,
        };
        record_provenance(pack, "vestige", &v.id, &book.id, citation);
        pack.vestiges.insert(v.id.clone(), def);
        count += 1;
    }
    count
}

pub(super) fn lower_mysteries(pack: &mut CompiledRulePack, book: &BookManifestFile) -> usize {
    let mut count = 0usize;
    for m in &book.mysteries {
        let citation = format_citation(book, m.page);
        let def = MysteryDefinition {
            id: m.id.clone(),
            name: m.name.clone(),
            path: m.path.clone(),
            grade: m.grade,
            level: m.level,
            school: m.school.clone(),
            subschool: m.subschool.clone(),
            descriptors: m.descriptors.clone(),
            classes: m.classes.clone(),
            casting_time: m.casting_time.clone(),
            range: m.range.clone(),
            duration: m.duration.clone(),
            saving_throw: m.saving_throw.clone(),
            spell_resistance: m.spell_resistance,
            summary: m.summary.clone(),
            page: m.page,
        };
        record_provenance(pack, "mystery", &m.id, &book.id, citation);
        pack.mysteries.insert(m.id.clone(), def);
        count += 1;
    }
    count
}

pub(super) fn lower_utterances(pack: &mut CompiledRulePack, book: &BookManifestFile) -> usize {
    let mut count = 0usize;
    for u in &book.utterances {
        let citation = format_citation(book, u.page);
        let def = UtteranceDefinition {
            id: u.id.clone(),
            name: u.name.clone(),
            lexicon: u.lexicon,
            level: u.level,
            classes: u.classes.clone(),
            range: u.range.clone(),
            duration: u.duration.clone(),
            saving_throw: u.saving_throw.clone(),
            spell_resistance: u.spell_resistance,
            normal_effect: u.normal_effect.clone(),
            reversed_effect: u.reversed_effect.clone(),
            summary: u.summary.clone(),
            page: u.page,
        };
        record_provenance(pack, "utterance", &u.id, &book.id, citation);
        pack.utterances.insert(u.id.clone(), def);
        count += 1;
    }
    count
}

pub(super) fn lower_maneuvers(pack: &mut CompiledRulePack, book: &BookManifestFile) -> usize {
    let mut count = 0usize;
    for man in &book.maneuvers {
        let citation = format_citation(book, man.page);
        let def = Maneuver {
            name: man.name.clone(),
            discipline: man.discipline.clone(),
            level: man.level,
            stance: man.stance,
            action: man.action.clone(),
            prerequisite_count: man.prerequisite_count,
            teleportation: man.teleportation,
            source: citation.clone(),
        };
        record_provenance(pack, "maneuver", &man.id, &book.id, citation);
        pack.maneuvers.insert(man.name.clone(), def);
        count += 1;
    }
    count
}
