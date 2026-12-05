//! CPsi pp.66-71: shared granted abilities, separate from Divine Mind auras.
use crate::divine_mind::aura_engine::{reject_ruling, MantleAuraEngine, MantleSourceSelection};
use crate::{CharacterDraft, EngineResult};
pub(crate) use pcgen_engine_core::play_queries::mantle_access::acquired;

pub(crate) fn freedom_focus_source_checked(
    d: &CharacterDraft,
    choice: Option<&str>,
) -> EngineResult<pcgen_core::magic::MantleFocusSource> {
    let gate = MantleAuraEngine::gate(d);
    gate.require_focused("Freedom requires actual remaining native psionic focus")?;
    gate.require_supernatural_self()?;
    reject_ruling(
        crate::necromancy::negative_levels(&d.class_play, "self") > 0,
        "Resolve source-aware Freedom manifester level under negative levels before spending focus",
    )?;
    let selected = gate.select_source(
        "Freedom",
        choice,
        &MantleSourceSelection {
            missing_msg: "Acquire an available Freedom mantle first",
            ambiguous_msg: "Choose the actual Freedom mantle class when more than one source is available; levels are not summed or chosen by maximum",
            invalid_choice_msg: "Select an actually acquired, currently available Freedom mantle class",
        },
    )?;
    Ok(pcgen_core::magic::MantleFocusSource {
        class_id: selected.class_id.into(),
        manifester_level: selected.manifester_level,
        acquisition_source: selected.acquisition_source,
    })
}

pub(crate) fn freedom_focus_source(
    d: &CharacterDraft,
    choice: Option<&str>,
) -> Result<pcgen_core::magic::MantleFocusSource, String> {
    freedom_focus_source_checked(d, choice).map_err(Into::into)
}
