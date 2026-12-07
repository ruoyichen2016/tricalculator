use crate::args::{ListRacesArgs, ListTemplatesArgs, ListVariantsArgs, TextOrJsonFormat};
use crate::helpers::available_anchors;
use crate::rules::load_pack_from_source_args;
use anyhow::{Context, Result};
use pcgen_builder::{
    group_progression_tiers, group_races_by_family, MonsterProgressionGroup, RaceBranchEntry,
    RaceFamilyGroup,
};
use pcgen_import::compile_pcc_cached;
use std::collections::HashMap;

pub(crate) fn run_list_races(args: ListRacesArgs) -> Result<()> {
    let ListRacesArgs {
        rules,
        search,
        include_monsters,
        format,
    } = args;
    let (_, pack) = load_pack_from_source_args(&rules, false)?;
    let tree = group_races_by_family(&pack, include_monsters);
    let needle = search
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_ascii_lowercase);
    let playable_families = filter_race_families(&tree.playable_families, needle.as_deref());
    let non_playable_families =
        filter_race_families(&tree.non_playable_families, needle.as_deref());

    let progression_groups = if include_monsters {
        group_progression_tiers(
            non_playable_families
                .iter()
                .flat_map(RaceFamilyGroup::all_entries),
        )
    } else {
        Vec::new()
    };

    match format {
        TextOrJsonFormat::Json => {
            let payload = serde_json::json!({
                "include_monsters": include_monsters,
                "playable_race_count": tree.playable_race_count,
                "non_playable_race_count": tree.non_playable_race_count,
                "monster_age_tier_count": tree.monster_age_tier_count,
                "prebaked_template_count": tree.prebaked_template_count,
                "advanced_variant_count": tree.advanced_variant_count,
                "playable_families": playable_families,
                "non_playable_families": non_playable_families,
                "progression_groups": progression_groups,
            });
            println!("{}", serde_json::to_string_pretty(&payload)?);
        }
        TextOrJsonFormat::Text => {
            println!(
                "playable_races: {} (families: {}); isolated_monsters: {} (monster_age_tier={}, prebaked_template={}, advanced_variant={})",
                tree.playable_race_count,
                playable_families.len(),
                tree.non_playable_race_count,
                tree.monster_age_tier_count,
                tree.prebaked_template_count,
                tree.advanced_variant_count,
            );
            print_family_list(&playable_families, false);
            if include_monsters && !non_playable_families.is_empty() {
                println!(
                    "non_playable_and_monsters: {} (families: {}, parametric_species: {})",
                    tree.non_playable_race_count,
                    non_playable_families.len(),
                    progression_groups.len(),
                );
                print_family_list(&non_playable_families, true);
            }
        }
    }
    Ok(())
}

fn filter_race_families(
    families: &[RaceFamilyGroup],
    needle: Option<&str>,
) -> Vec<RaceFamilyGroup> {
    let Some(needle) = needle else {
        return families.to_vec();
    };
    let mut out = Vec::new();
    for group in families {
        let family_matches = group.family.to_ascii_lowercase().contains(needle);
        if family_matches {
            out.push(group.clone());
            continue;
        }
        let base = group
            .base
            .as_ref()
            .filter(|entry| race_entry_matches(entry, needle))
            .cloned();
        let branches: Vec<RaceBranchEntry> = group
            .branches
            .iter()
            .filter(|entry| race_entry_matches(entry, needle))
            .cloned()
            .collect();
        if base.is_some() || !branches.is_empty() {
            out.push(RaceFamilyGroup {
                family: group.family.clone(),
                base,
                branches,
            });
        }
    }
    out
}

fn race_entry_matches(entry: &RaceBranchEntry, needle: &str) -> bool {
    entry.race_id.to_ascii_lowercase().contains(needle)
        || entry.name.to_ascii_lowercase().contains(needle)
        || entry.species_family.to_ascii_lowercase().contains(needle)
        || entry.branch_axis.as_str().contains(needle)
        || entry.progression_ref.as_ref().is_some_and(|prog| {
            prog.chassis.as_str().contains(needle)
                || prog.species_id.to_ascii_lowercase().contains(needle)
                || prog.tier_label.to_ascii_lowercase().contains(needle)
        })
}

fn print_family_list(families: &[RaceFamilyGroup], collapse_progressions: bool) {
    for group in families {
        println!("[family] {} ({})", group.family, group.total_count());
        if let Some(ref base) = group.base {
            print_race_branch_line("*", base);
        }
        if collapse_progressions {
            let mut parametric: Vec<&RaceBranchEntry> = Vec::new();
            let mut plain: Vec<&RaceBranchEntry> = Vec::new();
            for branch in &group.branches {
                if branch.progression_ref.is_some() {
                    parametric.push(branch);
                } else {
                    plain.push(branch);
                }
            }
            for prog_group in group_progression_tiers(parametric) {
                print_progression_group_line(&prog_group);
            }
            for branch in plain {
                print_race_branch_line("-", branch);
            }
        } else {
            for branch in &group.branches {
                print_race_branch_line("-", branch);
            }
        }
    }
}

fn print_progression_group_line(group: &MonsterProgressionGroup) {
    let hd_label = if group.min_racial_hd == group.max_racial_hd {
        format!("HD={}", group.min_racial_hd)
    } else {
        format!("HD={}..{}", group.min_racial_hd, group.max_racial_hd)
    };
    println!(
        "  ~ {}\t[monster_age_tier]\t{hd_label}",
        group.format_summary()
    );
}

fn print_race_branch_line(marker: &str, entry: &RaceBranchEntry) {
    let la_label = match entry.level_adjustment {
        Some(la) if la > 0 => format!("LA=+{la}"),
        Some(la) => format!("LA={la}"),
        None => "LA=-".to_string(),
    };
    let art_label = if entry.art_count > 0 {
        format!("\tARTs={}", entry.art_count)
    } else {
        String::new()
    };
    println!(
        "  {marker} {}\t[{}]\tsize={}\t{la_label}{art_label}",
        entry.race_id,
        entry.branch_axis.as_str(),
        entry.size,
    );
}

pub(crate) fn run_list_variants(args: ListVariantsArgs) -> Result<()> {
    let ListVariantsArgs {
        pcc,
        search,
        class_id,
        format,
    } = args;
    let (pack, _) =
        compile_pcc_cached(&pcc).with_context(|| format!("failed to import {}", pcc.display()))?;
    let needle = search.as_deref().map(str::to_lowercase);
    let matches: Vec<_> = pack
        .variants
        .values()
        .filter(|variant| {
            if let Some(needle) = &needle {
                if !variant.id.to_lowercase().contains(needle)
                    && !variant.name.to_lowercase().contains(needle)
                {
                    return false;
                }
            }
            if let Some(class_id) = &class_id {
                if !variant
                    .applies_to
                    .as_deref()
                    .is_some_and(|applies| applies.eq_ignore_ascii_case(class_id))
                {
                    return false;
                }
            }
            true
        })
        .collect();

    // Resolve each `REPLACES` target against the anchors the pack
    // actually exposes.  This is the check that catches a variant which
    // parses fine but silently removes nothing.
    //
    // Anchors come from two sources:
    //   * the lowered pack (class level-ability rows and progressions,
    //     e.g. `Fighter ~ Bonus Feats`);
    //   * the raw records *before* `.MOD` merging, because PCGen
    //     attaches extra replaceable sub-features that way — the Bard's
    //     Bardic Music sub-abilities carry `TYPE.BardInspire*` on an
    //     `ABILITY:` tag of a `...Bardic Music.MOD` record, and those
    //     tags do not survive into the pack.
    // Raw `ABILITY:` tags only matter as anchors when they carry a
    // `TYPE.` guard, which is how PCGen marks a feature replaceable.
    let raw_anchor_lines: Vec<String> = {
        let records = pcgen_import::load_pcc(&pcc)
            .map(|loaded| pcgen_import::apply_record_patches(&loaded.records))
            .unwrap_or_default();
        records
            .iter()
            .flat_map(|record| {
                record
                    .tags
                    .iter()
                    .filter(|tag| {
                        tag.name.eq_ignore_ascii_case("ABILITY")
                            || tag.name.eq_ignore_ascii_case("AUTO")
                    })
                    .map(|tag| tag.value.clone())
            })
            // Keep only guarded lines: an unguarded `ABILITY:` is not
            // an anchor, and its trailing predicate fragments were
            // leaking into the anchor list as noise.
            .filter(|value| {
                value.contains("CATEGORY=ACF,TYPE.") || value.contains("TYPE.Archetype")
            })
            .collect()
    };
    let mut features_cache: HashMap<String, Vec<String>> = HashMap::new();
    let mut resolve = |variant: &pcgen_core::VariantDefinition| {
        let features = variant
            .applies_to
            .as_deref()
            .map(|class_id| {
                features_cache
                    .entry(class_id.to_ascii_lowercase())
                    .or_insert_with(|| {
                        let mut lines = Vec::new();
                        for key in [class_id.to_string(), format!("CLASS:{class_id}")] {
                            if let Some(class) = pack.classes.get(&key) {
                                // The grants live here and nowhere else;
                                // the progression used to carry a copy.
                                lines.extend(
                                    class
                                        .level_abilities
                                        .values()
                                        .flatten()
                                        .map(|grant| grant.render()),
                                );
                            }
                        }
                        // Anchors that only exist as raw `ABILITY:` tags
                        // (Bardic Music sub-features and friends).
                        lines.extend(raw_anchor_lines.iter().cloned());
                        lines
                    })
                    .clone()
            })
            .unwrap_or_default();
        let anchors =
            available_anchors(&features, variant.applies_to.as_deref().unwrap_or_default());
        let targets = variant
            .replace_targets()
            .into_iter()
            .map(|target| {
                let resolved = features
                    .iter()
                    .any(|line| target.matches_feature_line(line));
                let label = match &target {
                    pcgen_core::ReplaceTarget::TypeTag(tag) => format!("TYPE={tag}"),
                    pcgen_core::ReplaceTarget::Name(name) => name.clone(),
                };
                // Distinguish "this dataset never opened that anchor"
                // from "an anchor exists that is nearly this name".
                // The 3.5e supplement and the RSRD genuinely disagree
                // on some spellings (`WizardBonusFeats` vs
                // `WizardBonusFeat`), and lumping both under
                // "unresolved" hides which is which.
                let status = if resolved { "resolved" } else { "missing" };
                (label, status)
            })
            .collect::<Vec<_>>();
        (targets, anchors)
    };

    match format {
        TextOrJsonFormat::Json => {
            let rows: Vec<serde_json::Value> = matches
                .iter()
                .map(|variant| {
                    let (targets, anchors) = resolve(variant);
                    serde_json::json!({
                        "id": variant.id,
                        "name": variant.name,
                        "applies_to": variant.applies_to,
                        "replaces": variant.replaces,
                        "grants": variant.grants,
                        "grant_entries": variant
                            .grant_entries()
                            .iter()
                            .map(|grant| serde_json::json!({
                                "name": grant.name,
                                "level": grant.level,
                                "class_id": grant.class_id,
                            }))
                            .collect::<Vec<_>>(),
                        "class_skills": variant.class_skills,
                        "replace_targets": targets
                            .iter()
                            .map(|(label, status)| serde_json::json!({
                                "target": label,
                                "resolved": *status == "resolved",
                            }))
                            .collect::<Vec<_>>(),
                        "all_targets_resolved": targets
                            .iter()
                            .all(|(_, status)| *status == "resolved"),
                        // When something missed, show what the class does
                        // offer so the difference is inspectable.
                        "available_anchors": if targets
                            .iter()
                            .any(|(_, status)| *status != "resolved")
                        {
                            serde_json::Value::Array(
                                anchors
                                    .iter()
                                    .cloned()
                                    .map(serde_json::Value::String)
                                    .collect(),
                            )
                        } else {
                            serde_json::Value::Null
                        },
                    })
                })
                .collect();
            println!("{}", serde_json::to_string_pretty(&rows)?);
        }
        TextOrJsonFormat::Text => {
            println!("variants: {}", matches.len());
            for variant in matches {
                let (targets, anchors) = resolve(variant);
                let missing: Vec<&String> = targets
                    .iter()
                    .filter(|(_, status)| *status != "resolved")
                    .map(|(label, _)| label)
                    .collect();
                let status = if missing.is_empty() {
                    "ok".to_string()
                } else {
                    // Say what the class does offer, rather than guessing
                    // which anchor was meant: the supplement and the RSRD
                    // disagree on some spellings, and a bare "unresolved"
                    // hides whether that is the case.
                    format!(
                        "MISSING({}) [class offers: {}]",
                        missing
                            .iter()
                            .map(|label| label.as_str())
                            .collect::<Vec<_>>()
                            .join(", "),
                        anchors.join(" ")
                    )
                };
                println!(
                    "{}\t{}\tapplies_to={}\treplaces={}\tgrants={}\t{}",
                    variant.id,
                    variant.name,
                    variant.applies_to.as_deref().unwrap_or("-"),
                    variant.replaces.len(),
                    // Show each grant with the level it is gained at, so an
                    // ungated grant (level 1) is visible at a glance.
                    variant
                        .grant_entries()
                        .iter()
                        .map(|grant| match grant.level {
                            Some(level) => format!("{}@{}", grant.name, level),
                            None => format!("{}@1", grant.name),
                        })
                        .collect::<Vec<_>>()
                        .join(","),
                    status
                );
            }
        }
    }
    Ok(())
}

pub(crate) fn run_list_templates(args: ListTemplatesArgs) -> Result<()> {
    let ListTemplatesArgs {
        pcc,
        search,
        type_tags,
        with_details,
        format,
    } = args;
    let (pack, _) =
        compile_pcc_cached(&pcc).with_context(|| format!("failed to import {}", pcc.display()))?;
    let needle = search.as_deref().map(str::to_lowercase);
    let type_filters: Vec<String> = type_tags.iter().map(|tag| tag.to_lowercase()).collect();
    let matches: Vec<_> = pack
        .templates
        .values()
        .filter(|template| {
            if let Some(needle) = &needle {
                if !template.id.to_lowercase().contains(needle)
                    && !template.name.to_lowercase().contains(needle)
                {
                    return false;
                }
            }
            if !type_filters.is_empty()
                && !template.type_tags.iter().any(|tag| {
                    type_filters
                        .iter()
                        .any(|filter| tag.eq_ignore_ascii_case(filter))
                })
            {
                return false;
            }
            true
        })
        .collect();
    match format {
        TextOrJsonFormat::Json => {
            let rows: Vec<serde_json::Value> = matches
                .iter()
                .map(|template| {
                    serde_json::json!({
                        "id": template.id,
                        "name": template.name,
                        "type_tags": template.type_tags,
                        "hit_die_override": template.hit_die_override,
                        "add_levels": template.add_levels,
                        "challenge_rating": template.traits.challenge_rating,
                        "damage_reduction": template.traits.damage_reduction,
                        "spell_resistance": template.traits.spell_resistance,
                        "stat_minimums": template.stat_minimums,
                    })
                })
                .collect();
            println!("{}", serde_json::to_string_pretty(&rows)?);
        }
        TextOrJsonFormat::Text => {
            println!("templates: {}", matches.len());
            for template in matches {
                if !with_details {
                    println!("{}\t{}", template.id, template.name);
                    continue;
                }
                let mut details = Vec::new();
                if let Some(hit_die) = &template.hit_die_override {
                    details.push(format!("hitdie={hit_die}"));
                }
                if let Some(cr) = &template.traits.challenge_rating {
                    details.push(format!("cr={cr}"));
                }
                if !template.add_levels.is_empty() {
                    let levels = template
                        .add_levels
                        .iter()
                        .map(|(class, count)| format!("{class}+{count}"))
                        .collect::<Vec<_>>()
                        .join(",");
                    details.push(format!("addlevel={levels}"));
                }
                if !template.type_tags.is_empty() {
                    details.push(format!("tags={}", template.type_tags.join(",")));
                }
                if details.is_empty() {
                    println!("{}\t{}", template.id, template.name);
                } else {
                    println!("{}\t{}\t{}", template.id, template.name, details.join(" "));
                }
            }
        }
    }
    Ok(())
}
