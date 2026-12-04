use crate::args::{parse_key_value_pairs, parse_pairs, parse_skill_pairs, CreateArgs, LevelUpArgs};
use crate::helpers::{build_lanes, read_envelope, save_envelope};
use crate::rules::load_pack_from_args;
use anyhow::{bail, Result};
use pcgen_builder::{
    create_draft_with_engine, level_up_draft, preview_level_up, starting_gold_for_class,
    CreateRequest, LevelUpRequest, NativeSaveEnvelope,
};
use pcgen_engine_core::Engine;
use pcgen_output::{render, render_json, OutputFormat};

pub(crate) fn run_create(args: CreateArgs) -> Result<()> {
    let CreateArgs {
        rules,
        name,
        race,
        class_id,
        level,
        alignment,
        templates,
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
        out,
    } = args;
    let parsed_stats = parse_pairs(&stats)?;
    let parsed_skills = parse_skill_pairs(&skills)?;
    let parsed_abilities = parse_key_value_pairs(&abilities)?;
    let (source_path, pack) =
        load_pack_from_args(rules.pcc.as_deref(), rules.rule_profile.as_deref(), false)?;
    let class_gold = starting_gold.then(|| starting_gold_for_class(&class_id));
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
    };
    let engine = Engine::new(pack);
    let draft = create_draft_with_engine(&engine, &request)?;
    if let Some(path) = out {
        let envelope = NativeSaveEnvelope::new(
            draft,
            engine.pack().header.rules_fingerprint.clone(),
            engine.pack().header.data_ref.clone(),
        )
        .with_pcc(Some(source_path.display().to_string()));
        save_envelope(&path, &envelope)?;
        println!("{}", path.display());
    } else {
        let snapshot = engine.evaluate(&draft);
        let output_format = OutputFormat::from(format);
        print!("{}", render(&snapshot, output_format)?);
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
        archetype,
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
    let (source_path, pack) =
        load_pack_from_args(rules.pcc.as_deref(), rules.rule_profile.as_deref(), false)?;
    let request = LevelUpRequest {
        class_id,
        hp_gained: hp,
        skills: parsed_skills,
        abilities: parsed_abilities,
        spells,
        templates,
        replace_templates,
        archetype,
        substitution_level,
        subclass,
        lanes: build_lanes(
            &lanes,
            &lane_hp,
            &lane_archetype,
            &lane_substitution,
            &lane_subclass,
        ),
    };
    if preview {
        let engine = Engine::new(pack);
        let before = engine.evaluate(&envelope.character);
        let preview_draft = preview_level_up(engine.pack(), &envelope.character, &request, None)?;
        let after = engine.evaluate(&preview_draft);
        println!("{}", render_json(&after)?);
        eprintln!(
            "delta: level {:+}  hp {:+}  bab {:+}  ac {:+}",
            after.total_level as i64 - before.total_level as i64,
            after.hit_points - before.hit_points,
            after.base_attack_bonus - before.base_attack_bonus,
            after.armor_class - before.armor_class
        );
        return Ok(());
    }
    level_up_draft(&pack, &mut envelope.character, &request)?;
    envelope.pcc = Some(source_path.display().to_string());
    envelope.rules_fingerprint = pack.header.rules_fingerprint.clone();
    envelope.data_ref = pack.header.data_ref.clone();
    if let Some(path) = out {
        save_envelope(&path, &envelope)?;
        println!("{}", path.display());
    } else {
        println!("{}", serde_json::to_string_pretty(&envelope)?);
    }
    Ok(())
}
