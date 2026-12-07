//! Shared physical component restrictions for actual spells, not SLAs.
use crate::{CharacterDraft, EngineError, EngineResult};
use pcgen_core::magic::{SpellProfile, SpellRule};

pub(crate) fn require_physical_components(
    d: &CharacterDraft,
    profile: &SpellProfile,
    rules: &[SpellRule],
) -> EngineResult<()> {
    let affected = |name| crate::combat::condition(&d.class_play, "self", name);
    let paralyzed = affected("paralyzed");
    if (paralyzed || affected("silenced") || affected("gagged"))
        && !rules.contains(&SpellRule::Silent)
        && profile.verbal != Some(false)
    {
        return Err(EngineError::rule_failure(
            "Casting requires verified absence or legal removal of verbal components while silenced, gagged or paralyzed",
        ));
    }
    let hands_unavailable = affected("bound")
        || affected("hands_bound")
        || affected("hands_full")
        || crate::painful_strike::lacerate_component_hands_unavailable(&d.class_play)?;
    if (paralyzed || hands_unavailable)
        && !rules.contains(&SpellRule::Still)
        && profile.somatic != Some(false)
    {
        return Err(EngineError::rule_failure(
            "Casting requires verified absence or legal removal of somatic components while the hands cannot gesture freely",
        ));
    }
    if (paralyzed || hands_unavailable) && profile.material_or_focus != Some(false) {
        return Err(EngineError::rule_failure(
            "Casting without physical manipulation requires verified absence of material and focus components; zero material gold cost and Still Spell are insufficient",
        ));
    }
    Ok(())
}
