//! Non-mutating level-up preview helpers.

use super::{apply_level_up, LevelUpRequest};
use crate::BuilderError;
use pcgen_core::{AdvancementFrame, CompiledRulePack};
use pcgen_engine_core::CharacterDraft;

/// Compute the result of a level-up without persisting it.
///
/// Template replacement and `replace_templates` are applied to the returned
/// draft exactly as they would be on a real level-up.
pub fn preview_level_up(
    pack: &CompiledRulePack,
    draft: &CharacterDraft,
    request: &LevelUpRequest,
    advancement: Option<AdvancementFrame>,
) -> Result<CharacterDraft, BuilderError> {
    let mut preview = draft.clone();
    apply_level_up(pack, &mut preview, request, advancement)?;
    Ok(preview)
}
