//! JSON character snapshot renderer.

use pcgen_engine_core::CharacterSnapshot;

/// Render a character snapshot as pretty-printed JSON.
///
/// Domain-granular validity and field gating are enforced at the
/// [`CharacterSnapshot`] `Serialize` boundary.
pub fn render_json(snapshot: &CharacterSnapshot) -> Result<String, serde_json::Error> {
    serde_json::to_string_pretty(snapshot)
}
