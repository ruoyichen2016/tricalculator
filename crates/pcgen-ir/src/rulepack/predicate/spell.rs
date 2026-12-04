//! Predicates for spells, spell schools/subschools/descriptors, spell types,
//! spellbooks, spellcasting modes, and spell resistance.

use pcgen_core::Predicate;

/// `PRESRGTEQ:10` is "spell resistance of 10 or greater"; `PRESREQ:10` is
/// "exactly 10"; `PRESRLTEQ:10` is "10 or less".
pub(super) fn parse_spell_resistance(tag_upper: &str, body: &str) -> Option<Predicate> {
    let value = body
        .split(|ch: char| !ch.is_ascii_digit())
        .find(|part| !part.is_empty())
        .and_then(|part| part.parse::<i32>().ok())?;
    Some(match tag_upper {
        "PRESRGTEQ" => Predicate::SpellResistance {
            min: Some(value),
            max: None,
        },
        "PRESRLTEQ" => Predicate::SpellResistance {
            min: None,
            max: Some(value),
        },
        _ => Predicate::SpellResistance {
            min: Some(value),
            max: Some(value),
        },
    })
}

pub(super) fn parse_spell(parts: &[&str]) -> Option<Predicate> {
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
        Some(Predicate::KnownSpell { names })
    }
}

/// `PRESPELLSCHOOL:count,school=level` — at least `count` known spells are
/// of the listed schools at or above the stated levels.
///
/// Three things were wrong here.  The count was skipped and the entries
/// were joined with `all()`, so "at least x" became "every one of them";
/// the school was matched against the spell's *name* (see §5z), not its
/// `SCHOOL:`; and the value was taken from the first `=` rather than the
/// last.  `PreSpellSchoolParser` is the same list parser as
/// `PRESPELLSCHOOLSUB`, so this now lowers to the same shape.
pub(super) fn parse_spell_school(body: &str) -> Option<Predicate> {
    let (count_str, rest) = body.split_once(',')?;
    let count = count_str.trim().parse::<u32>().ok()?;
    let specs: Vec<pcgen_core::SpellSchoolSpec> = rest
        .split(',')
        .filter_map(|pair| {
            let (school, level) = pair.rsplit_once('=')?;
            let school = school.trim();
            if school.is_empty() {
                return None;
            }
            Some(pcgen_core::SpellSchoolSpec {
                school: school.to_string(),
                min_level: level.trim().parse::<u32>().ok()?,
            })
        })
        .collect();
    if specs.is_empty() {
        return None;
    }
    Some(Predicate::SpellSchool {
        specs,
        count: count.max(1),
    })
}

/// `PRESPELLDESCRIPTOR:count,descriptor=level` — at least `count` known
/// spells carry the listed descriptors at or above the stated levels.
///
/// `PreSpellDescriptorParser` is a list parser: the leading number is the
/// count, and each `y=z` pair is a sub-requirement.  Its tester returns
/// the *number* of known spells matching its one descriptor, and the list
/// wrapper sums the sub-requirements, so the pairs add up rather than
/// being alternatives.  The documented deprecated spelling (`y,x,z`) is
/// rejected by the reference parser too — `Integer.parseInt(elements[0])`
/// throws on a descriptor — so it is not supported here either.
pub(super) fn parse_spell_descriptor(body: &str) -> Option<Predicate> {
    let (count_str, rest) = body.split_once(',')?;
    let count = count_str.trim().parse::<u32>().ok()?;
    let specs: Vec<pcgen_core::SpellDescriptorSpec> = rest
        .split(',')
        .filter_map(|pair| {
            // The value is the *last* `=` segment, as everywhere else.
            let (descriptor, level) = pair.rsplit_once('=')?;
            let descriptor = descriptor.trim();
            if descriptor.is_empty() {
                return None;
            }
            Some(pcgen_core::SpellDescriptorSpec {
                descriptor: descriptor.to_string(),
                min_level: level.trim().parse::<u32>().ok()?,
            })
        })
        .collect();
    if specs.is_empty() {
        return None;
    }
    Some(Predicate::SpellDescriptor {
        specs,
        count: count.max(1),
    })
}

/// `PRESPELLSCHOOLSUB:count,subschool=level` — the same list shape and the
/// same summing count as `PRESPELLDESCRIPTOR`; only the spell property
/// being matched differs (`PreSpellSchoolSubTester` fills the sub-school
/// slot of `aggregateSpellList` where the descriptor tester fills the
/// descriptor slot).
pub(super) fn parse_spell_school_sub(body: &str) -> Option<Predicate> {
    let (count_str, rest) = body.split_once(',')?;
    let count = count_str.trim().parse::<u32>().ok()?;
    let specs: Vec<pcgen_core::SpellSchoolSubSpec> = rest
        .split(',')
        .filter_map(|pair| {
            let (subschool, level) = pair.rsplit_once('=')?;
            let subschool = subschool.trim();
            if subschool.is_empty() {
                return None;
            }
            Some(pcgen_core::SpellSchoolSubSpec {
                subschool: subschool.to_string(),
                min_level: level.trim().parse::<u32>().ok()?,
            })
        })
        .collect();
    if specs.is_empty() {
        return None;
    }
    Some(Predicate::SpellSchoolSub {
        specs,
        count: count.max(1),
    })
}

/// `PRESPELLTYPE:count,type=level,type=level` — the character has spell slots
/// of that type at that level.
///
/// `PreSpellTypeParser` is a list parser, so the leading number is the count
/// and each pair is a sub-requirement; `PreSpellTypeTester` passes the type
/// straight to `countSpellCastTypeLevel`, which matches it against the
/// class's `FACT:SpellType` *text* — with `Any` as the wildcard — so a type
/// the typed `SpellPowerType` has never heard of, such as the data's
/// `Shadow Magic`, is an ordinary string here.
///
/// The pair is split on its *last* `=`, because that is how the reference
/// finds the value: it reads `tokens[tokens.length - 1]` as the level and
/// rebuilds the key from the rest.  `ANY` is legal for this parser and the
/// tester's `NumberFormatException` handler turns it into level 1; anything
/// else that is not a number makes the parser throw, so it stays
/// unsupported rather than guessing.
pub(super) fn parse_spell_type(body: &str) -> Option<Predicate> {
    let (count_str, rest) = body.split_once(',')?;
    let count = count_str.trim().parse::<u32>().ok()?;
    let specs: Vec<pcgen_core::SpellTypeSpec> = rest
        .split(',')
        .filter_map(|pair| {
            let (spell_type, level) = pair.rsplit_once('=')?;
            let spell_type = spell_type.trim();
            if spell_type.is_empty() {
                return None;
            }
            let level = level.trim();
            let min_level = if level.eq_ignore_ascii_case("any") {
                1
            } else {
                level.parse::<u32>().ok()?
            };
            Some(pcgen_core::SpellTypeSpec {
                spell_type: (!spell_type.eq_ignore_ascii_case("any"))
                    .then(|| spell_type.to_string()),
                min_level,
            })
        })
        .collect();
    if specs.is_empty() {
        return None;
    }
    Some(Predicate::SpellType {
        specs,
        count: count.max(1),
    })
}

/// `PRESPELLBOOK:YES` — requires a spellbook.
pub(super) fn parse_spellbook(body: &str) -> Option<Predicate> {
    match body.trim().to_ascii_uppercase().as_str() {
        "YES" => Some(Predicate::HasSpellbook),
        "NO" => Some(Predicate::Not(Box::new(Predicate::HasSpellbook))),
        _ => None,
    }
}

/// `PRESPELLCAST:MEMORIZE=Y|N,TYPE=<spell type>` — one sub-requirement per
/// comma token, in a group whose operand is the default 1, so two tokens
/// mean "at least one of them holds".
///
/// `PreSpellCastParser` splits on commas and builds either a
/// `spellcast.memorize` or a `spellcast.type` sub-requirement; any other
/// token makes it throw.  The type is compared as *text* against
/// `PCClass.getSpellType`, which returns the class's `FACT:SpellType`
/// verbatim (or `None`), so a value like `Arcane=1` names no class and is
/// false rather than unreadable.
///
/// The previous lowering read only the first token of either kind, so
/// `PRESPELLCAST:TYPE=Arcane,TYPE=Divine` — nine occurrences in the
/// third-party data — tested Arcane alone instead of "either".
pub(super) fn parse_spellcast(parts: &[&str]) -> Option<Predicate> {
    let mut items = Vec::new();
    for token in parts
        .iter()
        .map(|part| part.trim())
        .filter(|part| !part.is_empty())
    {
        let upper = token.to_ascii_uppercase();
        if upper.starts_with("MEMORIZE") {
            // `MEMORIZE=Y` is a prepared caster; the reference reads
            // anything not starting with `N` as `Y`, so `MEMORIZE=Yes`
            // lands on the same side.
            let value = token.split_once('=')?.1.trim().to_ascii_uppercase();
            items.push(Predicate::CastingTypeIs {
                prepared: !value.starts_with('N'),
            });
        } else if upper.starts_with("TYPE") {
            // `token.substring(5)`, so `TYPE=X` and `TYPE.X` both yield
            // `X`; a token shorter than five characters throws in the
            // reference and stays unsupported here.
            items.push(Predicate::HasSpellType {
                spell_type: token.get(5..)?.trim().to_string(),
            });
        } else {
            return None;
        }
    }
    match items.len() {
        0 => None,
        1 => items.pop(),
        // The parser drops the wrapper only for a single sub-requirement;
        // with more it keeps the group, whose operator is GTEQ and whose
        // operand is the default 1.
        _ => Some(Predicate::AtLeast { n: 1, items }),
    }
}
