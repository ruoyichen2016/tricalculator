//! POST `/class-play` commit handler, optimistic revision check, and typed operation dispatch.

use super::ops::{route_op, ClassPlayOp, ClassPlayRoute};
use super::{
    air_control, arcane_draconic, companions_martial, hexblade_spellbook, psionics_writing,
};
use crate::forms::{value, FormResult};
use crate::AppState;
use axum::extract::State;
use axum::Form;
use pcgen_engine::{CharacterDraft, Engine};
use std::collections::BTreeMap;

/// Validate the submitted `"revision"` field against the character's current `class_play.revision`.
pub(super) fn validate_revision(
    fields: &BTreeMap<String, String>,
    current_revision: u64,
) -> Result<(), String> {
    let revision = value(fields, "revision")?
        .parse::<u64>()
        .map_err(|_| "Invalid revision")?;
    if revision != current_revision {
        return Err(
            "Stale or already submitted form. Reload before performing another action.".into(),
        );
    }
    Ok(())
}

/// Dispatch a validated `/class-play` form submission through `ClassPlayOp` or delegate to
/// `class_resource_forms::execute`, mutating `character` in place and returning recorded facts.
pub(super) fn apply_commit_op(
    engine: &Engine,
    character: &mut CharacterDraft,
    fields: &BTreeMap<String, String>,
) -> FormResult<Vec<String>> {
    match route_op(fields)? {
        ClassPlayRoute::Direct(ClassPlayOp::PsionicsWriting(op)) => {
            psionics_writing::execute(op, engine, character, fields)
        }
        ClassPlayRoute::Direct(ClassPlayOp::CompanionsMartial(op)) => {
            companions_martial::execute(op, engine, character, fields)
        }
        ClassPlayRoute::Direct(ClassPlayOp::ArcaneDraconic(op)) => {
            arcane_draconic::execute(op, engine, character, fields)
        }
        ClassPlayRoute::Direct(ClassPlayOp::HexbladeSpellbook(op)) => {
            hexblade_spellbook::execute(op, engine, character, fields)
        }
        ClassPlayRoute::Direct(ClassPlayOp::AirControl(op)) => {
            let result = air_control::execute(op, engine, character, fields)?;
            character.class_play = result.state;
            Ok(result.facts)
        }
        ClassPlayRoute::Direct(ClassPlayOp::NonVancian(op)) => {
            let result = crate::non_vancian_forms::execute(op, engine, character, fields)?;
            character.class_play = result.state;
            Ok(result.facts)
        }
        ClassPlayRoute::ClassResourceDelegate => {
            let result = crate::class_resource_forms::execute(engine, character, fields)?;
            character.class_play = result.state;
            Ok(result.facts)
        }
    }
}

pub(crate) async fn commit(
    State(state): State<AppState>,
    Form(fields): Form<BTreeMap<String, String>>,
) -> axum::response::Response {
    let id = fields.get("id").cloned().unwrap_or_default();
    let view = fields
        .get("view")
        .filter(|v| !v.is_empty() && v.as_str() != "all")
        .cloned()
        .unwrap_or_default();
    // Pre-resolve and load the rule engine off the async executor and before acquiring
    // `mutation_lock` so cold compilations never stall concurrent handlers.
    let preloaded = crate::character_context::preload_engine(&state, &id)
        .await
        .ok();
    let joined = {
        let lock = state.mutation_lock.clone();
        let _guard = lock.lock().await;
        let state_for_save = state.clone();
        let id_for_save = id.clone();
        tokio::task::spawn_blocking(move || -> FormResult<String> {
            let (mut env, engine) = crate::character_context::load_with_preloaded(
                &state_for_save,
                &id_for_save,
                preloaded.as_ref(),
            )?;
            validate_revision(&fields, env.character.class_play.revision)?;
            let facts = apply_commit_op(&engine, &mut env.character, &fields)?;
            crate::save_with_history(&state_for_save.repository, &env)?;
            Ok(format!("Recorded. {}", facts.join(" · ")))
        })
        .await
    };
    let (message, is_error, decision_status) = match joined {
        Ok(Ok(msg)) => (msg, false, None),
        Ok(Err(e)) => (format!("Not recorded: {e}"), true, e.decision_status()),
        Err(e) => (
            format!("Not recorded: blocking task failed: {e}"),
            true,
            None,
        ),
    };
    let tok_s = state
        .flash
        .put(crate::flash::FlashEntry {
            message,
            is_error,
            decision_status,
            ..Default::default()
        })
        .to_string();
    crate::flash::see_other(crate::flash::redirect_url(
        "/class-play",
        [
            ("id", id.as_str()),
            ("view", view.as_str()),
            ("flash", tok_s.as_str()),
        ],
    ))
}
