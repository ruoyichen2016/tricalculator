//! Complete Arcane pp.13-14 Warmage Edge; p.79 Extra Edge.
use crate::{CharacterDraft, CharacterSnapshot, Engine, EngineError, EngineResult};

/// Called only after the selected casting track's Edge and HP-damage
/// applicability are established. Staff activation uses the same rule.
pub(crate) fn edge(
    engine: &Engine,
    d: &CharacterDraft,
    snapshot: &CharacterSnapshot,
    track: &str,
    ability: &str,
) -> EngineResult<i32> {
    // Class-magic metadata is not permission to extend this class feature to
    // another casting track, including another track of a multiclass warmage.
    if !track.eq_ignore_ascii_case("Warmage") {
        return Ok(0);
    }
    let level = d.level_in_class("Warmage");
    if level == 0 {
        return Ok(0);
    }
    if !ability.eq_ignore_ascii_case("INT") {
        return Err(EngineError::rule_failure(
            "Warmage Edge requires Intelligence",
        ));
    }
    let base = (snapshot
        .stats
        .get("INT")
        .ok_or_else(|| EngineError::missing_evidence("Edge ability unavailable"))?
        - 10)
        .div_euclid(2)
        .max(0);
    let extra = level >= 4
        && (snapshot.active_abilities.iter().any(|name| {
            name.eq_ignore_ascii_case("Extra Edge") || name.eq_ignore_ascii_case("extra_edge")
        }) || engine.pack().entities.iter().any(|entity| {
            entity.name.eq_ignore_ascii_case("Extra Edge")
                && crate::effects::ability_matches_draft(engine.pack(), d, entity)
        }));
    let effective = level
        .saturating_sub(crate::necromancy::negative_levels(&d.class_play, "self").max(0) as u32);
    let bonus = if extra { 1 + (effective / 4) as i32 } else { 0 };
    base.checked_add(bonus)
        .ok_or_else(|| EngineError::overflow("Warmage Edge overflow"))
}
