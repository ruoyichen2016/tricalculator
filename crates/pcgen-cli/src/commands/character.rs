use crate::args::{
    parse_fcb_args, parse_key_value_pairs, parse_pairs, parse_skill_pairs, CreateArgs, LevelUpArgs,
};
use crate::commands::evaluate::emit_sheet_output;
use crate::helpers::{build_lanes, read_envelope, save_envelope};
use crate::rules::load_pack_from_source_args;
use anyhow::{bail, Result};
use pcgen_builder::{
    create_draft_with_engine, evaluate_draft_fcbs, format_fcb_progress_label, level_up_draft,
    preview_draft_archetypes, preview_level_up, starting_gold_for_class, CreateRequest,
    LevelUpRequest, NativeSaveEnvelope,
};
use pcgen_core::coords::LensId;
use pcgen_engine_core::Engine;
use pcgen_output::render_json;

pub(crate) fn run_create(args: CreateArgs) -> Result<()> {
    let CreateArgs {
        rules,
        name,
        race,
        class_id,
        level,
        alignment,
        templates,
        archetypes,
        fcbs,
        stats,
        point_buy,
        skills,
        abilities,
        spells,
        equipment,
        equipment_budget,
        starting_gold,
        deity,
        domains,
        format,
        theme,
        out,
    } = args;
    let parsed_stats = parse_pairs(&stats)?;
    let parsed_skills = parse_skill_pairs(&skills)?;
    let parsed_abilities = parse_key_value_pairs(&abilities)?;
    let parsed_fcbs = parse_fcb_args(&fcbs, 1)?;
    let (source_path, pack) = load_pack_from_source_args(&rules, false)?;
    let class_gold = starting_gold.then(|| starting_gold_for_class(&class_id));
    let active_lens_id = rules
        .lens
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(LensId::new);
    let request = CreateRequest {
        id: String::new(),
        name,
        race,
        class_id,
        level,
        alignment,
        campaign: source_path.display().to_string(),
        stats: parsed_stats,
        point_buy_budget: point_buy,
        skills: parsed_skills,
        abilities: parsed_abilities,
        spells,
        equipment,
        equipment_budget: equipment_budget.or(class_gold),
        advancement: Vec::new(),
        templates,
        deity,
        domains,
        active_lens_id,
        horizon_lens: None,
        fcb_choices: parsed_fcbs,
        archetypes,
    };
    let engine = Engine::new(pack);
    let draft = create_draft_with_engine(&engine, &request)?;
    if let Some(path) = out {
        let envelope = NativeSaveEnvelope::new(
            draft,
            engine.pack().header.rules_fingerprint.clone(),
            engine.pack().header.data_ref.clone(),
        )
        .with_pcc(Some(source_path.display().to_string()))
        .with_computed_extensions(&engine.pack().mounted_extensions);
        save_envelope(&path, &envelope)?;
        println!("{}", path.display());
    } else {
        let snapshot = engine.evaluate(&draft);
        emit_sheet_output(&engine, &draft, &snapshot, format, theme, None)?;
    }
    Ok(())
}

pub(crate) fn run_level_up(args: LevelUpArgs) -> Result<()> {
    let LevelUpArgs {
        draft,
        rules,
        class_id,
        hp,
        skills,
        abilities,
        spells,
        templates,
        replace_templates,
        archetypes,
        fcbs,
        substitution_level,
        subclass,
        lanes,
        lane_hp,
        lane_archetype,
        lane_substitution,
        lane_subclass,
        preview,
        out,
    } = args;
    let parsed_skills = parse_skill_pairs(&skills)?;
    let parsed_abilities = parse_key_value_pairs(&abilities)?;
    let mut envelope = read_envelope(&draft)?;
    if envelope.schema != pcgen_builder::SAVE_SCHEMA {
        bail!(
            "{}: unsupported save schema {} (supported: {})",
            draft.display(),
            envelope.schema,
            pcgen_builder::SAVE_SCHEMA
        );
    }
    envelope
        .character
        .refresh_build_projection()
        .map_err(|error| anyhow::anyhow!("invalid build history: {error}"))?;
    let (source_path, pack) = load_pack_from_source_args(&rules, false)?;
    let requested_lens = rules
        .lens
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(LensId::new);
    let next_level = envelope.character.total_level().saturating_add(1);
    let parsed_fcbs = parse_fcb_args(&fcbs, next_level)?;
    let primary_archetype = archetypes.first().cloned();
    let additional_archetypes: Vec<String> = archetypes.iter().skip(1).cloned().collect();
    let request = LevelUpRequest {
        class_id,
        hp_gained: hp,
        skills: parsed_skills,
        abilities: parsed_abilities,
        spells,
        templates,
        replace_templates,
        archetype: primary_archetype,
        substitution_level,
        subclass,
        lanes: build_lanes(
            &lanes,
            &lane_hp,
            &lane_archetype,
            &lane_substitution,
            &lane_subclass,
        ),
        fcb_choices: parsed_fcbs,
        additional_archetypes,
    };
    if preview {
        let engine = Engine::new(pack);
        report_archetype_preview(
            engine.pack(),
            &envelope.character,
            &request.class_id,
            &archetypes,
        )?;
        let before = engine.evaluate(&envelope.character);
        let mut candidate = envelope.character.clone();
        if let Some(lens_id) = requested_lens {
            candidate.active_lens_id = Some(lens_id);
        }
        let preview_draft = preview_level_up(engine.pack(), &candidate, &request, None)?;
        let after = engine.evaluate(&preview_draft);
        println!("{}", render_json(&after)?);
        eprintln!(
            "delta: level {:+}  hp {:+}  bab {:+}  ac {:+}",
            after.total_level as i64 - before.total_level as i64,
            after.hit_points - before.hit_points,
            after.base_attack_bonus - before.base_attack_bonus,
            after.armor_class - before.armor_class
        );
        if !preview_draft.fcb_choices.is_empty() {
            let fcb_eval = evaluate_draft_fcbs(engine.pack(), &preview_draft);
            for summary in fcb_eval.by_key.values() {
                eprintln!(
                    "fcb ({}:{}): {}",
                    summary.key.class_family,
                    summary.key.option_id,
                    format_fcb_progress_label(summary, &preview_draft.fcb_choices)
                );
            }
        }
        return Ok(());
    }
    let mut updated = envelope.character.clone();
    if let Some(lens_id) = requested_lens {
        updated.active_lens_id = Some(lens_id);
    }
    level_up_draft(&pack, &mut updated, &request)?;
    envelope.character = updated;
    envelope.pcc = Some(source_path.display().to_string());
    envelope.rules_fingerprint = pack.header.rules_fingerprint.clone();
    envelope.data_ref = pack.header.data_ref.clone();
    envelope = envelope.with_computed_extensions(&pack.mounted_extensions);
    if let Some(path) = out {
        save_envelope(&path, &envelope)?;
        println!("{}", path.display());
    } else {
        println!("{}", serde_json::to_string_pretty(&envelope)?);
    }
    Ok(())
}

fn report_archetype_preview(
    pack: &pcgen_core::CompiledRulePack,
    draft: &pcgen_engine_core::CharacterDraft,
    class_id: &str,
    requested_archetypes: &[String],
) -> Result<()> {
    let previews = preview_draft_archetypes(pack, draft, Some(class_id), requested_archetypes)?;
    let mut conflict_lines = Vec::new();
    for preview in &previews {
        if preview.compatible {
            let fp = preview
                .composed_patch_fingerprint
                .as_deref()
                .unwrap_or("none");
            eprintln!(
                "archetype stack ({}): {} compatible (ops={}, fp={})",
                preview.class_id,
                preview.stack_expression(),
                preview.op_count,
                fp
            );
        } else {
            for conflict in &preview.conflicts {
                let line = format!(
                    "archetype conflict ({}) at {}: {} [{}]",
                    preview.class_id,
                    conflict.path,
                    conflict.reason,
                    conflict.archetypes.join(", ")
                );
                eprintln!("{line}");
                conflict_lines.push(line);
            }
        }
    }
    if !conflict_lines.is_empty() {
        bail!("{}", conflict_lines.join("; "));
    }
    Ok(())
}
