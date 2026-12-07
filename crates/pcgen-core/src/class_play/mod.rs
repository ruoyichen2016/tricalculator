//! Persisted encounter inputs and class-specific transitions, separate from derived snapshots.
//!
//! `ClassPlay` partitions its remaining non-ledger domain payloads into 11 cohesive
//! domain sub-structs plus top-level `revision`, wrapped in transparent Copy-on-Write
//! [`PlaySection`] handles so cloning `ClassPlay` is O(1) and mutating one subsystem
//! clones only that section while preserving 100% flat JSON wire compatibility and strict
//! unknown-field rejection (`deny_unknown_fields` semantics). Duplicate encounter-tracking
//! pools, relational marks, lockouts, and suppression masks live canonically in
//! [`crate::encounter_ledger::EncounterLedger`].

use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::fmt;
use std::ops::{Deref, DerefMut};
use std::sync::Arc;

/// Provides a process-wide shared default [`Arc`] for a `ClassPlay` subsystem struct.
///
/// Implemented automatically by `define_play_section!`, allowing [`ClassPlay::default`] to
/// perform zero heap allocations after each subsystem's shared default is initialized once.
pub trait DefaultSection: Sized + 'static {
    /// Returns a handle to the shared default instance of this subsystem section.
    fn default_arc() -> Arc<Self>;
}

/// Transparent Copy-on-Write (`Arc`-backed) wrapper around a `ClassPlay` subsystem struct.
///
/// - [`Clone`] is O(1) (`Arc::clone`), sharing the underlying section across snapshots.
/// - [`Deref`] provides transparent immutable access to subsystem fields.
/// - [`DerefMut`] performs Copy-on-Write via [`Arc::make_mut`], detaching only this section
///   on write while leaving the remaining subsystems shared.
/// - [`Default`] reuses the process-wide static default [`Arc`] from [`DefaultSection`].
/// - [`PartialEq`] short-circuits on [`Arc::ptr_eq`] before comparing inner values.
/// - [`Serialize`] and [`Deserialize`] delegate transparently to `T`, preserving flat JSON
///   wire compatibility.
pub struct PlaySection<T>(Arc<T>);

impl<T> PlaySection<T> {
    /// Wraps `value` in a newly allocated [`PlaySection`].
    #[must_use]
    pub fn new(value: T) -> Self {
        Self(Arc::new(value))
    }

    /// Returns `true` if `self` and `other` point to the exact same backing allocation.
    #[must_use]
    pub fn ptr_eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }

    /// Unwraps the inner value, cloning it only if another [`PlaySection`] shares ownership.
    #[must_use]
    pub fn into_inner(self) -> T
    where
        T: Clone,
    {
        Arc::unwrap_or_clone(self.0)
    }

    /// Returns a mutable reference to the inner value, cloning on write if shared.
    pub fn make_mut(&mut self) -> &mut T
    where
        T: Clone,
    {
        Arc::make_mut(&mut self.0)
    }
}

impl<T> Clone for PlaySection<T> {
    fn clone(&self) -> Self {
        Self(Arc::clone(&self.0))
    }
}

impl<T: DefaultSection> Default for PlaySection<T> {
    fn default() -> Self {
        Self(T::default_arc())
    }
}

impl<T> Deref for PlaySection<T> {
    type Target = T;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl<T: Clone> DerefMut for PlaySection<T> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        Arc::make_mut(&mut self.0)
    }
}

impl<T> AsRef<T> for PlaySection<T> {
    fn as_ref(&self) -> &T {
        &self.0
    }
}

impl<T> From<T> for PlaySection<T> {
    fn from(value: T) -> Self {
        Self::new(value)
    }
}

impl<T: fmt::Debug> fmt::Debug for PlaySection<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

impl<T: PartialEq> PartialEq for PlaySection<T> {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0) || *self.0 == *other.0
    }
}

impl<T: Eq> Eq for PlaySection<T> {}

impl<T: Serialize> Serialize for PlaySection<T> {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        self.0.serialize(serializer)
    }
}

impl<'de, T: Deserialize<'de>> Deserialize<'de> for PlaySection<T> {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        T::deserialize(deserializer).map(Self::new)
    }
}

/// Declares a `ClassPlay` subsystem struct, its shared default [`DefaultSection`] backing,
/// and its zero-buffering `MapAccess` field dispatcher.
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

        impl $crate::class_play::DefaultSection for $name {
            fn default_arc() -> std::sync::Arc<Self> {
                static DEFAULT: std::sync::OnceLock<std::sync::Arc<$name>> =
                    std::sync::OnceLock::new();
                std::sync::Arc::clone(DEFAULT.get_or_init(|| std::sync::Arc::new(Self::default())))
            }
        }

        impl $name {
            #[cfg(test)]
            pub(super) const SERIALIZED_FIELDS: &'static [&'static str] = &[
                $(stringify!($field),)*
            ];

            pub(super) fn deserialize_field<'de, A>(
                section: &mut $crate::class_play::PlaySection<Self>,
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
                            let value: $ty = map.next_value()?;
                            if section.as_ref().$field != value {
                                section.make_mut().$field = value;
                            }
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
pub mod non_vancian;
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
pub use non_vancian::*;
pub use psionics::*;
pub use scene::*;
pub use spirit::*;

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct ClassPlay {
    /// Incremented on every committed transition to reject duplicate/stale form submissions.
    pub revision: u64,
    #[serde(flatten)]
    pub scene: PlaySection<ScenePlay>,
    #[serde(flatten)]
    pub combat: PlaySection<CombatPlay>,
    #[serde(flatten)]
    pub martial_stealth: PlaySection<MartialStealthPlay>,
    #[serde(flatten)]
    pub arcane: PlaySection<ArcanePlay>,
    #[serde(flatten)]
    pub bard: PlaySection<BardPlay>,
    #[serde(flatten)]
    pub divine: PlaySection<DivinePlay>,
    #[serde(flatten)]
    pub spirit: PlaySection<SpiritPlay>,
    #[serde(flatten)]
    pub psionics: PlaySection<PsionicsPlay>,
    #[serde(flatten)]
    pub draconic: PlaySection<DraconicPlay>,
    #[serde(flatten)]
    pub companions: PlaySection<CompanionsPlay>,
    #[serde(flatten)]
    pub non_vancian: PlaySection<NonVancianPlay>,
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
                    let handled =
                        ScenePlay::deserialize_field(&mut play.scene, k, &mut map, &mut seen)?
                            || CombatPlay::deserialize_field(
                                &mut play.combat,
                                k,
                                &mut map,
                                &mut seen,
                            )?
                            || MartialStealthPlay::deserialize_field(
                                &mut play.martial_stealth,
                                k,
                                &mut map,
                                &mut seen,
                            )?
                            || ArcanePlay::deserialize_field(
                                &mut play.arcane,
                                k,
                                &mut map,
                                &mut seen,
                            )?
                            || BardPlay::deserialize_field(&mut play.bard, k, &mut map, &mut seen)?
                            || DivinePlay::deserialize_field(
                                &mut play.divine,
                                k,
                                &mut map,
                                &mut seen,
                            )?
                            || SpiritPlay::deserialize_field(
                                &mut play.spirit,
                                k,
                                &mut map,
                                &mut seen,
                            )?
                            || PsionicsPlay::deserialize_field(
                                &mut play.psionics,
                                k,
                                &mut map,
                                &mut seen,
                            )?
                            || DraconicPlay::deserialize_field(
                                &mut play.draconic,
                                k,
                                &mut map,
                                &mut seen,
                            )?
                            || CompanionsPlay::deserialize_field(
                                &mut play.companions,
                                k,
                                &mut map,
                                &mut seen,
                            )?
                            || NonVancianPlay::deserialize_field(
                                &mut play.non_vancian,
                                k,
                                &mut map,
                                &mut seen,
                            )?;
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
            ("non_vancian", NonVancianPlay::SERIALIZED_FIELDS),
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
        assert_eq!(seen.len(), 301, "expected exactly 301 serialized JSON keys");
    }
}
