//! Entity metadata extraction and consumed legacy tag classification.

use super::tag_parsers::parse_added_domains;
use crate::source::RawRecord;

pub(super) fn parse_entity_metadata(record: &RawRecord) -> pcgen_core::EntityMetadata {
    let mut metadata = pcgen_core::EntityMetadata::default();
    for tag in &record.tags {
        let upper = tag.name.to_ascii_uppercase();
        let value = tag.value.trim();
        match upper.as_str() {
            "ALTCRITMULT" => metadata.alternate_weapon.crit_mult = Some(value.to_string()),
            "ALTCRITRANGE" => {
                metadata.alternate_weapon.crit_range = value.parse::<i32>().ok();
            }
            "ALTDAMAGE" => metadata.alternate_weapon.damage = Some(value.to_string()),
            "ALTTYPE" => extend_metadata_list(&mut metadata.alternate_weapon.types, value),
            "ALTEQMOD" => {
                extend_metadata_list(&mut metadata.alternate_weapon.equipment_mods, value);
            }
            "BASEQTY" => metadata.alternate_weapon.base_quantity = Some(value.to_string()),
            "WEAPONBONUS" => metadata.weapon_bonus.push(value.to_string()),
            "CHANGEPROF" => {
                for entry in value
                    .split([',', '|'])
                    .map(str::trim)
                    .filter(|v| !v.is_empty())
                {
                    if let Some((from, to)) = entry.rsplit_once('=') {
                        metadata
                            .changed_proficiencies
                            .insert(from.trim().to_string(), to.trim().to_string());
                    }
                }
            }
            "ARMORTYPE" => extend_metadata_list(&mut metadata.armor_types, value),
            "ADDDOMAINS" => metadata.added_domains.extend(parse_added_domains(value)),
            "PROHIBITCOST" => metadata.prohibited_cost = value.parse::<i32>().ok(),
            "DONOTADD" => extend_metadata_list(&mut metadata.do_not_add, value),
            "VARIANTS" => extend_metadata_list(&mut metadata.spell_variants, value),
            "LANGBONUS" => extend_metadata_list(&mut metadata.language_bonus, value),
            _ => {}
        }
    }
    metadata
}

fn extend_metadata_list(target: &mut Vec<String>, value: &str) {
    target.extend(
        value
            .split([',', '|'])
            .map(str::trim)
            .filter(|entry| !entry.is_empty())
            .map(str::to_string),
    );
}

/// True if `tag_name` is consumed during lowering for `category`, so it should
/// not also be reported as a legacy (un-lowered) tag.
pub(super) fn consumed_legacy_tag(category: &str, tag_name: &str) -> bool {
    let name = tag_name.to_ascii_uppercase();
    // These tags are captured generically into `CompiledEntity.metadata` for
    // every category by `parse_entity_metadata` above.
    if matches!(
        name.as_str(),
        "ALTCRITMULT"
            | "ALTCRITRANGE"
            | "ALTDAMAGE"
            | "ALTEQMOD"
            | "ALTTYPE"
            | "ARMORTYPE"
            | "BASEQTY"
            | "CHANGEPROF"
            | "WEAPONBONUS"
            | "ADDDOMAINS"
            | "PROHIBITCOST"
            | "DONOTADD"
            | "VARIANTS"
            | "STACK"
            | "ABILITYLIST"
            | "POOL"
            | "CHOICE"
            | "ATTACKCYCLE"
            | "MOVECLONE"
            | "REACH"
            // `LEGS` is read into `CreatureTraits` by `parse_creature_traits`,
            // like `REACH` beside it, so it is consumed rather than pending.
            | "LEGS"
    ) {
        return true;
    }
    if pcgen_core::tagclass::is_kit_category(category)
        && pcgen_core::tagclass::classify_for_category(category, &name)
            == pcgen_core::tagclass::TagClass::Allowlisted
    {
        return true;
    }
    match category {
        "ABILITY" | "ABILITYCATEGORY" => matches!(
            name.as_str(),
            "CATEGORY"
                | "DEFINESTAT"
                | "SPELLLEVEL"
                | "ADDSPELLLEVEL"
                | "UDAM"
                | "UMULT"
                | "NATURALATTACKS"
                | "VISION"
                | "DR"
                | "SR"
        ),
        "DEITY" => matches!(
            name.as_str(),
            "DOMAINS" | "VALIDFORDEITY" | "VALIDFORFOLLOWER" | "DEITYWEAP"
        ),
        "ALIGNMENT" => matches!(name.as_str(), "VALIDFORDEITY" | "VALIDFORFOLLOWER"),
        "SPELL" => name == "DOMAINS",
        "DOMAIN" => name == "SPELLLEVEL",
        // Region is a *template* token.  Most of the third-party packs that write
        // `REGION:` on a RACE row are wrong about that, and PCGen ignores it
        // there; only templates may claim the tag, so a misplaced one stays
        // visible as legacy instead of looking consumed.
        "RACE" | "TEMPLATE" => {
            (category == "TEMPLATE" && matches!(name.as_str(), "REGION" | "SUBREGION"))
                || matches!(
                    name.as_str(),
                    "REACH"
                        | "REACHMULT"
                        | "FACE"
                        | "RACESUBTYPE"
                        | "NATURALATTACKS"
                        | "UDAM"
                        | "UMULT"
                        | "DR"
                        | "SR"
                        | "CR"
                        | "VISION"
                        | "MOVECLONE"
                        | "UNENCUMBEREDMOVE"
                        | "ATTACKCYCLE"
                        | "HITDIE"
                        | "ADDLEVEL"
                        | "DEFINESTAT"
                        | "XTRASKILLPTSPERLVL"
                        | "SKILLMULT"
                )
        }
        "CLASS" | "CLASS_LEVEL" => matches!(
            name.as_str(),
            "UDAM"
                | "UMULT"
                | "DR"
                | "SR"
                | "SPELLLEVEL"
                | "PROHIBITSPELL"
                | "KNOWNSPELLSFROMSPECIALTY"
                | "SPELLBOOK"
                | "SKILLMULT"
                | "LEVELSPERFEAT"
                | "HITDIE"
                | "EXCLASS"
                | "ADDLEVEL"
                | "EXCHANGELEVEL"
        ),
        "SIZE" => name == "SIZENUM",
        "STAT" => name == "STATMOD",
        "EQUIPMENT" => matches!(
            name.as_str(),
            "DR" | "SR"
                | "REACHMULT"
                | "CRITMULT"
                | "CRITRANGE"
                | "WIELD"
                | "BASEITEM"
                | "CONTAINS"
                | "SLOTS"
                | "LOCATION"
        ),
        "EQUIPMOD" => matches!(
            name.as_str(),
            "DR" | "SR" | "PLUS" | "ITYPE" | "REPLACES" | "CHARGES"
        ),
        "COMPANIONMOD" => matches!(name.as_str(), "SR" | "DEFINESTAT"),
        _ => false,
    }
}
