//! Predicates for character identity, stats, alignment, race, size, templates,
//! vision, physical traits (legs/hands), and movement.

use pcgen_core::Predicate;
use std::collections::BTreeSet;

pub(super) fn parse_stat(parts: &[&str]) -> Option<Predicate> {
    let part = parts.iter().skip(1).find(|part| part.contains('='))?;
    let (stat, score) = part.split_once('=')?;
    Some(Predicate::Stat {
        stat: stat.trim().to_ascii_uppercase(),
        min: score.parse::<i32>().ok(),
        max: None,
    })
}

/// `PREVISION:x,y=z,y=z` — at least `x` of the listed vision types, each at
/// the stated distance (`ANY` for any distance).
pub(super) fn parse_vision(parts: &[&str]) -> Option<Predicate> {
    let min_count = parts
        .iter()
        .find(|part| !part.trim().is_empty())
        .and_then(|part| part.trim().parse::<u32>().ok())
        .unwrap_or(1);
    let specs: Vec<pcgen_core::VisionSpec> = parts
        .iter()
        .skip_while(|part| part.trim().parse::<u32>().is_ok() || part.trim().is_empty())
        .filter_map(|part| {
            let (kind, distance) = part.split_once('=')?;
            let kind = kind.trim();
            if kind.is_empty() {
                return None;
            }
            Some(pcgen_core::VisionSpec {
                kind: kind.to_string(),
                min_distance: if distance.trim().eq_ignore_ascii_case("any") {
                    None
                } else {
                    Some(distance.trim().parse::<u32>().ok()?)
                },
            })
        })
        .collect();
    if specs.is_empty() {
        return None;
    }
    Some(Predicate::Vision { specs, min_count })
}

/// `PREGENDER:M` — the gender must start with the text, case sensitively.
pub(super) fn parse_gender(parts: &[&str]) -> Option<Predicate> {
    let prefix = parts
        .iter()
        .map(|part| part.trim())
        .find(|part| !part.is_empty() && part.parse::<u32>().is_err())?
        .to_string();
    Some(Predicate::Gender { prefix })
}

/// `PRECHARACTERTYPE:count,type,type` — the character's type is one of them.
///
/// `PreCharactertypeParser` is a list parser, so the leading number is the
/// count; `PreCharactertypeTester` compares the character type with each
/// listed key and the wrapper sums the matches.
pub(super) fn parse_character_type(parts: &[&str]) -> Option<Predicate> {
    let min_count = parts
        .iter()
        .find(|part| !part.trim().is_empty())
        .and_then(|part| part.trim().parse::<u32>().ok())
        .unwrap_or(1);
    let types: Vec<String> = parts
        .iter()
        .skip_while(|part| part.trim().parse::<u32>().is_ok() || part.trim().is_empty())
        .map(|part| part.trim())
        .filter(|part| !part.is_empty())
        .map(str::to_string)
        .collect();
    if types.is_empty() {
        return None;
    }
    Some(Predicate::CharacterType { types, min_count })
}

/// `PRERACE:x,y,y` — at least `x` of the listed specs must describe the race.
/// The reference allows a name, the `%` wildcard, `TYPE=`, `RACETYPE=`
/// and `RACESUBTYPE=`. Only names were handled, so 1,141 of the RSRD's
/// 2,131 values could never match — including 929 bare `%`, which the
/// reference defines as matching any race.
pub(super) fn parse_race(parts: &[&str]) -> Option<Predicate> {
    let min_count = parts
        .iter()
        .find(|part| !part.trim().is_empty())
        .and_then(|part| part.trim().parse::<u32>().ok())
        .unwrap_or(1);
    let specs: Vec<pcgen_core::RaceSpec> = parts
        .iter()
        .skip_while(|part| part.trim().parse::<u32>().is_ok() || part.trim().is_empty())
        .map(|part| part.trim().trim_matches(['[', ']']).trim())
        .filter(|part| !part.is_empty())
        .map(parse_race_spec)
        .collect();
    if specs.is_empty() {
        return None;
    }
    Some(Predicate::RaceMatches { specs, min_count })
}

/// One value of a `PRERACE` list.
fn parse_race_spec(value: &str) -> pcgen_core::RaceSpec {
    let trimmed = value.trim();
    for (prefix, make) in [
        (
            "TYPE=",
            pcgen_core::RaceSpec::TypeTag as fn(String) -> pcgen_core::RaceSpec,
        ),
        ("RACETYPE=", pcgen_core::RaceSpec::CreatureType),
        ("RACESUBTYPE=", pcgen_core::RaceSpec::Subtype),
    ] {
        if trimmed.len() > prefix.len() && trimmed[..prefix.len()].eq_ignore_ascii_case(prefix) {
            return make(trimmed[prefix.len()..].trim().to_string());
        }
    }
    if trimmed.contains('%') {
        return pcgen_core::RaceSpec::Pattern(trimmed.to_string());
    }
    pcgen_core::RaceSpec::Name(trimmed.to_string())
}

/// `PREALIGN:LG,NG,CG` — the character's alignment must be one of these.
///
/// `PreAlignParser` does no validation at all: it sets the key to the raw
/// text and `PreAlignTester` looks that key up among the game mode's
/// alignments.  Numbers are therefore *not* a different syntax to be
/// filtered out — the Book of Erotic Fantasy writes `PREALIGN:0,1,3,4,6,7`
/// and no vendored alignment file defines a numeric key (the `SORTKEY`s
/// are `1a`..`3c`, and nothing looks those up).  Such a requirement can
/// never match, which is the correct outcome; discarding it, as filtering
/// the numbers out did, left those prestige classes with no alignment
/// restriction at all.
pub(super) fn parse_align(parts: &[&str]) -> Option<Predicate> {
    let allowed = parts
        .iter()
        .map(|part| part.trim())
        .filter(|part| !part.is_empty())
        .map(str::to_string)
        .collect::<Vec<_>>();
    if allowed.is_empty() {
        None
    } else {
        Some(Predicate::Alignment { allowed })
    }
}

/// Base creature size comparisons (PCGen `PREBASESIZEx`).
pub(super) fn parse_base_size(tag_upper: &str, parts: &[&str]) -> Option<Predicate> {
    let size = parts
        .iter()
        .rev()
        .find(|part| !part.is_empty())?
        .to_string();
    match tag_upper {
        "PREBASESIZEEQ" => Some(Predicate::All(vec![
            Predicate::SizeAtLeast { size: size.clone() },
            Predicate::SizeAtMost { size },
        ])),
        "PREBASESIZELTEQ" => Some(Predicate::SizeAtMost { size }),
        "PREBASESIZELT" => {
            // Strictly smaller: <= AND NOT ==.
            Some(Predicate::All(vec![
                Predicate::SizeAtMost { size: size.clone() },
                Predicate::Not(Box::new(Predicate::SizeAtLeast { size })),
            ]))
        }
        _ => None,
    }
}

/// `PRESIZEEQ` / `PRESIZEGTEQ` / `PRESIZELT` / `PRESIZELTEQ` / `PRESIZEGT`
/// use the creature's current size.
pub(super) fn parse_size(tag_upper: &str, parts: &[&str]) -> Option<Predicate> {
    let size = parts.iter().rev().find(|part| !part.is_empty())?;
    let size = pcgen_core::normalize_size(size);
    match tag_upper {
        "PRESIZEEQ" => Some(Predicate::All(vec![
            Predicate::SizeAtLeast { size: size.clone() },
            Predicate::SizeAtMost { size },
        ])),
        "PRESIZEGTEQ" => Some(Predicate::SizeAtLeast { size }),
        "PRESIZELTEQ" => Some(Predicate::SizeAtMost { size }),
        "PRESIZELT" => Some(Predicate::All(vec![
            Predicate::SizeAtMost { size: size.clone() },
            Predicate::Not(Box::new(Predicate::SizeAtLeast { size })),
        ])),
        "PRESIZEGT" => Some(Predicate::All(vec![
            Predicate::SizeAtLeast { size: size.clone() },
            Predicate::Not(Box::new(Predicate::SizeAtMost { size })),
        ])),
        _ => None,
    }
}

/// `PRELEGS`, `PRELEGSEQ`/`GT`/`GTEQ`/`LT`/`LTEQ`/`NEQ` — how many legs the
/// character stands on.
///
/// `PreLegsParser` maps the kind's suffix straight onto the operator, with
/// an empty suffix meaning `gteq`, and puts the whole formula in the
/// operand — which `PreLegsTester` reads with `Integer.parseInt`, so
/// anything but a number is an error rather than a value to interpret.
///
/// The seven spellings are one comparison in four directions, and the
/// strict and equality forms are built from the two predicates this
/// codebase already has (`>=` and `<=`) rather than adding four more
/// variants: `> n` is `not (<= n)`, `< n` is `not (>= n)`, `= n` is both,
/// and `!= n` is neither.  That is exact for a count of legs, which is an
/// integer.
pub(super) fn parse_legs(tag_upper: &str, body: &str) -> Option<Predicate> {
    let count = body.trim().parse::<u32>().ok()?;
    let at_least = Predicate::LegsAtLeast { count };
    let at_most = Predicate::LegsAtMost { count };
    Some(match tag_upper {
        // The bare spelling is the reference's `gteq` default.
        "PRELEGS" | "PRELEGSGTEQ" => at_least,
        "PRELEGSLTEQ" => at_most,
        "PRELEGSGT" => Predicate::Not(Box::new(at_most)),
        "PRELEGSLT" => Predicate::Not(Box::new(at_least)),
        "PRELEGSEQ" => Predicate::All(vec![at_least, at_most]),
        "PRELEGSNEQ" => Predicate::Not(Box::new(Predicate::All(vec![at_least, at_most]))),
        _ => return None,
    })
}

/// `PREAGESET:1,Middle Age` — age category gate.
pub(super) fn parse_age_set(parts: &[&str]) -> Option<Predicate> {
    let category = parts
        .iter()
        .rev()
        .find(|part| !part.is_empty() && part.parse::<i32>().is_err())
        .map(|part| (*part).to_string())?;
    Some(Predicate::AgeCategory { category })
}

/// `PRERACETYPE:Humanoid` — race type tag match.
pub(super) fn parse_race_type(parts: &[&str]) -> Option<Predicate> {
    let type_tag = parts
        .iter()
        .rev()
        .find(|part| !part.is_empty() && part.parse::<i32>().is_err())
        .map(|part| (*part).to_string())?;
    Some(Predicate::RaceType { type_tag })
}

/// `PREREGION:Varisia` — the character's home region starts with the given
/// text, case-insensitively.
///
/// The whole body is one prefix, commas included: it is a *prefix* test,
/// not a list.  PCGen's `AbstractPrerequisiteSimpleParser` sets the key
/// to the entire formula, and the data depends on that --
/// `PREREGION:Elorii Nations,Dwarven Enclaves` is written against a
/// region literally named that, and matches nothing else.
pub(super) fn parse_region(body: &str) -> Option<Predicate> {
    let body = body.strip_prefix("Q:").unwrap_or(body).trim();
    if body.is_empty() {
        return None;
    }
    Some(Predicate::Region {
        prefix: body.to_string(),
    })
}

/// `PRETEMPLATE:n,A,B` — character has at least `n` of the listed templates.
pub(super) fn parse_template(parts: &[&str]) -> Option<Predicate> {
    let min_count = parts.first()?.trim().parse::<u32>().ok()?;
    let names = parts
        .iter()
        .skip(1)
        .map(|part| part.trim().trim_end_matches(']').trim())
        .filter(|part| !part.is_empty() && part.parse::<i32>().is_err())
        .map(|part| part.to_ascii_lowercase())
        .collect::<BTreeSet<_>>();
    if names.is_empty() {
        return None;
    }
    Some(Predicate::TemplateCount {
        names,
        min_count: min_count.max(1),
    })
}

/// `PREHANDSGTEQ:n` / `PREHANDSEQ:n` / `PREHANDSGT:n` / `PREHANDSLTEQ:n` — hand count.
pub(super) fn parse_hands(tag_upper: &str, body: &str) -> Option<Predicate> {
    match tag_upper {
        "PREHANDSLTEQ" => Some(Predicate::HandsAtMost {
            count: body
                .split(|ch: char| !ch.is_ascii_digit())
                .find(|part| !part.is_empty())
                .and_then(|part| part.parse::<u32>().ok())?,
        }),
        // Strictly more than n hands: at least n + 1.
        "PREHANDSGT" => Some(Predicate::HandsAtLeast {
            count: body
                .split(|ch: char| !ch.is_ascii_digit())
                .find(|part| !part.is_empty())
                .and_then(|part| part.parse::<u32>().ok())?
                .saturating_add(1),
        }),
        "PREHANDSGTEQ" => Some(Predicate::HandsAtLeast {
            count: body.trim().parse::<u32>().ok()?,
        }),
        "PREHANDSEQ" => {
            let count = body.trim().parse::<u32>().ok()?;
            Some(Predicate::All(vec![
                Predicate::HandsAtLeast { count },
                Predicate::HandsAtMost { count },
            ]))
        }
        _ => None,
    }
}

/// `PREMOVE:x,Mode=rate,Mode2=rate2[|TYPE=...]` — at least `x` of the
/// listed movement modes meet their minimum rate.
pub(super) fn parse_move(body: &str) -> Option<Predicate> {
    let body = body.split('|').next()?.trim();
    let mut fields = body
        .split(',')
        .map(str::trim)
        .filter(|part| !part.is_empty());
    let min_count = fields
        .next()
        .and_then(|part| part.parse::<u32>().ok())
        .unwrap_or(1)
        .max(1);
    let mut specs = Vec::new();
    for movement in fields {
        let (mode, rate) = movement.split_once('=')?;
        let mode = mode.trim().to_ascii_lowercase();
        let feet = rate.trim().parse::<u32>().ok()?;
        if mode.is_empty() {
            return None;
        }
        specs.push(pcgen_core::MovementSpec {
            mode,
            feet: feet.max(1),
        });
    }
    if specs.is_empty() {
        return None;
    }
    if min_count == 1 {
        match <[pcgen_core::MovementSpec; 1]>::try_from(specs) {
            Ok([spec]) => Some(Predicate::MovementAtLeast {
                mode: spec.mode,
                feet: spec.feet,
            }),
            Err(specs) => Some(Predicate::MovementCount { min_count, specs }),
        }
    } else {
        Some(Predicate::MovementCount { min_count, specs })
    }
}
