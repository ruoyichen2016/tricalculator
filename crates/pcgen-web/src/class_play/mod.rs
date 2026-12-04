//! Static class action forms; committed transitions use a revision check and rolling save.
//!
//! Organized into cohesive submodules with strongly-typed serde operation dispatch
//! (`ClassPlayOp`) preserving 100% HTML form wire, route, flash, and error compatibility.

mod air_control;
mod arcane_draconic;
mod commit;
mod companions_martial;
mod hexblade_spellbook;
mod ops;
mod psionics_writing;
mod render;

#[cfg(test)]
mod tests;

pub(super) use commit::commit;
pub(super) use render::page;
