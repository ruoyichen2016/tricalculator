//! Class-skill expansion, skill type indexing, and skill prerequisite checks.

use super::index::{class_progression_for, find_variant, PackEffectIndex};
use super::state::EffectState;
use crate::draft::CharacterDraft;
use pcgen_core::CompiledRulePack;
use std::collections::{BTreeMap, BTreeSet};

/// The skills that count as class skills for this character (lowercased).
///
/// PCGen's `PlayerCharacter.isClassSkill(Skill)` returns true when *any* of the
/// character's classes lists the skill, and `SkillCostFacet` fills those lists
/// from the class `CSKILL:` tags — which is why this walks the effective class
/// levels rather than the character's spent ranks.
///
/// `CSKILL:TYPE=Craft` was lowered to the bare text `Craft`, losing the marker
/// that said "this is a type", so an entry that names a known skill type also
/// stands for every skill of that type.  Keeping the bare entry as well is
/// correct: a skill really can be named `Craft`.
///
/// Not modelled: the *global* `CSKILL:` / `CCSKILL:` that PCGen also accepts on
/// templates, races and abilities, and the `SERVESAS` skill imitators.
pub(super) fn skill_type_index(pack: &CompiledRulePack) -> BTreeMap<String, Vec<String>> {
    let mut skill_types: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for definition in pack.skills.values() {
        // Universal selector for prerequisites such as Exemplar's any skill.
        skill_types
            .entry("all".into())
            .or_default()
            .extend([definition.id.clone(), definition.name.clone()]);
        for tag in &definition.type_tags {
            let entry = skill_types.entry(tag.to_ascii_lowercase()).or_default();
            entry.push(definition.id.clone());
            if !definition.name.is_empty() {
                entry.push(definition.name.clone());
            }
        }
    }
    skill_types
}

/// Shared class-skill expansion for prerequisites and character creation.
pub fn class_skill_names(pack: &CompiledRulePack, draft: &CharacterDraft) -> BTreeSet<String> {
    character_class_skills(pack, draft, &skill_type_index(pack), None)
}

/// Purchase cost belongs to the class whose level supplied the skill points;
/// the union across all classes instead governs the ordinary rank ceiling.
pub fn class_skill_names_for_class(
    pack: &CompiledRulePack,
    draft: &CharacterDraft,
    class_id: &str,
) -> BTreeSet<String> {
    let mut isolated = draft.clone();
    for frame in &mut isolated.advancement {
        frame
            .lanes
            .retain(|lane| lane.class_id.eq_ignore_ascii_case(class_id));
    }
    isolated.advancement.retain(|frame| !frame.lanes.is_empty());
    character_class_skills(pack, &isolated, &skill_type_index(pack), None)
}

pub(super) fn character_class_skills(
    pack: &CompiledRulePack,
    draft: &CharacterDraft,
    skill_types: &BTreeMap<String, Vec<String>>,
    pack_index: Option<&PackEffectIndex>,
) -> BTreeSet<String> {
    let mut names: BTreeSet<String> = BTreeSet::new();
    add_feat_and_mantle_class_skills(pack, draft, skill_types, &mut names);
    add_class_and_progression_skills(pack, draft, skill_types, pack_index, &mut names);
    add_variant_class_skills(pack, draft, skill_types, &mut names);
    add_cleric_domain_class_skills(pack, draft, skill_types, &mut names);
    names
}

fn add_class_skill_entry(
    entry: &str,
    skill_types: &BTreeMap<String, Vec<String>>,
    names: &mut BTreeSet<String>,
) {
    // Class rows arrive with `TYPE=` already stripped, variant rows without,
    // so normalise both spellings here.
    let lowered = entry.trim().to_ascii_lowercase();
    let lower = lowered
        .strip_prefix("type=")
        .or_else(|| lowered.strip_prefix("type."))
        .unwrap_or(&lowered)
        .trim()
        .to_string();
    if lower.is_empty() {
        return;
    }
    if let Some(skills) = skill_types.get(&lower) {
        names.extend(skills.iter().map(|skill| skill.to_ascii_lowercase()));
    }
    names.insert(lower);
}

fn add_feat_and_mantle_class_skills(
    pack: &CompiledRulePack,
    draft: &CharacterDraft,
    skill_types: &BTreeMap<String, Vec<String>>,
    names: &mut BTreeSet<String>,
) {
    // Complete Champion p.60: choose one Knowledge skill as a permanent class skill.
    if draft.abilities.iter().any(|(category, name)| {
        category.eq_ignore_ascii_case("FEAT") && name.eq_ignore_ascii_case("Knowledge Devotion")
    }) {
        if let Some(skill) = draft.choices.get("knowledge_devotion_skill") {
            if skill.starts_with("Knowledge (")
                && pack
                    .skills
                    .keys()
                    .any(|known| known.eq_ignore_ascii_case(skill))
            {
                add_class_skill_entry(skill, skill_types, names);
            }
        }
    }
    if crate::play_queries::divine_mind::magic_mantle_class_skill(draft) {
        add_class_skill_entry("Use Magic Device", skill_types, names);
    }
}

fn add_class_and_progression_skills(
    pack: &CompiledRulePack,
    draft: &CharacterDraft,
    skill_types: &BTreeMap<String, Vec<String>>,
    pack_index: Option<&PackEffectIndex>,
    names: &mut BTreeSet<String>,
) {
    for level in crate::engine::effective_class_levels(pack, draft) {
        let class_magic = match pack_index {
            Some(index) => crate::magic::class_magic_with_index(pack, index, &level.class_id),
            None => crate::magic::class_magic(pack, &level.class_id),
        };
        if let Some(magic) = class_magic {
            for rule in magic.choices.iter().filter(|r| r.at_level <= level.level) {
                if let Some(option) = draft
                    .choices
                    .get(&rule.key)
                    .and_then(|v| rule.options.iter().find(|o| &o.value == v))
                {
                    for skill in &option.class_skills {
                        add_class_skill_entry(skill, skill_types, names);
                    }
                }
            }
        }
        match class_progression_for(pack, &level.class_id) {
            Some(progression) => {
                for skill in &progression.class_skills {
                    if crate::play_queries::spellthief::trickster_removes_class_skill(
                        draft,
                        &level.class_id,
                        skill,
                    ) {
                        continue;
                    }
                    add_class_skill_entry(skill, skill_types, names);
                }
            }
            None => {
                if let Some(class) = pack.classes.get(&level.class_id).or_else(|| {
                    pack.classes
                        .iter()
                        .find(|(key, _)| key.eq_ignore_ascii_case(&level.class_id))
                        .map(|(_, class)| class)
                }) {
                    for skill in &class.class_skills {
                        if crate::play_queries::spellthief::trickster_removes_class_skill(
                            draft,
                            &level.class_id,
                            skill,
                        ) {
                            continue;
                        }
                        add_class_skill_entry(skill, skill_types, names);
                    }
                }
            }
        }
    }
}

fn add_variant_class_skills(
    pack: &CompiledRulePack,
    draft: &CharacterDraft,
    skill_types: &BTreeMap<String, Vec<String>>,
    names: &mut BTreeSet<String>,
) {
    // An archetype or substitution level can swap a class skill in; PCGen's
    // `class_skills_for_lane` does the same, and only for variants that apply to
    // the lane's own class.
    for frame in &draft.advancement {
        for lane in &frame.lanes {
            for id in [
                lane.archetype.as_deref(),
                lane.substitution_level.as_deref(),
            ]
            .into_iter()
            .flatten()
            {
                let Some(variant) = find_variant(pack, id) else {
                    continue;
                };
                if variant
                    .applies_to
                    .as_deref()
                    .is_none_or(|applies| applies.eq_ignore_ascii_case(&lane.class_id))
                {
                    for skill in &variant.class_skills {
                        add_class_skill_entry(skill, skill_types, names);
                    }
                }
            }
        }
    }
}

fn add_cleric_domain_class_skills(
    pack: &CompiledRulePack,
    draft: &CharacterDraft,
    skill_types: &BTreeMap<String, Vec<String>>,
    names: &mut BTreeSet<String>,
) {
    if draft.level_in_class("Cleric") == 0 || !crate::play_queries::cleric_faith::active(draft) {
        return;
    }
    let mut domains = draft
        .domains
        .iter()
        .map(|domain| domain.to_ascii_lowercase())
        .collect::<BTreeSet<_>>();
    domains.extend(
        draft
            .advancement
            .iter()
            .flat_map(|frame| frame.lanes.iter())
            .filter(|lane| lane.class_id.eq_ignore_ascii_case("Cleric"))
            .flat_map(|lane| lane.domains.iter())
            .map(|domain| domain.to_ascii_lowercase()),
    );
    let has = |name: &str| {
        domains.iter().any(|id| {
            id.eq_ignore_ascii_case(name)
                || pack
                    .domains
                    .iter()
                    .find(|(key, _)| key.eq_ignore_ascii_case(id))
                    .is_some_and(|(_, domain)| domain.name.eq_ignore_ascii_case(name))
        })
    };
    if has("Animal") || has("Plant") {
        add_class_skill_entry("Knowledge (nature)", skill_types, names);
    }
    if has("Travel") {
        add_class_skill_entry("Survival", skill_types, names);
    }
    if has("Trickery") {
        for skill in ["Bluff", "Disguise", "Hide"] {
            add_class_skill_entry(skill, skill_types, names);
        }
    }
    if has("Knowledge") {
        for skill in pack.skills.values().filter(|skill| {
            skill
                .type_tags
                .iter()
                .any(|tag| tag.eq_ignore_ascii_case("Knowledge"))
                || skill.name.to_ascii_lowercase().starts_with("knowledge (")
        }) {
            add_class_skill_entry(&skill.name, skill_types, names);
        }
    }
}

/// Maximum possible rank of a real candidate for a named or typed skill prerequisite.
pub(crate) fn skill_requirement_rank_cap(
    spec: &pcgen_core::SkillRequirement,
    draft: &CharacterDraft,
    state: &EffectState,
) -> f64 {
    let cap = |name: &str| {
        pcgen_core::skill_rules::max_rank(
            draft.total_level(),
            state.class_skills.contains(&name.to_ascii_lowercase()),
        )
    };
    if spec.is_type {
        state
            .skill_types
            .get(&spec.name.to_ascii_lowercase())
            .map(|skills| skills.iter().map(|name| cap(name)).fold(0.0, f64::max))
            .unwrap_or(0.0)
    } else {
        cap(&spec.name)
    }
}

/// Does one `PRESKILL` requirement hold?
///
/// A `TYPE.Text` requirement is met by any skill carrying that type, which is
/// what makes `PRESKILL:2,TYPE.Spy=2,TYPE.Spy=2` mean "two Spy skills", not "the
/// skill named TYPE.Spy".
pub(super) fn skill_requirement_holds(
    spec: &pcgen_core::SkillRequirement,
    state: &EffectState,
    draft: &CharacterDraft,
) -> bool {
    if !spec.is_type {
        return skill_ranks(draft, &spec.name) >= f64::from(spec.min_ranks);
    }
    let wanted = spec.name.to_ascii_lowercase();
    state.skill_types.get(&wanted).is_some_and(|skills| {
        skills
            .iter()
            .any(|skill| skill_ranks(draft, skill) >= f64::from(spec.min_ranks))
    })
}

/// The character's ranks in one named skill, compared case-insensitively.
fn skill_ranks(draft: &CharacterDraft, skill: &str) -> f64 {
    draft
        .skills
        .iter()
        .find(|(name, _)| name.eq_ignore_ascii_case(skill))
        .map(|(_, ranks)| *ranks)
        .unwrap_or(0.0)
}

/// The character's ranks summed over the skills one `PRESKILLTOT` entry names.
///
/// `PreSkillTester` marks those sub-requirements `totalValues`, which both makes
/// it add `getTotalRank` instead of counting and stops it breaking at the first
/// match — so a `TYPE.Text` entry sums every skill of that type rather than
/// asking whether one of them reaches a threshold.
pub(super) fn skill_total_ranks(
    spec: &pcgen_core::SkillSpec,
    state: &EffectState,
    draft: &CharacterDraft,
) -> f64 {
    if !spec.is_type {
        return skill_ranks(draft, &spec.name);
    }
    let Some(skills) = state.skill_types.get(&spec.name.to_ascii_lowercase()) else {
        return 0.0;
    };
    // `skill_types` records a skill's id *and* its name for every type tag it
    // carries, so a skill whose key and name agree appears twice.  A count of
    // matching skills does not care; a sum would double them.
    let mut seen = BTreeSet::new();
    let mut total = 0.0;
    for skill in skills {
        if seen.insert(skill.to_ascii_lowercase()) {
            total += skill_ranks(draft, skill);
        }
    }
    total
}

/// Does one `PRECSKILL` selector name a class skill for this character?
pub(super) fn class_skill_spec_holds(spec: &pcgen_core::SkillSpec, state: &EffectState) -> bool {
    let wanted = spec.name.trim().to_ascii_lowercase();
    if wanted.is_empty() {
        return false;
    }
    if !spec.is_type {
        return state.class_skills.contains(&wanted);
    }
    state.skill_types.get(&wanted).is_some_and(|skills| {
        skills
            .iter()
            .any(|skill| state.class_skills.contains(&skill.to_ascii_lowercase()))
    })
}
