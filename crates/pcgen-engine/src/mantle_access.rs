//! CPsi pp.66-71: shared granted abilities, separate from Divine Mind auras.
use crate::CharacterDraft;

/// Identical, class-independent mantle benefits apply once even when both
/// supported classes acquired that mantle. This must not qualify psychic auras
/// or choose a class/manifester level for an ability that scales with its source.
pub(crate) fn acquired(d: &CharacterDraft, name: &str) -> bool {
    crate::divine_mind::mantle_granted(d, name) || crate::ardent::mantle_granted(d, name)
}
pub(crate) fn freedom_focus_source(
    d: &CharacterDraft,
    choice: Option<&str>,
) -> Result<pcgen_core::magic::MantleFocusSource, String> {
    if !crate::psionic_focus::focused(&d.class_play) {
        return Err("Freedom requires actual remaining native psionic focus".into());
    }
    crate::spellthief::require_supernatural_use(d, "self")?;
    if crate::necromancy::negative_levels(&d.class_play, "self") > 0 {
        return Err("Resolve source-aware Freedom manifester level under negative levels before spending focus".into());
    }
    let mut sources = Vec::new();
    if let Some(mantle) = crate::ardent::granted_mantle(d, "Freedom") {
        sources.push(pcgen_core::magic::MantleFocusSource {
            class_id: "Ardent".into(),
            manifester_level: d.level_in_class("Ardent"),
            acquisition_source: mantle.source.clone(),
        });
    }
    if let Some(mantle) = crate::divine_mind::granted_mantle(d, "Freedom") {
        sources.push(pcgen_core::magic::MantleFocusSource {
            class_id: "Divine Mind".into(),
            manifester_level: d.level_in_class("Divine Mind").saturating_sub(4),
            acquisition_source: mantle.source.clone(),
        });
    }
    if let Some(choice) = choice {
        return sources
            .into_iter()
            .find(|source| source.class_id.eq_ignore_ascii_case(choice))
            .ok_or_else(|| {
                "Select an actually acquired, currently available Freedom mantle class".into()
            });
    }
    if sources.len() != 1 {
        return Err("Choose the actual Freedom mantle class when more than one source is available; levels are not summed or chosen by maximum".into());
    }
    sources
        .pop()
        .ok_or("Acquire an available Freedom mantle first".into())
}
