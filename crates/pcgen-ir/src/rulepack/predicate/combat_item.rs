//! Predicates for combat statistics (BAB, saves, damage reduction, reach),
//! weapon/armor/shield proficiencies, wield categories, equipment, and items.

use super::parse_qualified_names;
use pcgen_core::Predicate;

/// `PREATT` / `PRETOTALAB` — minimum total base attack bonus.
pub(super) fn parse_total_bab(body: &str) -> Option<Predicate> {
    let body = body.strip_prefix("Q:").unwrap_or(body).trim();
    let min = body.parse::<u32>().ok()?;
    Some(Predicate::TotalBab { min })
}

/// `PREUATT:x` — the largest base attack bonus any single class contributes.
///
/// The reference calls it an "unarmed attack bonus" and the tester is named
/// `PreUnarmedAttackTester`, but the body is `Math.max` over each class's own
/// `baseAttackBonus`, so it is a per-class maximum rather than the character's
/// total.  The operand is read with `Integer.parseInt`, so a non-numeric one
/// is malformed.
pub(super) fn parse_highest_class_bab(body: &str) -> Option<Predicate> {
    let min = body.trim().parse::<i32>().ok()?;
    Some(Predicate::HighestClassBab { min })
}

/// `PRECHECK:n,Save=value` / `PRECHECKBASE:n,Save=value` — at least `n` of
/// the listed saves meet their minimum.
///
/// `PreCheckParser` handles both kinds as a list parser: the leading
/// number is the count, and each remaining part is split on the *last*
/// `=` (see §5t) into a save name and its minimum.  The old lowering read
/// only the first `=` part and dropped the count, so
/// `PRECHECKBASE:2,Fortitude=5,Reflex=3` became "Fortitude >= 5" — a
/// stricter test than the reference's "either".
pub(super) fn parse_check(tag_upper: &str, parts: &[&str]) -> Option<Predicate> {
    let base = tag_upper == "PRECHECKBASE";
    let min_count = parts
        .iter()
        .find(|part| !part.trim().is_empty())
        .and_then(|part| part.trim().parse::<u32>().ok())
        .unwrap_or(1);
    let specs: Vec<pcgen_core::SaveSpec> = parts
        .iter()
        .skip_while(|part| part.trim().parse::<u32>().is_ok() || part.trim().is_empty())
        .filter_map(|part| {
            let (save, value) = part.trim().rsplit_once('=')?;
            let save = save.trim();
            if save.is_empty() {
                return None;
            }
            Some(pcgen_core::SaveSpec {
                save: save.to_string(),
                min: value.trim().parse::<i32>().ok()?,
            })
        })
        .collect();
    if specs.is_empty() {
        return None;
    }
    Some(Predicate::Check {
        base,
        specs,
        min_count,
    })
}

/// `PREDR:count,Type=Value,Type=Value` — at least `count` of the listed
/// damage reductions hold.
///
/// `PreDamageReductionParser` tokenises each pair on `=` *or* `.`, so
/// `Good=10` and `Good.10` are the same, and a pair with no value defaults
/// to 0.  A value that is not an integer — including one with a `|PRE`
/// suffix, which the reference's `Integer.parseInt` also rejects — leaves
/// the whole tag unsupported rather than being guessed at.
pub(super) fn parse_damage_reduction(body: &str) -> Option<Predicate> {
    let (count_str, rest) = body.split_once(',')?;
    let min_count = count_str.trim().parse::<u32>().ok()?;
    let specs: Vec<pcgen_core::DamageReductionSpec> = rest
        .split(',')
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .map(|part| {
            let (kind, value) = match (part.find('='), part.find('.')) {
                (Some(eq), Some(dot)) if dot < eq => (&part[..dot], &part[dot + 1..]),
                (Some(eq), _) => (&part[..eq], &part[eq + 1..]),
                (None, Some(dot)) => (&part[..dot], &part[dot + 1..]),
                (None, None) => (part, ""),
            };
            let kind = kind.trim();
            if kind.is_empty() {
                return None;
            }
            let value = value.trim();
            let min = if value.is_empty() {
                0
            } else {
                value.parse::<i32>().ok()?
            };
            Some(pcgen_core::DamageReductionSpec {
                kind: kind.to_string(),
                min,
            })
        })
        .collect::<Option<Vec<_>>>()?;
    if specs.is_empty() {
        return None;
    }
    Some(Predicate::DamageReduction {
        specs,
        min_count: min_count.max(1),
    })
}

/// `PREREACH` and its six operator kinds.  `PreReachParser` reads the
/// comparison out of the tag name (`kind.substring(5)`, empty meaning
/// `gteq`) and `PreReachTester` compares the character's reach with the
/// operand, so the strict and equal kinds compose from the two directions
/// exactly as the size family does.
pub(super) fn parse_reach(tag_upper: &str, body: &str) -> Option<Predicate> {
    let feet = body.trim().parse::<i32>().ok()?;
    let at_least = Predicate::ReachAtLeast { feet };
    let at_most = Predicate::ReachAtMost { feet };
    match tag_upper {
        "PREREACH" | "PREREACHGTEQ" => Some(at_least),
        "PREREACHLTEQ" => Some(at_most),
        "PREREACHEQ" => Some(Predicate::All(vec![at_least, at_most])),
        "PREREACHGT" => Some(Predicate::All(vec![
            at_least,
            Predicate::Not(Box::new(at_most)),
        ])),
        "PREREACHLT" => Some(Predicate::All(vec![
            at_most,
            Predicate::Not(Box::new(at_least)),
        ])),
        _ => Some(Predicate::Not(Box::new(Predicate::All(vec![
            at_least, at_most,
        ])))),
    }
}

pub(super) fn parse_weapon_or_wield(tag_upper: &str, body: &str) -> Option<Predicate> {
    let values = parse_qualified_names(body);
    if values.is_empty() {
        return None;
    }
    match tag_upper {
        "PREWEAPONPROF" => Some(Predicate::WeaponProf { names: values }),
        "PREWIELD" => Some(Predicate::Wield { categories: values }),
        _ => None,
    }
}

pub(super) fn parse_armor_or_shield(tag_upper: &str, parts: &[&str]) -> Option<Predicate> {
    let values: Vec<String> = parts
        .iter()
        .skip(1)
        .map(|part| part.trim())
        .filter(|part| !part.is_empty() && part.parse::<u32>().is_err())
        .map(|part| part.to_ascii_lowercase())
        .collect();
    if values.is_empty() {
        return None;
    }
    match tag_upper {
        "PREARMORTYPE" => Some(Predicate::ArmorType { types: values }),
        "PREPROFWITHARMOR" => Some(Predicate::ArmorProf { categories: values }),
        _ => Some(Predicate::ShieldProf { categories: values }),
    }
}

/// `PREEQUIP` / `PREEQUIPPRIMARY` / `PREEQUIPSECONDARY` / `PREEQUIPBOTH` /
/// `PREEQUIPTWOWEAPON` — is an item of the given name, type, base item or
/// wield category equipped?
///
/// `PreEquippedTester` reads the key in four different ways and the list
/// wrapper turns several keys into "at least one of them", so the keys are
/// kept typed here instead of being flattened into one list of strings.
/// The leading number is the count for the wrapper and is not part of any
/// key.
///
/// A note on the operand: `passesPreEquipHandleTokens` answers a boolean
/// for the `EQ`/`GTEQ` operators it always receives, so `PREEQUIPTWOWEAPON:2`
/// does not mean "two of them" — the count only matters when the list
/// parser had a numeric value to work with.
pub(super) fn parse_equip(tag_upper: &str, parts: &[&str]) -> Option<Predicate> {
    let slot = match tag_upper {
        "PREEQUIPPRIMARY" => "primary",
        "PREEQUIPSECONDARY" => "secondary",
        "PREEQUIPBOTH" => "both",
        // `EQUIPPED_TWO_HANDS`: "either a double weapon or one of a pair
        // of weapons", which the `.pcg`'s `Two Weapons` and `Double Weapon`
        // equip slots assign.
        "PREEQUIPTWOWEAPON" => "two_hands",
        _ => "any",
    };
    let specs: Vec<pcgen_core::ItemSpec> = parts
        .iter()
        .skip(1)
        .map(|part| part.trim())
        .filter(|part| !part.is_empty() && part.parse::<u32>().is_err())
        .map(parse_equip_key)
        .collect();
    if specs.is_empty() {
        None
    } else {
        Some(Predicate::Equipped {
            slot: slot.to_string(),
            values: Vec::new(),
            // The leading number is the wrapper's count, and the count is
            // of *keys* — each key's tester answers 0 or 1 — so a single
            // key with `2` can never be satisfied, exactly as in the
            // reference.
            min_count: parts
                .first()
                .and_then(|part| part.trim().parse::<u32>().ok())
                .unwrap_or(1),
            specs,
        })
    }
}

/// Read one `PREEQUIP*` key the way the reference reads it.
///
/// `PreEquippedTester` and `PreEquipTester` both branch on the key's prefix:
/// `WIELDCATEGORY=` compares with the item's effective wield category, `TYPE=` /
/// `TYPE.` with its type list (all listed types, dot-separated), `BASEITEM=` with
/// its base item name and anything else with its name.  The last two take a `%`
/// wildcard.  Keeping the forms apart is what makes a `TYPE=` key match an item's
/// types instead of looking for an item literally named `TYPE=Chain`.
fn parse_equip_key(part: &str) -> pcgen_core::ItemSpec {
    let upper = part.to_ascii_uppercase();
    if upper.starts_with("TYPE=") || upper.starts_with("TYPE.") {
        let types = part
            .get(5..)
            .unwrap_or_default()
            .split('.')
            .map(str::trim)
            .filter(|kind| !kind.is_empty())
            .map(str::to_string)
            .collect();
        return pcgen_core::ItemSpec::Types(types);
    }
    if upper.starts_with("BASEITEM=") {
        if let Some(rest) = part.get(9..) {
            return pcgen_core::ItemSpec::BaseItem(rest.trim().to_string());
        }
    }
    if upper.starts_with("WIELDCATEGORY=") || upper.starts_with("WIELDCATEGORY.") {
        if let Some(rest) = part.get(14..) {
            return pcgen_core::ItemSpec::WieldCategory(rest.trim().to_string());
        }
    }
    pcgen_core::ItemSpec::Name(part.to_string())
}

/// `PREITEM:count,name,TYPE=type` — the character possesses at least `count`
/// of the listed items.
///
/// `PreItemParser` is a list parser, so the leading number is the count and
/// each remaining entry is one item test.  An entry is a `TYPE=` (or
/// `TYPE.`) prefix followed by a dot-separated type list, or a name that
/// may contain a `%` wildcard.
pub(super) fn parse_item(body: &str) -> Option<Predicate> {
    let (count_str, rest) = body.split_once(',')?;
    let min_count = count_str.trim().parse::<u32>().ok()?;
    let specs: Vec<pcgen_core::ItemSpec> = rest
        .split(',')
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .map(|part| {
            let types = part
                .get(..5)
                .filter(|head| {
                    head.eq_ignore_ascii_case("TYPE=") || head.eq_ignore_ascii_case("TYPE.")
                })
                .map(|_| part[5..].trim());
            match types {
                Some(types) => {
                    let types: Vec<String> = types
                        .split('.')
                        .map(str::trim)
                        .filter(|kind| !kind.is_empty())
                        .map(str::to_string)
                        .collect();
                    if types.is_empty() {
                        return None;
                    }
                    Some(pcgen_core::ItemSpec::Types(types))
                }
                None => Some(pcgen_core::ItemSpec::Name(part.to_string())),
            }
        })
        .collect::<Option<Vec<_>>>()?;
    if specs.is_empty() {
        return None;
    }
    Some(Predicate::Item {
        specs,
        min_count: min_count.max(1),
    })
}
