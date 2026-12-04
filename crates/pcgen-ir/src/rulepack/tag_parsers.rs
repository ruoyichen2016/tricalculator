//! Parsers for structured sub-tag values shared between rulepack lowering and
//! typed definitions (`ADDDOMAINS`, `EXCHANGELEVEL`, `NATURALATTACKS`,
//! `PROHIBITSPELL`, `DR`, `FACT`).

use super::predicate::parse_predicate;
use crate::source::RawRecord;
use std::collections::BTreeMap;

/// Parse `ADDDOMAINS:Travel|Sun` or `Sun[PREDIETY:Ra]|Law`.
///
/// PCGen's tag reference: `ADDDOMAINS:x|x`, where each `x` is a domain name and
/// "it can contain PRExxx tags, in brackets ([PRExxx]), immediately after the
/// domain name". So `|` separates domains and `[...]` qualifies the one before
/// it — reading the whole value as a single domain produced a domain literally
/// named `Travel|Sun`, which matches nothing.
pub(crate) fn parse_added_domains(value: &str) -> Vec<pcgen_core::AddedDomain> {
    value
        .split('|')
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .map(parse_one_added_domain)
        .collect()
}

fn parse_one_added_domain(value: &str) -> pcgen_core::AddedDomain {
    let value = value.trim();
    let (domain, condition) = match value.split_once('[') {
        Some((domain, condition)) => (domain.trim(), condition.trim().trim_end_matches(']').trim()),
        None => (value, ""),
    };
    pcgen_core::AddedDomain {
        domain: domain.to_string(),
        condition: (!condition.is_empty())
            .then(|| parse_predicate(condition))
            .flatten(),
    }
}

/// Parse `Ex Paladin|11|10|1`.
///
/// `w|x|y|z` per PCGen's tag reference: the donating class, the level it must
/// reach before anything may be exchanged, the most levels that may be donated,
/// and the lowest it may be reduced to.
pub(crate) fn parse_exchange_level(value: &str) -> Option<pcgen_core::ExchangeLevel> {
    let parts: Vec<&str> = value.split('|').map(str::trim).collect();
    let donating_class = parts.first()?.to_string();
    if donating_class.is_empty() {
        return None;
    }
    let number =
        |index: usize| -> u32 { parts.get(index).and_then(|p| p.parse().ok()).unwrap_or(0) };
    Some(pcgen_core::ExchangeLevel {
        donating_class,
        minimum_level: number(1),
        maximum_levels: number(2),
        floor_level: number(3),
    })
}

/// Parse `Claw,...,*2,1d8|Bite,...,*1,1d8` into one entry per attack.
///
/// `|` separates attacks within one `NATURALATTACKS` tag, and `,` separates the
/// fields of each.  Reading the whole value as a single attack let the second
/// attack's `*1` and `1d8` overwrite the first's, so a bear came out with one
/// claw at a single die instead of two claws and a bite.
pub(crate) fn parse_natural_attacks(value: &str) -> Vec<pcgen_core::NaturalAttack> {
    value
        .split('|')
        .filter(|part| !part.trim().is_empty())
        .map(parse_one_natural_attack)
        .collect()
}

fn parse_one_natural_attack(value: &str) -> pcgen_core::NaturalAttack {
    let fields: Vec<&str> = value.split(',').map(str::trim).collect();
    let name = fields.first().copied().unwrap_or_default().to_string();
    let mut types = Vec::new();
    let mut count = 1;
    let mut damage = String::new();
    let mut special_property = None;
    for field in fields.iter().skip(1) {
        if let Some(description) = field
            .strip_prefix("SPROP=")
            .or_else(|| field.strip_prefix("sprop="))
        {
            special_property = Some(description.trim().to_string());
        } else if let Some(value) = field.strip_prefix('*') {
            count = value.parse().unwrap_or(1);
        } else if field.chars().next().is_some_and(|c| c.is_ascii_digit()) && field.contains('d') {
            damage = (*field).to_string();
        } else if !field.is_empty() {
            types.push((*field).to_string());
        }
    }
    pcgen_core::NaturalAttack {
        name,
        count,
        damage,
        types,
        special_property,
    }
}

/// Parse `SCHOOL.Abjuration|PREVARGTEQ:ProhibitAbjuration,1`.
///
/// Returns `None` for a target we do not model, rather than keeping the raw
/// string: an entry nobody can act on is worse than an absent one.
pub(crate) fn parse_prohibited_spell(value: &str) -> Option<pcgen_core::ProhibitedSpell> {
    let mut parts = value.split('|').map(str::trim).filter(|p| !p.is_empty());
    let target = parts.next()?;
    // Alignment, descriptor, school and subschool names are period-delimited;
    // spell names are comma-delimited.
    let dotted = |rest: &str| -> Vec<String> {
        rest.split('.')
            .map(str::trim)
            .filter(|part| !part.is_empty())
            .map(str::to_string)
            .collect()
    };
    let listed = |rest: &str| -> Vec<String> {
        rest.split(',')
            .map(str::trim)
            .filter(|part| !part.is_empty())
            .map(str::to_string)
            .collect()
    };
    let target = match target.split_once('.') {
        Some(("ALIGNMENT", rest)) => pcgen_core::ProhibitionTarget::Alignment(dotted(rest)),
        Some(("DESCRIPTOR", rest)) => pcgen_core::ProhibitionTarget::Descriptor(dotted(rest)),
        Some(("SUBSCHOOL", rest)) => pcgen_core::ProhibitionTarget::Subschool(dotted(rest)),
        Some(("SPELL", rest)) => pcgen_core::ProhibitionTarget::Spell(listed(rest)),
        Some(("SCHOOL", rest)) => pcgen_core::ProhibitionTarget::School(rest.trim().to_string()),
        _ => return None,
    };
    let condition = parts.find_map(parse_predicate);
    Some(pcgen_core::ProhibitedSpell { target, condition })
}

/// Split `5/Magic|PRELEVEL:MIN=4` into a value and its gate.
///
/// The gate was never evaluated while this was a `String`, so a level-1
/// Celestial reported both of its entries and exposed the raw PCGen text.
pub(crate) fn parse_damage_reduction(value: &str) -> pcgen_core::DamageReduction {
    let mut parts = value.split('|').map(str::trim);
    let reduction = parts.next().unwrap_or_default();
    let condition = parts
        .filter(|part| !part.is_empty())
        .find_map(parse_predicate);
    pcgen_core::DamageReduction {
        value: reduction.to_string(),
        condition,
    }
}

/// The record's PCGen `FACT:Name|Value` pairs, for `PREFACT`.
///
/// A fact with no value (`FACT:Name|`) is kept as an empty string, which is what
/// the data means by it.  Later tags win, matching PCGen's `set` on the object.
pub(super) fn parse_facts(record: &RawRecord) -> BTreeMap<String, String> {
    let mut facts = BTreeMap::new();
    for tag in &record.tags {
        if !tag.name.eq_ignore_ascii_case("FACT") {
            continue;
        }
        let Some((name, value)) = tag.value.split_once('|') else {
            continue;
        };
        let name = name.trim();
        if !name.is_empty() {
            facts.insert(name.to_string(), value.trim().to_string());
        }
    }
    facts
}
