//! Predicates for abilities, feats, special abilities (`PRESA`), skills
//! (`PRESKILL`, `PRESKILLTOT`, `PRECSKILL`), and languages (`PRELANG`).

use super::strip_type_prefix;
use pcgen_core::Predicate;

/// `PREABILITY:x,CATEGORY=y,z` / `PREFEAT:x,z` — at least `x` of the wanted
/// abilities are held and none of the bracketed exclusions are.
pub(super) fn parse_ability_or_feat(tag_upper: &str, parts: &[&str]) -> Option<Predicate> {
    let category = if tag_upper == "PREFEAT" {
        "Feat".to_string()
    } else {
        parts
            .iter()
            .find_map(|part| {
                let trimmed = part.trim();
                let (name, value) = trimmed.split_once('=')?;
                name.eq_ignore_ascii_case("CATEGORY")
                    .then(|| value.trim().to_string())
            })
            .unwrap_or_else(|| "Ability".to_string())
    };
    let min_count = parts
        .iter()
        .find(|part| !part.trim().is_empty())
        .and_then(|part| part.trim().parse::<u32>().ok())
        .unwrap_or(1);
    let mut wanted = Vec::new();
    let mut excluded = Vec::new();
    for part in parts
        .iter()
        .skip_while(|part| part.trim().parse::<u32>().is_ok() || part.trim().is_empty())
    {
        let trimmed = part.trim();
        if trimmed.is_empty() {
            continue;
        }
        // `CHECKMULT` is a modifier flag, not an ability name.
        if trimmed.eq_ignore_ascii_case("CHECKMULT") {
            continue;
        }
        // `CATEGORY=x` / `CATEGORY.x` is the qualifier already read above.
        let upper = trimmed.to_ascii_uppercase();
        if upper.starts_with("CATEGORY=") || upper.starts_with("CATEGORY.") {
            continue;
        }
        // `TYPE=X` and `TYPE.X` name an ability type.
        if let Some(kind) = strip_type_prefix(trimmed) {
            wanted.push(pcgen_core::AbilityRef::Type(kind.to_string()));
            continue;
        }
        // `[Name]` is an exclusion, per the reference's examples.
        if let Some(name) = trimmed.strip_prefix('[').and_then(|r| r.strip_suffix(']')) {
            if !name.trim().is_empty() {
                excluded.push(name.trim().to_string());
            }
            continue;
        }
        // An ability name may itself contain `=`: `Weapon Focus (TYPE=Bow)`
        // is one name, and the reference splits it into key `Weapon Focus`
        // plus sub-key `TYPE=Bow`, then resolves that sub-key against the
        // ability's association list and the weapon proficiency's types.
        // That is not modelled here, so the text is kept verbatim: it will
        // fail to match rather than silently match any `Weapon Focus`.
        wanted.push(pcgen_core::AbilityRef::Name(trimmed.to_string()));
    }
    if wanted.is_empty() && excluded.is_empty() {
        return None;
    }
    Some(Predicate::AbilityRequirement {
        category,
        wanted,
        excluded,
        min_count,
    })
}

/// `PRESA:count,name,name` — the character has special abilities whose names
/// start with these texts.  `PreSpecialAbilityTester` counts, per listed
/// text, how many of the character's abilities start with it, and the list
/// wrapper sums those counts.
pub(super) fn parse_special_ability(body: &str) -> Option<Predicate> {
    let (count_str, rest) = body.split_once(',')?;
    let min_count = count_str.trim().parse::<u32>().ok()?;
    let prefixes: Vec<String> = rest
        .split(',')
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .map(str::to_string)
        .collect();
    if prefixes.is_empty() {
        return None;
    }
    Some(Predicate::SpecialAbility {
        prefixes,
        min_count: min_count.max(1),
    })
}

/// `PRESKILLTOT:Spot,Listen,Search=30` — the character's total ranks across
/// the listed skills.
///
/// `PreSkillTotalParser` splits the formula on commas and reads a `=value`
/// off any token carrying one — the *last* such token wins, and a formula
/// with none leaves the total at 0 — then marks every sub-requirement
/// `totalValues`, which makes `PreSkillTester` add the ranks of the matching
/// skills instead of stopping at the first.  A value that is not a number is
/// malformed: the reference's `Integer.parseInt` throws on it, and the
/// reference splits on the *first* `=`, so a skill name containing one
/// cannot be written here.
pub(super) fn parse_skill_total(parts: &[&str]) -> Option<Predicate> {
    let mut total = 0i32;
    let mut specs: Vec<pcgen_core::SkillSpec> = Vec::new();
    for part in parts.iter().map(|part| part.trim()) {
        if part.is_empty() {
            continue;
        }
        let (name, value) = match part.split_once('=') {
            Some((name, value)) => (name.trim(), Some(value.trim())),
            None => (part, None),
        };
        if let Some(value) = value {
            total = value.parse::<i32>().ok()?;
        }
        // An empty name is kept: the reference accepts `PRESKILLTOT:=1`
        // and it simply matches no skill, which is a truthful answer and
        // better than calling the tag unknown.
        let (is_type, name) = match strip_type_prefix(name) {
            Some(kind) => (true, kind.to_string()),
            None => (false, name.to_string()),
        };
        specs.push(pcgen_core::SkillSpec { name, is_type });
    }
    if specs.is_empty() {
        return None;
    }
    Some(Predicate::SkillTotal { specs, total })
}

/// `PRESKILL:x,y=z,y=z` — at least `x` of the listed skills have `z` ranks.
pub(super) fn parse_skill(parts: &[&str]) -> Option<Predicate> {
    let min_count = parts
        .iter()
        .find(|part| !part.trim().is_empty())
        .and_then(|part| part.trim().parse::<u32>().ok())
        .unwrap_or(1);
    let mut specs: Vec<pcgen_core::SkillRequirement> = Vec::new();
    for part in parts
        .iter()
        .skip_while(|part| part.trim().parse::<u32>().is_ok() || part.trim().is_empty())
    {
        let trimmed = part.trim();
        if trimmed.is_empty() {
            continue;
        }
        // The reference splits the part on every `=` and takes the value
        // from the *last* segment, so a skill name may itself contain `=`:
        // `Knowledge (TYPE=Other)=3` is three ranks in the skill named
        // `Knowledge (TYPE=Other)`. When that last segment is not a number
        // the whole part is the key and the value falls back to the count,
        // which is how `TYPE=Knowledge` (three ranks in a Knowledge-type
        // skill) is written.
        let (name, min_ranks) = match trimmed.rsplit_once('=') {
            Some((name, value)) => match value.trim().parse::<u32>() {
                Ok(ranks) => (name.trim().to_string(), ranks),
                Err(_) => (trimmed.to_string(), min_count),
            },
            // `PRESKILL` requires a value; a bare name is malformed.
            None => return None,
        };
        if name.is_empty() {
            return None;
        }
        let (is_type, name) = match strip_type_prefix(&name) {
            Some(kind) => (true, kind.to_string()),
            None => (false, name),
        };
        specs.push(pcgen_core::SkillRequirement {
            name,
            is_type,
            min_ranks,
        });
    }
    if specs.is_empty() {
        return None;
    }
    Some(Predicate::SkillRanks { specs, min_count })
}

/// `PRECSKILL:x,y,y` — at least `x` of the listed skills are class skills.
///
/// Unlike `PRESKILL` there is no `=z`: the value is just a skill selector,
/// and the question is whether the character's classes make it a class
/// skill.  `PreCSkillParser` is a list parser, so the first part is the
/// count and the rest are names or `TYPE.Text`.
pub(super) fn parse_class_skill(parts: &[&str]) -> Option<Predicate> {
    let min_count = parts
        .iter()
        .find(|part| !part.trim().is_empty())
        .and_then(|part| part.trim().parse::<u32>().ok())
        .unwrap_or(1);
    let specs: Vec<pcgen_core::SkillSpec> = parts
        .iter()
        .skip_while(|part| part.trim().parse::<u32>().is_ok() || part.trim().is_empty())
        .map(|part| part.trim())
        .filter(|part| !part.is_empty())
        .map(|part| match strip_type_prefix(part) {
            Some(kind) => pcgen_core::SkillSpec {
                name: kind.to_string(),
                is_type: true,
            },
            None => pcgen_core::SkillSpec {
                name: part.to_string(),
                is_type: false,
            },
        })
        .collect();
    if specs.is_empty() {
        return None;
    }
    Some(Predicate::ClassSkill { specs, min_count })
}

pub(super) fn parse_lang(parts: &[&str]) -> Option<Predicate> {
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
        Some(Predicate::Language { names })
    }
}
