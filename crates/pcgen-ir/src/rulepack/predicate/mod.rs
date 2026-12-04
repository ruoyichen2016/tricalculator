//! PCGen `PRE*` predicate lowering, decomposed by predicate family.
//!
//! [`parse_predicate`] handles leading `!` negation, `PRETEXT` vacuous gates,
//! compound `PREMULT` groups, and exact dispatch to the family parsers:
//! - [`character`] — stats, alignment, race, size, template, traits, movement
//! - [`class_faith`] — class, subclass, level, hit dice, deity, domain
//! - [`ability_skill`] — abilities, feats, special abilities, skills, language
//! - [`spell`] — spells, schools, descriptors, casting, spell resistance
//! - [`combat_item`] — BAB, saves, DR, reach, proficiencies, equipment, items
//! - [`var_misc`] — variables, facts, campaigns, rules, generic type tags

mod ability_skill;
mod character;
mod class_faith;
mod combat_item;
mod spell;
mod var_misc;

use pcgen_core::Predicate;

pub(super) fn parse_predicate(raw: &str) -> Option<Predicate> {
    let raw = raw.trim();
    // A leading `!` negates the whole predicate (`!PRETYPE`, `!PRERACE`,
    // ...).  Negation inside `PREMULT` groups is handled by `parse_group`,
    // but the negated form also appears as a standalone token, which used to
    // fall through as an unknown tag.
    if let Some(inner) = raw.strip_prefix('!') {
        let inner = inner.trim();
        if inner.is_empty() {
            return None;
        }
        return Some(Predicate::Not(Box::new(parse_predicate(inner)?)));
    }
    let (tag, body) = raw.split_once(':')?;
    let tag_upper = tag.to_ascii_uppercase();
    // `PRETEXT:x` is display-only.  PCGen's reference: "This tag in itself does
    // not disqualify anything but alerts the player to the additional
    // pre-requisites."  It is therefore vacuously true, and reading it as an
    // unknown tag discarded every effect it gated — 7,358 occurrences across the
    // third-party packs, mostly `TEMPBONUS:...|PRETEXT:...`.
    if tag_upper == "PRETEXT" {
        return Some(Predicate::All(Vec::new()));
    }
    let parts: Vec<&str> = body.split(',').map(str::trim).collect();
    match tag_upper.as_str() {
        // Compound grouping
        "PREMULT" => parse_premult(body),

        // Character attributes, race, size, templates, physical traits & movement
        "PRESTAT" => character::parse_stat(&parts),
        "PREVISION" => character::parse_vision(&parts),
        "PREGENDER" => character::parse_gender(&parts),
        "PRECHARACTERTYPE" => character::parse_character_type(&parts),
        "PRERACE" => character::parse_race(&parts),
        "PREALIGN" => character::parse_align(&parts),
        "PREBASESIZEEQ" | "PREBASESIZELT" | "PREBASESIZELTEQ" => {
            character::parse_base_size(&tag_upper, &parts)
        }
        "PRELEGS" | "PRELEGSEQ" | "PRELEGSGT" | "PRELEGSGTEQ" | "PRELEGSLT" | "PRELEGSLTEQ"
        | "PRELEGSNEQ" => character::parse_legs(&tag_upper, body),
        "PREAGESET" => character::parse_age_set(&parts),
        "PRERACETYPE" => character::parse_race_type(&parts),
        "PREREGION" => character::parse_region(body),
        "PRESIZEEQ" | "PRESIZEGTEQ" | "PRESIZELT" | "PRESIZELTEQ" | "PRESIZEGT" => {
            character::parse_size(&tag_upper, &parts)
        }
        "PRETEMPLATE" => character::parse_template(&parts),
        "PREHANDSLTEQ" | "PREHANDSGT" | "PREHANDSGTEQ" | "PREHANDSEQ" => {
            character::parse_hands(&tag_upper, body)
        }
        "PREMOVE" => character::parse_move(body),

        // Class, level, hit dice, deity & domain
        "PRECLASS" => class_faith::parse_class(&parts),
        "PRECLASSLEVELMAX" => class_faith::parse_class_level_max(&parts),
        "PRESUBCLASS" => class_faith::parse_subclass(&parts),
        "PREPCLEVEL" => class_faith::parse_pc_level(body),
        "PRELEVEL" => class_faith::parse_level(body),
        "PRELEVELMAX" => class_faith::parse_level_max(body),
        "PREHD" => class_faith::parse_hit_dice(&parts),
        "PREDEITY" => class_faith::parse_deity(&parts),
        "PREDEITYALIGN" => class_faith::parse_deity_align(&parts),
        "PREDOMAIN" => class_faith::parse_domain(body),

        // Abilities, feats, special abilities, skills & languages
        "PREABILITY" | "PREFEAT" => ability_skill::parse_ability_or_feat(&tag_upper, &parts),
        "PRESA" => ability_skill::parse_special_ability(body),
        "PRESKILLTOT" => ability_skill::parse_skill_total(&parts),
        "PRESKILL" => ability_skill::parse_skill(&parts),
        "PRECSKILL" => ability_skill::parse_class_skill(&parts),
        "PRELANG" => ability_skill::parse_lang(&parts),

        // Spells, spellcasting & spell resistance
        "PRESRGTEQ" | "PRESREQ" | "PRESRLTEQ" => spell::parse_spell_resistance(&tag_upper, body),
        "PRESPELL" => spell::parse_spell(&parts),
        "PRESPELLSCHOOL" => spell::parse_spell_school(body),
        "PRESPELLDESCRIPTOR" => spell::parse_spell_descriptor(body),
        "PRESPELLSCHOOLSUB" => spell::parse_spell_school_sub(body),
        "PRESPELLTYPE" => spell::parse_spell_type(body),
        "PRESPELLBOOK" => spell::parse_spellbook(body),
        "PRESPELLCAST" => spell::parse_spellcast(&parts),

        // Combat, proficiencies, equipment & items
        "PRETOTALAB" | "PREATT" => combat_item::parse_total_bab(body),
        "PREUATT" => combat_item::parse_highest_class_bab(body),
        "PRECHECK" | "PRECHECKBASE" => combat_item::parse_check(&tag_upper, &parts),
        "PREDR" => combat_item::parse_damage_reduction(body),
        "PREREACH" | "PREREACHEQ" | "PREREACHGT" | "PREREACHGTEQ" | "PREREACHLT"
        | "PREREACHLTEQ" | "PREREACHNEQ" => combat_item::parse_reach(&tag_upper, body),
        "PREWEAPONPROF" | "PREWIELD" => combat_item::parse_weapon_or_wield(&tag_upper, body),
        "PREARMORTYPE" | "PREPROFWITHARMOR" | "PREPROFWITHSHIELD" => {
            combat_item::parse_armor_or_shield(&tag_upper, &parts)
        }
        "PREEQUIP" | "PREEQUIPPRIMARY" | "PREEQUIPSECONDARY" | "PREEQUIPBOTH"
        | "PREEQUIPTWOWEAPON" => combat_item::parse_equip(&tag_upper, &parts),
        "PREITEM" => combat_item::parse_item(body),

        // Variables, facts, campaigns, rules & generic type tags
        "PREVARGT" | "PREVARLT" | "PREVARGTEQ" | "PREVARLTEQ" | "PREVAREQ" | "PREVARNEQ" => {
            var_misc::parse_var(&tag_upper, body)
        }
        "PREFACT" | "PREFACTSET" => var_misc::parse_fact(body),
        "PRECAMPAIGN" => var_misc::parse_campaign(body),
        "PRETYPE" => var_misc::parse_type(&parts),
        "PRERULE" => var_misc::parse_rule(&parts),

        _ => None,
    }
}

/// `TYPE=X` or `TYPE.X`, case-insensitively — both spellings appear in the data.
pub(super) fn strip_type_prefix(value: &str) -> Option<&str> {
    let lower = value.to_ascii_lowercase();
    for prefix in ["type=", "type."] {
        if lower.starts_with(prefix) {
            let kind = value[prefix.len()..].trim();
            if !kind.is_empty() {
                return Some(kind);
            }
        }
    }
    None
}

/// Parse the `x,y,y` body of `PREWEAPONPROF` / `PREWIELD` / `PREDOMAIN`.
///
/// PCGen's tag reference for `PREWEAPONPROF` lists `Text` (a proficiency name)
/// and `TYPE.Text` (a proficiency *type*) as valid values. A type used to be
/// dropped here, which emptied the list and made the caller discard the whole
/// predicate — so `PREWEAPONPROF:1,TYPE=Martial` required nothing at all.
///
/// `TYPE=` and `TYPE.` are both normalised to the `type.<kind>` marker that
/// `seed_weapon_bonus` writes, so the two sides agree.
pub(super) fn parse_qualified_names(body: &str) -> Vec<String> {
    body.split([',', '|'])
        .map(str::trim)
        .filter(|part| !part.is_empty() && part.parse::<u32>().is_err())
        .map(|part| {
            let lower = part.to_ascii_lowercase();
            match lower
                .strip_prefix("type=")
                .or_else(|| lower.strip_prefix("type."))
            {
                Some(kind) => format!("type.{}", kind.trim()),
                None => lower,
            }
        })
        .collect()
}

/// Parse a `PREMULT:` body of the form `N,[pred],[pred],...`.
///
/// Semantics: at least `N` of the bracketed sub-predicates must hold.  Groups
/// may nest (`[PREMULT:2,[..],[..]]`) and may be negated (`[!PRETYPE:1,X]`).
fn parse_premult(body: &str) -> Option<Predicate> {
    let (n_str, rest) = body.split_once(',')?;
    let n: u32 = n_str.trim().parse().ok()?;
    let groups = split_groups(rest)?;
    let items: Vec<Predicate> = groups
        .iter()
        .map(|group| parse_group(group))
        .collect::<Option<Vec<_>>>()?;
    if items.is_empty() {
        return None;
    }
    if n as usize >= items.len() {
        Some(Predicate::All(items))
    } else {
        Some(Predicate::AtLeast { n, items })
    }
}

/// Parse one `[..]` group body into a predicate, handling `!` negation.
fn parse_group(group: &str) -> Option<Predicate> {
    let trimmed = group.trim();
    let (negated, inner) = match trimmed.strip_prefix('!') {
        Some(rest) => (true, rest.trim()),
        None => (false, trimmed),
    };
    let predicate = parse_predicate(inner)?;
    if negated {
        Some(Predicate::Not(Box::new(predicate)))
    } else {
        Some(predicate)
    }
}

/// Split `[a],[b,[c]],[d]` into `["a", "b,[c]", "d"]`, respecting nesting.
fn split_groups(input: &str) -> Option<Vec<String>> {
    let mut groups = Vec::new();
    let mut depth = 0usize;
    let mut current = String::new();
    for ch in input.chars() {
        match ch {
            '[' => {
                if depth > 0 {
                    current.push(ch);
                }
                depth += 1;
            }
            ']' => {
                depth = depth.checked_sub(1)?;
                if depth == 0 {
                    groups.push(current.trim().to_string());
                    current.clear();
                } else {
                    current.push(ch);
                }
            }
            _ if depth > 0 => current.push(ch),
            _ => {}
        }
    }
    if depth != 0 {
        return None;
    }
    Some(groups)
}
