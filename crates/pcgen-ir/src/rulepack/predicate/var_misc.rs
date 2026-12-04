//! Predicates for variables (`PREVAR*`), facts (`PREFACT`/`PREFACTSET`),
//! campaigns (`PRECAMPAIGN`), rule toggles (`PRERULE`), and generic tags
//! (`PRETYPE`).

use pcgen_core::Predicate;

pub(super) fn parse_var(tag_upper: &str, body: &str) -> Option<Predicate> {
    let (name, value) = if let Some((name, value)) = body.split_once('=') {
        (name.trim().to_string(), value.trim().to_string())
    } else {
        let mut fields = body.split(',');
        (
            fields.next()?.trim().to_string(),
            fields.next()?.trim().to_string(),
        )
    };
    let Ok(value) = value.parse::<i32>() else {
        // Symbolic form such as `PREVARGT:%CHOICE,STR`.
        return match tag_upper {
            "PREVARGT" | "PREVARGTEQ" | "PREVARLT" | "PREVARLTEQ" => {
                Some(Predicate::VariableCompare {
                    left: name,
                    right: value,
                    greater: matches!(tag_upper, "PREVARGT" | "PREVARGTEQ"),
                    // The `GT`/`GTEQ` and `LT`/`LTEQ` pairs differ only in
                    // the boundary, and this path used to lose it.
                    strict: matches!(tag_upper, "PREVARGT" | "PREVARLT"),
                })
            }
            "PREVAREQ" | "PREVARNEQ" => Some(Predicate::VariableEquals {
                left: name,
                right: value,
                equals: tag_upper == "PREVAREQ",
            }),
            _ => None,
        };
    };
    let (min, max) = match tag_upper {
        "PREVARGTEQ" => (Some(value), None),
        "PREVARLTEQ" => (None, Some(value)),
        // The strict forms become the inclusive bound one step in,
        // which is exact for the integer variables this engine models
        // (`x > 5` is `x >= 6`).  PCGen's own variables are floats, where
        // the two are not the same, so this shift is only sound because
        // `EffectState::variables` is an integer map.
        "PREVARGT" => (Some(value + 1), None),
        "PREVARLT" => (None, Some(value - 1)),
        _ => (Some(value), Some(value)),
    };
    let predicate = Predicate::Variable { name, min, max };
    if tag_upper == "PREVARNEQ" {
        Some(Predicate::Not(Box::new(predicate)))
    } else {
        Some(predicate)
    }
}

/// `PREFACT:count,location,Fact=Value[,Fact=Value...]` — at least `count`
/// objects in `location` have the named fact set to the given value.
///
/// Only the locations the runtime models are lowered: `PreFactParser`
/// checks the location against `OutputDB`, whose names are facet-backed
/// iterables, and claiming a location we cannot enumerate would turn a
/// prerequisite into a silent "no".  Anything else stays unsupported so it
/// is visible.  A value containing `|` is malformed — the parser throws on
/// it — and is likewise left unsupported rather than truncated.
pub(super) fn parse_fact(body: &str) -> Option<Predicate> {
    let (count_str, rest) = body.split_once(',')?;
    let min_count = count_str.trim().parse::<u32>().ok()?;
    let (location, specs_str) = rest.split_once(',')?;
    let location = location.trim().to_ascii_lowercase();
    if location != "abilities" && location != "race" {
        return None;
    }
    let specs: Vec<pcgen_core::FactSpec> = specs_str
        .split(',')
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .map(|part| {
            let (name, value) = part.split_once('=')?;
            let name = name.trim();
            if name.is_empty() || value.contains('|') {
                return None;
            }
            Some(pcgen_core::FactSpec {
                name: name.to_string(),
                value: value.trim().to_string(),
            })
        })
        .collect::<Option<Vec<_>>>()?;
    if specs.is_empty() {
        return None;
    }
    Some(Predicate::Fact {
        location,
        specs,
        min_count: min_count.max(1),
    })
}

/// `PRECAMPAIGN:count,y,y` — at least `count` of the listed data sets are
/// loaded.
///
/// The selectors are not `name=value` pairs in the usual sense: PCGen's
/// list parser sees `BOOKTYPE=Core Rules`, fails to read `Core Rules` as a
/// number, and keeps the whole `BOOKTYPE=Core Rules` as the key with the
/// count as the operand.  So the prefix is the selector kind and the rest
/// is its argument.
pub(super) fn parse_campaign(body: &str) -> Option<Predicate> {
    let (count_str, rest) = body.split_once(',')?;
    let min_count = count_str.trim().parse::<u32>().ok()?;
    let specs: Vec<pcgen_core::CampaignSpec> = rest
        .split(',')
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .map(|part| {
            // Longest prefix first: `INCLUDES=` is not a prefix of
            // `INCLUDESBOOKTYPE=`, but reading it first is clearer.
            for (prefix, build) in [
                (
                    "INCLUDESBOOKTYPE=",
                    pcgen_core::CampaignSpec::IncludesBookType
                        as fn(String) -> pcgen_core::CampaignSpec,
                ),
                ("INCLUDES=", pcgen_core::CampaignSpec::Includes),
                ("BOOKTYPE=", pcgen_core::CampaignSpec::BookType),
            ] {
                if let Some(value) = part
                    .get(..prefix.len())
                    .filter(|head| head.eq_ignore_ascii_case(prefix))
                    .map(|_| part[prefix.len()..].trim())
                    .filter(|value| !value.is_empty())
                {
                    return build(value.to_string());
                }
            }
            pcgen_core::CampaignSpec::Key(part.to_string())
        })
        .collect();
    if specs.is_empty() {
        return None;
    }
    Some(Predicate::Campaign { specs, min_count })
}

pub(super) fn parse_type(parts: &[&str]) -> Option<Predicate> {
    let tag = parts
        .iter()
        .rev()
        .find(|part| !part.is_empty() && part.parse::<i32>().is_err())
        .map(|part| (*part).to_string())?;
    Some(Predicate::HasTag { tag })
}

/// `PRERULE:1,SYS_DWS_RACIAL[,SYS_DWS_EXTRA]` — game-mode rule toggles.
/// We lower to a rule-enabled predicate per rule name.
pub(super) fn parse_rule(parts: &[&str]) -> Option<Predicate> {
    let rules: Vec<Predicate> = parts
        .iter()
        .filter(|part| !part.is_empty() && part.parse::<i32>().is_err())
        .map(|rule| Predicate::RuleEnabled {
            rule: (*rule).to_string(),
        })
        .collect();
    match rules.len() {
        0 => None,
        1 => rules.into_iter().next(),
        _ => Some(Predicate::All(rules)),
    }
}
