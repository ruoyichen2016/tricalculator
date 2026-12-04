//! Persisted encounter inputs and class-specific transitions, separate from derived snapshots.
//!
//! `ClassPlay` partitions its 346 fields into 10 cohesive domain sub-structs plus top-level
//! `revision` while preserving 100% flat JSON wire compatibility and strict unknown-field
//! rejection (`deny_unknown_fields` semantics).

use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// Declares a `ClassPlay` subsystem struct and its zero-buffering `MapAccess` field dispatcher.
///
/// Using `#[serde(flatten)]` on `Deserialize` buffers nested values through `serde`'s internal
/// `ContentDeserializer`, which breaks integer-keyed JSON maps such as `BTreeMap<u32, _>` and
/// `BTreeMap<usize, _>`. Generating `deserialize_field` alongside the struct fields guarantees a
/// single source of truth while deserializing directly from the underlying `MapAccess`, preserving
/// native integer-keyed maps, duplicate-field errors, and strict unknown-field rejection.
macro_rules! define_play_section {
    (
        $(#[$struct_meta:meta])*
        pub struct $name:ident {
            $(
                $(#[$field_meta:meta])*
                pub $field:ident : $ty:ty,
            )*
        }
        $(
            skipped {
                $(
                    $(#[$skip_meta:meta])*
                    pub $skip_field:ident : $skip_ty:ty,
                )*
            }
        )?
    ) => {
        $(#[$struct_meta])*
        #[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
        #[serde(deny_unknown_fields)]
        pub struct $name {
            $(
                $(#[$field_meta])*
                #[serde(default)]
                pub $field: $ty,
            )*
            $($(
                $(#[$skip_meta])*
                #[serde(skip)]
                pub $skip_field: $skip_ty,
            )*)?
        }

        impl $name {
            #[cfg(test)]
            pub(super) const SERIALIZED_FIELDS: &'static [&'static str] = &[
                $(stringify!($field),)*
            ];

            pub(super) fn deserialize_field<'de, A>(
                &mut self,
                key: &str,
                map: &mut A,
                seen: &mut std::collections::BTreeSet<&'static str>,
            ) -> Result<bool, A::Error>
            where
                A: serde::de::MapAccess<'de>,
            {
                match key {
                    $(
                        stringify!($field) => {
                            if !seen.insert(stringify!($field)) {
                                return Err(serde::de::Error::duplicate_field(stringify!($field)));
                            }
                            self.$field = map.next_value()?;
                            Ok(true)
                        }
                    )*
                    _ => Ok(false),
                }
            }
        }
    };
}

pub mod arcane;
pub mod bard;
pub mod combat;
pub mod companions;
pub mod divine;
pub mod draconic;
pub mod martial_stealth;
pub mod psionics;
pub mod scene;
pub mod spirit;

pub use arcane::*;
pub use bard::*;
pub use combat::*;
pub use companions::*;
pub use divine::*;
pub use draconic::*;
pub use martial_stealth::*;
pub use psionics::*;
pub use scene::*;
pub use spirit::*;

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct ClassPlay {
    /// Incremented on every committed transition to reject duplicate/stale form submissions.
    pub revision: u64,
    #[serde(flatten)]
    pub scene: ScenePlay,
    #[serde(flatten)]
    pub combat: CombatPlay,
    #[serde(flatten)]
    pub martial_stealth: MartialStealthPlay,
    #[serde(flatten)]
    pub arcane: ArcanePlay,
    #[serde(flatten)]
    pub bard: BardPlay,
    #[serde(flatten)]
    pub divine: DivinePlay,
    #[serde(flatten)]
    pub spirit: SpiritPlay,
    #[serde(flatten)]
    pub psionics: PsionicsPlay,
    #[serde(flatten)]
    pub draconic: DraconicPlay,
    #[serde(flatten)]
    pub companions: CompanionsPlay,
}

impl<'de> Deserialize<'de> for ClassPlay {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        struct ClassPlayVisitor;

        impl<'de> serde::de::Visitor<'de> for ClassPlayVisitor {
            type Value = ClassPlay;

            fn expecting(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                formatter.write_str("struct ClassPlay")
            }

            fn visit_map<A>(self, mut map: A) -> Result<Self::Value, A::Error>
            where
                A: serde::de::MapAccess<'de>,
            {
                let mut play = ClassPlay::default();
                let mut seen = BTreeSet::<&'static str>::new();

                while let Some(key) = map.next_key::<String>()? {
                    let k = key.as_str();
                    if k == "revision" {
                        if !seen.insert("revision") {
                            return Err(serde::de::Error::duplicate_field("revision"));
                        }
                        play.revision = map.next_value()?;
                        continue;
                    }
                    let handled = play.scene.deserialize_field(k, &mut map, &mut seen)?
                        || play.combat.deserialize_field(k, &mut map, &mut seen)?
                        || play
                            .martial_stealth
                            .deserialize_field(k, &mut map, &mut seen)?
                        || play.arcane.deserialize_field(k, &mut map, &mut seen)?
                        || play.bard.deserialize_field(k, &mut map, &mut seen)?
                        || play.divine.deserialize_field(k, &mut map, &mut seen)?
                        || play.spirit.deserialize_field(k, &mut map, &mut seen)?
                        || play.psionics.deserialize_field(k, &mut map, &mut seen)?
                        || play.draconic.deserialize_field(k, &mut map, &mut seen)?
                        || play.companions.deserialize_field(k, &mut map, &mut seen)?;
                    if !handled {
                        return Err(serde::de::Error::custom(format!(
                            "unknown field `{k}` in ClassPlay"
                        )));
                    }
                }

                Ok(play)
            }
        }

        deserializer.deserialize_map(ClassPlayVisitor)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sub_struct_serialized_fields_are_disjoint_and_complete() {
        let groups: &[(&str, &[&str])] = &[
            ("top_level", &["revision"]),
            ("scene", ScenePlay::SERIALIZED_FIELDS),
            ("combat", CombatPlay::SERIALIZED_FIELDS),
            ("martial_stealth", MartialStealthPlay::SERIALIZED_FIELDS),
            ("arcane", ArcanePlay::SERIALIZED_FIELDS),
            ("bard", BardPlay::SERIALIZED_FIELDS),
            ("divine", DivinePlay::SERIALIZED_FIELDS),
            ("spirit", SpiritPlay::SERIALIZED_FIELDS),
            ("psionics", PsionicsPlay::SERIALIZED_FIELDS),
            ("draconic", DraconicPlay::SERIALIZED_FIELDS),
            ("companions", CompanionsPlay::SERIALIZED_FIELDS),
        ];

        let mut seen = BTreeSet::new();
        for (group, fields) in groups {
            for &field in *fields {
                assert!(
                    seen.insert(field),
                    "duplicate serialized field `{field}` in `{group}`"
                );
            }
        }
        assert_eq!(seen.len(), 344, "expected exactly 344 serialized JSON keys");
    }
}
