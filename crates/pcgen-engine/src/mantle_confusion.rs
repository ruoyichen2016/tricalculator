//! Complete Psionic p.67: Corruption and Madness's focused granted ability.
//! This is a live condition defense, not permanent mind-affecting immunity.
use crate::CharacterDraft;
use pcgen_core::class_play::ClassPlay;

pub(crate) fn protected_in_state(d: &CharacterDraft, state: &ClassPlay, target: &str) -> bool {
    target == "self"
        && crate::mantle_access::acquired(d, "Corruption and Madness")
        && crate::psionic_focus::focused(state)
}

pub(crate) fn protected(d: &CharacterDraft, target: &str) -> bool {
    protected_in_state(d, &d.class_play, target)
}

/// Existing sources keep ticking while their confusion is inoperative. Losing
/// focus restores only a source that has not expired or been removed otherwise.
/// The granted ability does not say it dispels or cures the underlying effect.
pub(crate) fn confused(d: &CharacterDraft, target: &str) -> bool {
    !protected(d, target) && crate::combat::condition(&d.class_play, target, "confused")
}
