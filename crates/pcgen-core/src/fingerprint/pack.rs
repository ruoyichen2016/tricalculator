//! Top-level rule-pack encoders (`CompiledEntity`, progressions, class grants,
//! variants), [`rules_fingerprint`], and [`BuildProvenance`].

use super::creature_body::{write_race_ancestry, write_template_transform_def};
use super::hasher::{canonical_enum, canonical_struct, CanonicalHash, FingerprintHasher};
use crate::abstract_values::BypassFormula;
use crate::class_grant::{ClassGrant, GrantMode};
use crate::coords::{CutId, LensId};
use crate::domain::{
    AttackProgression, BonusFeatTrack, ClassDefinition, ClassProgression, RaceDefinition,
    TemplateDefinition,
};
use crate::extensions::ExtensionPackManifest;
use crate::facet_mask::{CutSpec, FacetMask};
use crate::magic_track::MagicTrackIR;
use crate::pack::CompiledRulePack;
use crate::rule_lens::RuleLens;
use crate::rules::{CompiledEntity, ExchangeLevel};
use crate::slot_algebra::SlotTree;
use crate::variants::VariantDefinition;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fmt::Write as _;

// `legacy_tags`, `unsupported_tags`, and file `source` are reporting /
// provenance metadata rather than runtime semantics.
// Creature traits are runtime semantics now that the engine consumes
// them for snapshot fields such as vision / DR / SR / natural attacks.
canonical_struct!(
    CompiledEntity {
        id,
        category,
        name,
        type_tags,
        ability_category,
        facts,
        traits,
        temporary_value,
        metadata,
        effects,
        requirements,
    }
    ignore {
        legacy_tags,
        unsupported_tags,
        source,
    }
);

fn entity_tiebreak_hash(entity: &CompiledEntity) -> u64 {
    let mut hasher = FingerprintHasher::new();
    entity.canonical_hash(&mut hasher);
    hasher.finish_u64()
}

canonical_struct!(ExchangeLevel {
    donating_class,
    minimum_level,
    maximum_levels,
    floor_level,
});

canonical_struct!(ClassProgression {
    base_attack_bonus,
    fortitude,
    reflex,
    will,
    skill_points_per_level,
    first_level_skill_points,
    hit_die,
    skill_multiplier,
    levels_per_feat,
    add_levels,
    excluded_class,
    exchange_level,
    class_skills,
});

canonical_enum!(GrantMode {
    Automatic,
    Selectable,
});

canonical_struct!(ClassGrant {
    pool,
    feature,
    mode,
    unless_replaced,
    unless_category,
    guards,
});

canonical_struct!(BonusFeatTrack {
    id,
    name,
    levels,
    allowed_types,
    allowed_feats,
});

/// Hash what each class level grants, including data-driven bonus feat tracks.
///
/// This used to hash `ClassProgression::features_by_level`, a copy of the same
/// rows.  Hashing the class directly keeps the coverage now that the copy is
/// gone, and also covers `ClassDefinition::bonus_feat_tracks`.
fn write_class_grants(hasher: &mut FingerprintHasher, class: &ClassDefinition) {
    hasher.begin_struct("ClassGrants");
    hasher.write_named_field("level_abilities", &class.level_abilities);
    hasher.write_named_field("bonus_feat_tracks", &class.bonus_feat_tracks);
    hasher.end_struct();
}

canonical_enum!(AttackProgression {
    Full,
    ThreeQuarter,
    Half,
    Custom,
    None,
});

// `summary` is descriptive presentation text, not runtime semantics.
canonical_struct!(
    VariantDefinition {
        id,
        name,
        applies_to,
        replaces,
        grants,
        class_skills,
        bonus_tags,
        effects,
        spellcaster_advance,
        kind,
        override_hit_die,
        override_attack,
        override_skill_points,
    }
    ignore {
        summary,
    }
);

/// Inputs needed to fingerprint a compiled rule pack.
///
/// `pcgen-import::CompiledRulePack` deserializes into this shape; keeping the
/// fingerprint function generic over borrowed maps avoids a dependency cycle
/// between `pcgen-core` and `pcgen-import`.
pub struct RuleFingerprintInput<'a> {
    pub game_mode: &'a str,
    pub sources: &'a [String],
    pub entities: &'a [CompiledEntity],
    pub progressions: &'a BTreeMap<String, ClassProgression>,
    /// Class definitions, hashed for their per-level grants and bonus feat tracks.
    pub classes: &'a BTreeMap<String, ClassDefinition>,
    pub variants: &'a BTreeMap<String, VariantDefinition>,
    /// Optional digest of typed definitions that are not (yet) expressible as
    /// entities/progressions, so that adding definitions still invalidates.
    pub typed_digest: &'a str,
}

/// Deterministic fingerprint of a compiled rule pack's runtime semantics.
pub fn rules_fingerprint(input: &RuleFingerprintInput<'_>) -> String {
    let mut hasher = FingerprintHasher::new();
    hasher.write_tag("pcgen-rust/rules/v2");

    hasher.write_named_field("game_mode", input.game_mode);

    let mut sources: Vec<&str> = input.sources.iter().map(String::as_str).collect();
    sources.sort_unstable();
    hasher.write_named_field("sources", &sources);

    // Entities are keyed by stable IDs and sorted, so graph load order does
    // not change the fingerprint (tie-broken by canonical entity hash in case
    // two records share the same identity tuple).
    let mut entities: Vec<&CompiledEntity> = input.entities.iter().collect();
    entities.sort_by(|a, b| {
        (&a.id, &a.category, &a.name)
            .cmp(&(&b.id, &b.category, &b.name))
            .then_with(|| entity_tiebreak_hash(a).cmp(&entity_tiebreak_hash(b)))
    });
    hasher.write_named_field("entities", &entities);

    hasher.write_named_field("progressions", input.progressions);

    hasher.write_field("classes");
    hasher.write_map(
        input.classes,
        |h, name| h.write_str(name),
        write_class_grants,
    );

    hasher.write_named_field("variants", input.variants);

    hasher.write_named_field("typed", input.typed_digest);
    hasher.finish()
}

/// Borrowed inputs for exhaustively fingerprinting the abstract-value kernel
/// layer carried on [`CompiledRulePack`].
pub struct RulePackKernelFingerprintInput<'a> {
    pub slot_trees: &'a BTreeMap<String, SlotTree>,
    pub rule_lenses: &'a BTreeMap<LensId, RuleLens>,
    pub skill_cuts: &'a BTreeMap<CutId, CutSpec>,
    pub magic_tracks: &'a BTreeMap<String, MagicTrackIR>,
    pub lifted_class_skills: &'a BTreeMap<String, FacetMask>,
    pub lifted_race_dr: &'a BTreeMap<String, Vec<(i32, BypassFormula)>>,
    pub default_lens_id: Option<&'a LensId>,
    pub mounted_extensions: &'a [ExtensionPackManifest],
    pub races: &'a BTreeMap<String, RaceDefinition>,
    pub templates: &'a BTreeMap<String, TemplateDefinition>,
}

/// Deterministic, `Debug`-free canonical fingerprint of the abstract-value
/// kernel tables (`SlotTree`s, `RuleLens`es, `CutSpec`s, `MagicTrackIR`s, lifted
/// class skills, lifted race DR, default lens, mounted extensions, structured
/// race ancestry/ARTs, and structured template transforms).
pub fn rules_kernel_fingerprint(input: &RulePackKernelFingerprintInput<'_>) -> String {
    let mut hasher = FingerprintHasher::new();
    hasher.write_tag("pcgen-rust/rules-kernel/abstract-u");
    hasher.write_named_field("slot_trees", input.slot_trees);
    hasher.write_named_field("rule_lenses", input.rule_lenses);
    hasher.write_named_field("skill_cuts", input.skill_cuts);
    hasher.write_named_field("magic_tracks", input.magic_tracks);
    hasher.write_named_field("lifted_class_skills", input.lifted_class_skills);
    hasher.write_named_field("lifted_race_dr", input.lifted_race_dr);
    hasher.write_named_field("default_lens_id", &input.default_lens_id);
    hasher.write_named_field("mounted_extensions", &input.mounted_extensions);
    hasher.write_field("races_ancestry");
    hasher.write_map(input.races, |h, key| h.write_str(key), write_race_ancestry);
    hasher.write_field("templates_transform");
    hasher.write_map(
        input.templates,
        |h, key| h.write_str(key),
        write_template_transform_def,
    );
    hasher.finish()
}

/// Deterministic fingerprint of a [`CompiledRulePack`]'s abstract-value kernel layer.
pub fn compiled_pack_kernel_fingerprint(pack: &CompiledRulePack) -> String {
    rules_kernel_fingerprint(&RulePackKernelFingerprintInput {
        slot_trees: &pack.slot_trees,
        rule_lenses: &pack.rule_lenses,
        skill_cuts: &pack.skill_cuts,
        magic_tracks: &pack.magic_tracks,
        lifted_class_skills: &pack.lifted_class_skills,
        lifted_race_dr: &pack.lifted_race_dr,
        default_lens_id: pack.default_lens_id.as_ref(),
        mounted_extensions: &pack.mounted_extensions,
        races: &pack.races,
        templates: &pack.templates,
    })
}

/// Human-readable build provenance attached to snapshots and reports.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BuildProvenance {
    /// Fingerprint of the compiled rule pack semantics.
    #[serde(default)]
    pub rules_fingerprint: String,
    /// Upstream PCGen data revision (e.g. a commit SHA), when known.
    #[serde(default)]
    pub data_ref: Option<String>,
    /// Game mode of the compiled pack.
    #[serde(default)]
    pub game_mode: Option<String>,
}

impl BuildProvenance {
    pub fn new(
        rules_fingerprint: impl Into<String>,
        data_ref: Option<String>,
        game_mode: Option<String>,
    ) -> Self {
        Self {
            rules_fingerprint: rules_fingerprint.into(),
            data_ref,
            game_mode,
        }
    }

    /// Compact one-line rendering for CLI/output layers.
    pub fn render(&self) -> String {
        let mut out = self.rules_fingerprint.clone();
        if let Some(data_ref) = &self.data_ref {
            let _ = write!(out, " data={data_ref}");
        }
        if let Some(game_mode) = &self.game_mode {
            let _ = write!(out, " mode={game_mode}");
        }
        out
    }
}
