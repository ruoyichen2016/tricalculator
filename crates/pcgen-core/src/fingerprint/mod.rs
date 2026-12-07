//! Deterministic fingerprints.
//!
//! The fingerprint is a stable, dependency-free FNV-1a 64-bit hash over an
//! explicitly structured, domain-separated canonical byte stream.  It is
//! intended for cache invalidation and provenance, not for security.
//!
//! Every enum is encoded via an exhaustive `match` and every semantic struct
//! via explicit field destructuring — zero `Debug` (`{:?}`) formatting is used
//! anywhere in this module — so rule-pack fingerprints are immune to Rust
//! toolchain `Debug` output changes or struct layout churn, and adding a new
//! enum variant or semantic field triggers a compile error instead of silently
//! dropping data from the digest.
//!
//! [`rules_fingerprint`] hashes the *semantic* content of a compiled rule
//! pack (entities, typed definitions, progressions, variants) in a
//! deterministic order.  Import coverage statistics and reporting-only tags
//! (`legacy_tags`, `unsupported_tags`) are deliberately excluded: changing
//! them must not invalidate a character cache.

pub mod creature_body;
pub mod decisions_and_magic;
mod hasher;
mod kernel;
mod magic;
mod pack;
mod predicate;
mod rules;
pub mod slot_algebra;
pub mod stat_dag;
mod subsystems;

pub use creature_body::{
    creature_body_fingerprint, monster_progression_ref_fingerprint, race_ancestry_fingerprint,
    template_transform_fingerprint,
};
pub use decisions_and_magic::{
    decision_record_fingerprint, fcb_choice_fingerprint, magic_track_ir_fingerprint,
};
pub use hasher::{hash_parts, stable_fingerprint, FingerprintHasher};
pub use kernel::{
    cut_spec_fingerprint, extension_manifest_fingerprint, rule_lens_fingerprint,
    weapon_spec_fingerprint,
};
pub use pack::{
    compiled_pack_kernel_fingerprint, rules_fingerprint, rules_kernel_fingerprint, BuildProvenance,
    RuleFingerprintInput, RulePackKernelFingerprintInput,
};
pub use rules::companion_mod_fingerprint;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::identity::EntityId;
    use crate::rules::{
        CompiledEntity, Effect, EffectAction, EffectPhase, Provenance as EffectSource,
    };
    use crate::vocab::EntityCategory;
    use std::collections::BTreeMap;

    fn entity(key: &str, effects: Vec<Effect>) -> CompiledEntity {
        CompiledEntity {
            id: EntityId::from_pcgen("3e", "srd", "CLASS", key),
            category: EntityCategory::Class,
            name: key.to_string(),
            type_tags: Vec::new(),
            effects,
            requirements: Vec::new(),
            legacy_tags: Vec::new(),
            unsupported_tags: Vec::new(),
            source: "test.lst".to_string(),
            ability_category: None,
            temporary_value: None,
            facts: Default::default(),
            traits: Default::default(),
            metadata: Default::default(),
        }
    }

    fn effect(value: &str) -> Effect {
        Effect {
            phase: EffectPhase::Class,
            condition: None,
            action: EffectAction::GrantTag {
                tag: value.to_string(),
            },
            source: EffectSource::new("test.lst", "test"),
        }
    }

    #[test]
    fn fingerprint_is_stable_and_order_independent() {
        let a = entity("Fighter", vec![effect("A")]);
        let b = entity("Wizard", vec![effect("B")]);
        let progressions = BTreeMap::new();
        let variants = BTreeMap::new();

        let first = rules_fingerprint(&RuleFingerprintInput {
            game_mode: "3e",
            sources: &["a.pcc".to_string(), "b.pcc".to_string()],
            entities: &[a.clone(), b.clone()],
            progressions: &progressions,
            classes: &BTreeMap::new(),
            variants: &variants,
            typed_digest: "typed-v1",
        });
        let second = rules_fingerprint(&RuleFingerprintInput {
            game_mode: "3e",
            sources: &["b.pcc".to_string(), "a.pcc".to_string()],
            entities: &[b, a],
            progressions: &progressions,
            classes: &BTreeMap::new(),
            variants: &variants,
            typed_digest: "typed-v1",
        });
        assert_eq!(first, second);
        assert!(first.starts_with("fnv1a64:"));
    }

    #[test]
    fn fingerprint_changes_with_creature_traits() {
        let progressions = BTreeMap::new();
        let variants = BTreeMap::new();
        let mut with_traits = entity("Fighter", vec![]);
        with_traits.traits.vision.push("Darkvision".to_string());

        let base = rules_fingerprint(&RuleFingerprintInput {
            game_mode: "3e",
            sources: &[],
            entities: &[entity("Fighter", vec![])],
            progressions: &progressions,
            classes: &BTreeMap::new(),
            variants: &variants,
            typed_digest: "typed-v1",
        });
        let changed = rules_fingerprint(&RuleFingerprintInput {
            game_mode: "3e",
            sources: &[],
            entities: &[with_traits],
            progressions: &progressions,
            classes: &BTreeMap::new(),
            variants: &variants,
            typed_digest: "typed-v1",
        });
        assert_ne!(base, changed);
    }

    #[test]
    fn fingerprint_changes_with_semantics() {
        let progressions = BTreeMap::new();
        let variants = BTreeMap::new();
        let base = rules_fingerprint(&RuleFingerprintInput {
            game_mode: "3e",
            sources: &[],
            entities: &[entity("Fighter", vec![effect("A")])],
            progressions: &progressions,
            classes: &BTreeMap::new(),
            variants: &variants,
            typed_digest: "typed-v1",
        });
        let changed = rules_fingerprint(&RuleFingerprintInput {
            game_mode: "3e",
            sources: &[],
            entities: &[entity("Fighter", vec![effect("B")])],
            progressions: &progressions,
            classes: &BTreeMap::new(),
            variants: &variants,
            typed_digest: "typed-v1",
        });
        assert_ne!(base, changed);
    }
}
