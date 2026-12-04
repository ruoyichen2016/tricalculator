//! Predicates for classes, subclasses, character/class levels, hit dice,
//! deities, deity alignment, and domains.

use super::{parse_qualified_names, strip_type_prefix};
use pcgen_core::Predicate;
use std::collections::BTreeSet;

/// Classify one `PRECLASS`-family entry's name at the given level.
///
/// `PRECLASS` and `PRECLASSLEVELMAX` share the vocabulary — a class name,
/// `TYPE.X` / `TYPE=X`, `SPELLCASTER[.kind]` and `ANY` — and differ only in what
/// the level means.
fn class_spec_from(name: &str, level: u32) -> Option<pcgen_core::ClassSpec> {
    let name = name.trim();
    if name.is_empty() {
        return None;
    }
    let upper = name.to_ascii_uppercase();
    if upper == "ANY" {
        return Some(pcgen_core::ClassSpec::Any { min_level: level });
    }
    if let Some(rest) = upper.strip_prefix("SPELLCASTER") {
        // `SPELLCASTER` alone, or `SPELLCASTER.Arcane`.
        let kind = rest.trim_start_matches(['.', '=']).trim();
        return Some(pcgen_core::ClassSpec::Spellcaster {
            kind: (!kind.is_empty()).then(|| kind.to_string()),
            min_level: level,
        });
    }
    if let Some(kind) = strip_type_prefix(name) {
        return Some(pcgen_core::ClassSpec::Type {
            type_tag: kind.to_string(),
            min_level: level,
        });
    }
    Some(pcgen_core::ClassSpec::Class {
        class_id: name.to_string(),
        min_level: level,
    })
}

/// `PRECLASS:x,y=z,y=z` — at least `x` of the listed class requirements.
pub(super) fn parse_class(parts: &[&str]) -> Option<Predicate> {
    let min_count = parts
        .iter()
        .find(|part| !part.trim().is_empty())
        .and_then(|part| part.trim().parse::<u32>().ok())
        .unwrap_or(1);
    let mut specs: Vec<pcgen_core::ClassSpec> = Vec::new();
    for part in parts
        .iter()
        .skip_while(|part| part.trim().parse::<u32>().is_ok() || part.trim().is_empty())
    {
        let trimmed = part.trim();
        if trimmed.is_empty() {
            continue;
        }
        // The reference splits on every `=` and takes the value from the
        // last segment. `PRECLASS:1,Bard` has no `=` at all: it is valid,
        // and the level falls back to the count, which is how the Babylon 5
        // and Star Wars templates are written.
        let (name, min_level) = match trimmed.rsplit_once('=') {
            Some((name, value)) => match value.trim().parse::<u32>() {
                Ok(level) => (name.trim().to_string(), level),
                // `=9th`, `=1st+ level.`: the reference reads the whole
                // part as the key and the level as the count, yielding a
                // key that can never name a class. Flag it rather than
                // transcribe the nonsense.
                Err(_) => return None,
            },
            None => (trimmed.to_string(), min_count),
        };
        specs.push(class_spec_from(&name, min_level)?);
    }
    if specs.is_empty() {
        return None;
    }
    Some(Predicate::ClassRequirement { specs, min_count })
}

/// `PRECLASSLEVELMAX:x,y=z` — at most `z` levels in each listed class.
///
/// There is no tester for this tag: `PreClassLevelMaxParser` rewrites it
/// into the *inverse* of `PRECLASS`, changing the kind to `class`, setting
/// the operator to `LT` and adding one to the operand — so
/// `PRECLASSLEVELMAX:Barbarian=1` is `!PRECLASS:Barbarian=2` — and clearing
/// `countMultiples` so each entry contributes 0 or 1 to the group's count.
/// Modelling it as the negated `ClassRequirement` at `z + 1` reproduces
/// that without a second tester.
pub(super) fn parse_class_level_max(parts: &[&str]) -> Option<Predicate> {
    let min_count = parts
        .iter()
        .find(|part| !part.trim().is_empty())
        .and_then(|part| part.trim().parse::<u32>().ok())
        .unwrap_or(1);
    let mut items = Vec::new();
    for part in parts
        .iter()
        .skip_while(|part| part.trim().parse::<u32>().is_ok() || part.trim().is_empty())
    {
        let trimmed = part.trim();
        if trimmed.is_empty() {
            continue;
        }
        // The level is required here.  A pair without one is not modelled:
        // the parser's own comment and its generic list parser disagree
        // about what the operand would be, and the third-party data always
        // states one, so guessing would be worse than staying visible.
        let (name, level) = trimmed.rsplit_once('=')?;
        let level = level.trim().parse::<u32>().ok()?;
        items.push(Predicate::Not(Box::new(Predicate::ClassRequirement {
            specs: vec![class_spec_from(name, level.saturating_add(1))?],
            min_count: 1,
        })));
    }
    if items.is_empty() {
        return None;
    }
    Some(Predicate::AtLeast {
        n: min_count,
        items,
    })
}

pub(super) fn parse_subclass(parts: &[&str]) -> Option<Predicate> {
    let names: Vec<String> = parts
        .iter()
        .skip(1)
        .map(|part| part.trim())
        .filter(|part| !part.is_empty() && part.parse::<u32>().is_err())
        .map(str::to_string)
        .collect();
    if names.is_empty() {
        None
    } else {
        Some(Predicate::Subclass { names })
    }
}

/// `PREPCLEVEL` counts character class levels only; monster / racial HD
/// are excluded.  PCGen syntax: `PREPCLEVEL:MIN=n,MAX=m` (either part
/// optional) and an optional `Q:` qualifier override.
pub(super) fn parse_pc_level(body: &str) -> Option<Predicate> {
    let body = body.strip_prefix("Q:").unwrap_or(body);
    let mut min: Option<u32> = None;
    let mut max: Option<u32> = None;
    for part in body
        .split(',')
        .map(str::trim)
        .filter(|part| !part.is_empty())
    {
        let (key, value) = part.split_once('=')?;
        let value = value.trim().parse::<u32>().ok()?;
        match key.trim().to_ascii_uppercase().as_str() {
            "MIN" => min = Some(value),
            "MAX" => max = Some(value),
            _ => return None,
        }
    }
    if min.is_none() && max.is_none() {
        None
    } else {
        Some(Predicate::CharacterClassLevel { min, max })
    }
}

/// `PRELEVEL:MIN=n,MAX=m` — total character level bounds.  The old
/// implementation read the first number and always treated it as a
/// minimum, so `PRELEVEL:MAX=10` became "at least 10th level" and
/// excluded exactly the characters it was meant to allow.
pub(super) fn parse_level(body: &str) -> Option<Predicate> {
    let body = body.strip_prefix("Q:").unwrap_or(body).trim();
    // Historical data and this workspace's own fixtures use the bare
    // form `PRELEVEL:3`; PCGen treats that as a minimum.
    if let Ok(min) = body.parse::<u32>() {
        return Some(Predicate::CharacterLevel {
            min: Some(min),
            max: None,
        });
    }
    let mut min: Option<u32> = None;
    let mut max: Option<u32> = None;
    for part in body
        .split(',')
        .map(str::trim)
        .filter(|part| !part.is_empty())
    {
        let (key, value) = part.split_once('=')?;
        let value = value.trim().parse::<u32>().ok()?;
        match key.trim().to_ascii_uppercase().as_str() {
            "MIN" => min = Some(value),
            "MAX" => max = Some(value),
            _ => return None,
        }
    }
    if min.is_none() && max.is_none() {
        None
    } else {
        Some(Predicate::CharacterLevel { min, max })
    }
}

/// `PRELEVELMAX:x` — maximum *class* level, excluding racial/monster HD.
/// The separate predicate already models that distinction.
pub(super) fn parse_level_max(body: &str) -> Option<Predicate> {
    let body = body.strip_prefix("Q:").unwrap_or(body).trim();
    let max = body.parse::<u32>().ok()?;
    Some(Predicate::CharacterClassLevel {
        min: None,
        max: Some(max),
    })
}

pub(super) fn parse_hit_dice(parts: &[&str]) -> Option<Predicate> {
    let mut min: Option<u32> = None;
    let mut max: Option<u32> = None;
    for part in parts
        .iter()
        .map(|part| part.trim())
        .filter(|part| !part.is_empty())
    {
        if let Some((key, value)) = part.split_once('=') {
            let value = value.trim().parse::<u32>().ok()?;
            match key.trim().to_ascii_uppercase().as_str() {
                "MIN" => min = Some(value),
                "MAX" => max = Some(value),
                _ => return None,
            }
        } else {
            min = Some(part.parse::<u32>().ok()?);
        }
    }
    if min.is_none() && max.is_none() {
        None
    } else {
        Some(Predicate::HitDice { min, max })
    }
}

pub(super) fn parse_deity(parts: &[&str]) -> Option<Predicate> {
    let min_count = parts.first()?.trim().parse::<u32>().ok()?;
    let names = parts
        .iter()
        .skip(1)
        .map(|part| {
            part.trim()
                .trim_end_matches(']')
                .trim()
                .to_ascii_lowercase()
        })
        .filter(|part| !part.is_empty() && part.parse::<u32>().is_err())
        .collect::<BTreeSet<_>>();
    if names.is_empty() {
        return None;
    }
    Some(Predicate::Deity {
        names,
        min_count: min_count.max(1),
    })
}

pub(super) fn parse_deity_align(parts: &[&str]) -> Option<Predicate> {
    let allowed = parts
        .iter()
        .filter(|part| !part.is_empty() && part.parse::<i32>().is_err())
        .map(|part| (*part).to_string())
        .collect::<Vec<_>>();
    if allowed.is_empty() {
        None
    } else {
        Some(Predicate::DeityAlignment { allowed })
    }
}

pub(super) fn parse_domain(body: &str) -> Option<Predicate> {
    let names = parse_qualified_names(body);
    if names.is_empty() {
        None
    } else {
        Some(Predicate::Domain { names })
    }
}
