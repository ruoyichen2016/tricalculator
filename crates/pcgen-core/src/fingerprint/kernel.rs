//! Exhaustive canonical fingerprint encoders for the v8 abstract-value kernel,
//! multi-modal weapons, `FacetMask` cuts, 8-axis `RuleLens`, and extension metadata.
//!
//! Zero `Debug` (`{:?}`) formatting is used anywhere in this module. Every struct
//! is destructured exhaustively and every enum is matched exhaustively so adding
//! any field or variant causes a compile error until hashed.

use super::hasher::{canonical_enum, canonical_struct, CanonicalHash, FingerprintHasher};
use crate::abstract_values::{
    BabGrade, BypassFormula, ContainerKind, CritProfile, D20Mult, DiceTerm, ManeuverMod,
    MetamagicAdjustment, NaturalArmorKind, SaveGrade, ScalingTrackFormula, TwoFloorMetamagic,
};
use crate::coords::{
    AuraSourceKey, ChannelId, ClassFamilyId, CutId, ExtensionPackId, FcbOptionId, LeaseId, LensId,
    ScalingTrackId, SkillCoord, SlotPath,
};
use crate::extensions::{ExtensionDiagnostic, ExtensionPackManifest, ExtensionPin};
use crate::facet_mask::{
    CutSkillEntry, CutSpec, FacetMask, ModifierClassification, OpenSubTrackKind,
};
use crate::rule_lens::{
    AggLens, CombatManeuverKind, ConcentrationLens, ContestLens, CritStackLens, DrClosureLens,
    FavoredClassLens, FeatCadence, FrameLens, HorizonLens, ManeuverActionRule, ManeuverSlotMode,
    ManeuverWeaponUsage, PrCSaveLens, RuleLens, SkillCutLens, SkillRankModel,
};
use crate::weapon_modes::{
    AttackDelivery, BaseDieSpec, CreatureSize, DieSizeChart, DoubleWeaponEnd, DrawAction,
    PostThrowState, RealSize, VirtualSize, WeaponSpec, WeaponUsageMode, WieldTopology,
};

macro_rules! canonical_symbol_newtype {
    ($ty:ident) => {
        impl CanonicalHash for $ty {
            fn canonical_hash(&self, hasher: &mut FingerprintHasher) {
                hasher.begin_struct(stringify!($ty));
                hasher.write_str(self.as_str());
                hasher.end_struct();
            }
        }
    };
}

// ---------------------------------------------------------------------------
// coords.rs
// ---------------------------------------------------------------------------

canonical_symbol_newtype!(LensId);
canonical_symbol_newtype!(CutId);
canonical_symbol_newtype!(SlotPath);
canonical_symbol_newtype!(ChannelId);
canonical_symbol_newtype!(ScalingTrackId);
canonical_symbol_newtype!(ClassFamilyId);
canonical_symbol_newtype!(FcbOptionId);
canonical_symbol_newtype!(AuraSourceKey);
canonical_symbol_newtype!(ExtensionPackId);

impl CanonicalHash for LeaseId {
    fn canonical_hash(&self, hasher: &mut FingerprintHasher) {
        let Self(raw) = self;
        hasher.begin_struct("LeaseId");
        hasher.write_u64(*raw);
        hasher.end_struct();
    }
}

canonical_struct!(SkillCoord { h, c });

// ---------------------------------------------------------------------------
// abstract_values.rs
// ---------------------------------------------------------------------------

canonical_enum!(BabGrade { Poor, Medium, Full });

canonical_enum!(SaveGrade { Poor, Good });

canonical_enum!(ContainerKind {
    BaseClass,
    PrestigeClass,
    RacialHd,
});

canonical_struct!(ManeuverMod { grades, flat });

impl CanonicalHash for D20Mult {
    fn canonical_hash(&self, hasher: &mut FingerprintHasher) {
        let Self { multiplier } = self;
        let _ = multiplier;
        hasher.begin_struct("D20Mult");
        hasher.write_named_field("factor", &self.factor());
        hasher.end_struct();
    }
}

canonical_struct!(CritProfile {
    base_span,
    threat_doublers,
    post_double_flat,
});

canonical_struct!(DiceTerm {
    count,
    sides,
    flat_attached,
});

canonical_struct!(MetamagicAdjustment {
    base_delta,
    feat_reduction,
    feat_floor,
});

canonical_struct!(TwoFloorMetamagic {
    adjustments,
    spell_reduction,
    spell_delta_floor,
});

canonical_enum!(BypassFormula {
    unit: [Untyped],
    tuple: [Atom(name), All(items), Any(items)],
});

canonical_enum!(NaturalArmorKind {
    Base,
    Increase,
    Enhancement,
});

canonical_struct!(ScalingTrackFormula {
    startup,
    per_frame_rate_cap,
    hd_capped_boost,
    uncapped_bonus,
});

// ---------------------------------------------------------------------------
// weapon_modes.rs
// ---------------------------------------------------------------------------

canonical_enum!(DrawAction {
    MoveUnlessQuickDraw,
    FreeLikeAmmo,
});

canonical_enum!(PostThrowState {
    DroppedAtTarget,
    ReturnNextTurnStart,
    ImmediateReturn,
});

canonical_struct!(DoubleWeaponEnd {
    label,
    base_damage,
    crit_profile,
    crit_multiplier,
    damage_types,
    counts_as_light,
});

canonical_enum!(AttackDelivery {
    Melee,
    Thrown,
    Projectile,
});

canonical_enum!(WeaponUsageMode {
    unit: [MeleeOneHanded],
    fields: [
        MeleeTwoHanded {
            two_hand_power_eligible
        },
        MeleeDouble { end_a, end_b },
        Thrown {
            range_increment,
            draw_action,
            post_throw_state
        },
        Projectile {
            range_increment,
            composite_cap
        },
    ],
});

canonical_enum!(CreatureSize {
    Fine,
    Diminutive,
    Tiny,
    Small,
    Medium,
    Large,
    Huge,
    Gargantuan,
    Colossal,
});

canonical_struct!(WeaponSpec {
    id,
    name,
    base_damage,
    base_size,
    crit_profile,
    crit_multiplier,
    is_light,
    is_finesseable,
    damage_types,
    modes,
});

canonical_enum!(WieldTopology {
    unit: [OneHanded, TwoHanded, TwoWeaponFighting, DoubleWeaponTwf],
    fields: [
        BucklerSharedHand {
            suppress_shield_ac_until_next_turn,
            unhindering
        },
        ShieldBashOffHand { retain_shield_ac },
    ],
});

canonical_enum!(DieSizeChart {
    Dnd35Dmg,
    Pf1Unified2015,
});

canonical_struct!(RealSize {
    base_size,
    polymorph_size,
    non_polymorph_delta,
    weapon_size_offset,
});

canonical_struct!(VirtualSize {
    max_pos_virtual,
    max_neg_virtual,
});

canonical_struct!(BaseDieSpec {
    natural_die,
    natural_base_size,
    sacred_weapon_die,
    sacred_base_size,
    real_size,
    virtual_size,
    chart,
});

// ---------------------------------------------------------------------------
// facet_mask.rs
// ---------------------------------------------------------------------------

impl CanonicalHash for FacetMask {
    fn canonical_hash(&self, hasher: &mut FingerprintHasher) {
        let Self(bits) = self;
        hasher.begin_struct("FacetMask");
        hasher.write_u64(*bits);
        hasher.end_struct();
    }
}

canonical_enum!(ModifierClassification {
    unit: [Unconditional, Disjoint],
    tuple: [Situational(mask)],
});

canonical_enum!(OpenSubTrackKind {
    Craft,
    Perform,
    Profession,
    Knowledge,
});

canonical_struct!(CutSkillEntry {
    id,
    name,
    mask,
    key_ability,
    armor_check_penalty,
    trained_only,
    sub_track,
});

canonical_struct!(CutSpec { id, name, skills });

// ---------------------------------------------------------------------------
// rule_lens.rs
// ---------------------------------------------------------------------------

canonical_struct!(SkillCutLens { cut_id });

canonical_enum!(SkillRankModel {
    Dnd35QuadFirst,
    Pf1ClassBonus,
});

canonical_enum!(FeatCadence {
    Every3Levels,
    Every2Levels,
});

impl CanonicalHash for FavoredClassLens {
    fn canonical_hash(&self, hasher: &mut FingerprintHasher) {
        match self {
            Self::Dnd35XpPenalty => {
                hasher.write_variant("FavoredClassLens", "Dnd35XpPenalty");
            }
            Self::Pf1Bonus { allowed_count } => {
                hasher.write_variant("FavoredClassLens", "Pf1Bonus");
                hasher.write_field("allowed_count");
                hasher.write_u32(u32::from(*allowed_count));
            }
        }
    }
}

canonical_enum!(PrCSaveLens {
    SameAsBase,
    ReducedStartup,
});

canonical_enum!(AggLens {
    TabularPerClass,
    FractionalUnified,
    GestaltFrameMax,
});

canonical_enum!(CombatManeuverKind {
    BullRush,
    DirtyTrick,
    Disarm,
    Drag,
    Grapple,
    Overrun,
    Reposition,
    Steal,
    Sunder,
    Trip,
});

canonical_enum!(ManeuverSlotMode {
    ReplaceMeleeAttack,
    StandardAction,
});

canonical_enum!(ManeuverWeaponUsage {
    InheritsWeaponDelta,
    BodyOnly,
});

canonical_struct!(ManeuverActionRule {
    slot_mode,
    weapon_usage,
    requires_target_not_prone,
});

canonical_enum!(ContestLens {
    Dnd35Opposed,
    Pf1CmbCmd,
});

canonical_enum!(CritStackLens {
    NonStacking,
    AdditiveD20Mult,
});

canonical_enum!(ConcentrationLens {
    SkillOnDemand,
    CasterCheck,
});

canonical_enum!(DrClosureLens {
    Dnd35Strict,
    Pf1EnhancementClosure,
});

canonical_struct!(FrameLens {
    skill_rank_model,
    favored_class,
    prc_save,
});

canonical_struct!(HorizonLens {
    skill_cut,
    feat_cadence,
    aggregation,
    contest,
    crit_stack,
    die_size_chart,
    concentration,
    dr_closure,
});

canonical_struct!(RuleLens { id, frame, horizon });

// ---------------------------------------------------------------------------
// extensions.rs
// ---------------------------------------------------------------------------

canonical_struct!(ExtensionPackManifest {
    pack_id,
    semver,
    description,
    lenses,
    content_sha256,
});

canonical_struct!(ExtensionPin {
    pack_id,
    semver,
    content_sha256,
});

canonical_enum!(ExtensionDiagnostic {
    fields: [
        MissingExtension { pack_id, semver },
        ExtensionHashChanged {
            pack_id,
            expected_sha256,
            actual_sha256
        },
    ],
});

// ---------------------------------------------------------------------------
// Public FingerprintHasher kernel writers & standalone digest helpers
// ---------------------------------------------------------------------------

impl FingerprintHasher {
    pub fn write_lens_id(&mut self, value: &LensId) {
        value.canonical_hash(self);
    }

    pub fn write_cut_id(&mut self, value: &CutId) {
        value.canonical_hash(self);
    }

    pub fn write_slot_path(&mut self, value: &SlotPath) {
        value.canonical_hash(self);
    }

    pub fn write_channel_id(&mut self, value: &ChannelId) {
        value.canonical_hash(self);
    }

    pub fn write_scaling_track_id(&mut self, value: &ScalingTrackId) {
        value.canonical_hash(self);
    }

    pub fn write_lease_id(&mut self, value: LeaseId) {
        value.canonical_hash(self);
    }

    pub fn write_class_family_id(&mut self, value: &ClassFamilyId) {
        value.canonical_hash(self);
    }

    pub fn write_fcb_option_id(&mut self, value: &FcbOptionId) {
        value.canonical_hash(self);
    }

    pub fn write_aura_source_key(&mut self, value: &AuraSourceKey) {
        value.canonical_hash(self);
    }

    pub fn write_extension_pack_id(&mut self, value: &ExtensionPackId) {
        value.canonical_hash(self);
    }

    pub fn write_skill_coord(&mut self, value: SkillCoord) {
        value.canonical_hash(self);
    }

    pub fn write_bab_grade(&mut self, value: BabGrade) {
        value.canonical_hash(self);
    }

    pub fn write_save_grade(&mut self, value: SaveGrade) {
        value.canonical_hash(self);
    }

    pub fn write_container_kind(&mut self, value: ContainerKind) {
        value.canonical_hash(self);
    }

    pub fn write_maneuver_mod(&mut self, value: ManeuverMod) {
        value.canonical_hash(self);
    }

    pub fn write_d20_mult(&mut self, value: D20Mult) {
        value.canonical_hash(self);
    }

    pub fn write_crit_profile(&mut self, value: CritProfile) {
        value.canonical_hash(self);
    }

    pub fn write_dice_term(&mut self, value: DiceTerm) {
        value.canonical_hash(self);
    }

    pub fn write_two_floor_metamagic(&mut self, value: &TwoFloorMetamagic) {
        value.canonical_hash(self);
    }

    pub fn write_bypass_formula(&mut self, value: &BypassFormula) {
        value.canonical_hash(self);
    }

    pub fn write_natural_armor_kind(&mut self, value: NaturalArmorKind) {
        value.canonical_hash(self);
    }

    pub fn write_scaling_track_formula(&mut self, value: ScalingTrackFormula) {
        value.canonical_hash(self);
    }

    pub fn write_weapon_spec(&mut self, value: &WeaponSpec) {
        value.canonical_hash(self);
    }

    pub fn write_weapon_usage_mode(&mut self, value: &WeaponUsageMode) {
        value.canonical_hash(self);
    }

    pub fn write_attack_delivery(&mut self, value: AttackDelivery) {
        value.canonical_hash(self);
    }

    pub fn write_wield_topology(&mut self, value: WieldTopology) {
        value.canonical_hash(self);
    }

    pub fn write_die_size_chart(&mut self, value: DieSizeChart) {
        value.canonical_hash(self);
    }

    pub fn write_base_die_spec(&mut self, value: BaseDieSpec) {
        value.canonical_hash(self);
    }

    pub fn write_facet_mask(&mut self, value: FacetMask) {
        value.canonical_hash(self);
    }

    pub fn write_cut_spec(&mut self, value: &CutSpec) {
        value.canonical_hash(self);
    }

    pub fn write_frame_lens(&mut self, value: FrameLens) {
        value.canonical_hash(self);
    }

    pub fn write_horizon_lens(&mut self, value: &HorizonLens) {
        value.canonical_hash(self);
    }

    pub fn write_rule_lens(&mut self, value: &RuleLens) {
        value.canonical_hash(self);
    }

    pub fn write_extension_manifest(&mut self, value: &ExtensionPackManifest) {
        value.canonical_hash(self);
    }

    pub fn write_extension_pin(&mut self, value: &ExtensionPin) {
        value.canonical_hash(self);
    }

    pub fn write_extension_diagnostic(&mut self, value: &ExtensionDiagnostic) {
        value.canonical_hash(self);
    }
}

/// Deterministic fingerprint of a [`RuleLens`].
pub fn rule_lens_fingerprint(lens: &RuleLens) -> String {
    let mut hasher = FingerprintHasher::new();
    hasher.write_tag("pcgen-rust/kernel/rule-lens");
    hasher.write_rule_lens(lens);
    hasher.finish()
}

/// Deterministic fingerprint of a [`CutSpec`].
pub fn cut_spec_fingerprint(cut: &CutSpec) -> String {
    let mut hasher = FingerprintHasher::new();
    hasher.write_tag("pcgen-rust/kernel/cut-spec");
    hasher.write_cut_spec(cut);
    hasher.finish()
}

/// Deterministic fingerprint of a [`WeaponSpec`].
pub fn weapon_spec_fingerprint(spec: &WeaponSpec) -> String {
    let mut hasher = FingerprintHasher::new();
    hasher.write_tag("pcgen-rust/kernel/weapon-spec");
    hasher.write_weapon_spec(spec);
    hasher.finish()
}

/// Deterministic fingerprint of an [`ExtensionPackManifest`].
pub fn extension_manifest_fingerprint(manifest: &ExtensionPackManifest) -> String {
    let mut hasher = FingerprintHasher::new();
    hasher.write_tag("pcgen-rust/kernel/extension-manifest");
    hasher.write_extension_manifest(manifest);
    hasher.finish()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rational::Rational;
    use std::collections::BTreeSet;

    #[test]
    fn symbol_newtypes_are_domain_separated() {
        let mut h_lens = FingerprintHasher::new();
        h_lens.write_lens_id(&LensId::new("shared"));

        let mut h_cut = FingerprintHasher::new();
        h_cut.write_cut_id(&CutId::new("shared"));

        let mut h_slot = FingerprintHasher::new();
        h_slot.write_slot_path(&SlotPath::new("shared"));

        let mut h_chan = FingerprintHasher::new();
        h_chan.write_channel_id(&ChannelId::new("shared"));

        let digests = BTreeSet::from([
            h_lens.finish(),
            h_cut.finish(),
            h_slot.finish(),
            h_chan.finish(),
        ]);
        assert_eq!(digests.len(), 4);
    }

    #[test]
    fn rule_lens_fingerprint_is_sensitive_to_every_axis() {
        let presets = [
            RuleLens::dnd30(),
            RuleLens::dnd35(),
            RuleLens::pf1_core(),
            RuleLens::pf1_unchained(),
        ];
        let mut seen = BTreeSet::new();
        for preset in &presets {
            let fp = rule_lens_fingerprint(preset);
            assert!(fp.starts_with("fnv1a64:"));
            assert!(seen.insert(fp), "preset '{}' collided", preset.id);
        }

        // Mutating FavoredClassLens::Pf1Bonus { allowed_count } must alter digest
        let mut multitalented = RuleLens::pf1_core();
        multitalented.frame.favored_class = FavoredClassLens::Pf1Bonus { allowed_count: 2 };
        assert_ne!(
            rule_lens_fingerprint(&RuleLens::pf1_core()),
            rule_lens_fingerprint(&multitalented)
        );
    }

    #[test]
    fn weapon_spec_and_abstract_value_fingerprints_are_sensitive() {
        let base_weapon = WeaponSpec {
            id: "dagger".to_string(),
            name: "Dagger".to_string(),
            base_damage: DiceTerm::dice_only(1, 4),
            base_size: CreatureSize::Medium,
            crit_profile: CritProfile::new(2, 0, 0),
            crit_multiplier: D20Mult::DOUBLE,
            is_light: true,
            is_finesseable: true,
            damage_types: vec!["piercing".to_string()],
            modes: vec![WeaponUsageMode::MeleeOneHanded],
        };
        let mut thrown_weapon = base_weapon.clone();
        thrown_weapon.modes.push(WeaponUsageMode::Thrown {
            range_increment: 10,
            draw_action: DrawAction::MoveUnlessQuickDraw,
            post_throw_state: PostThrowState::ReturnNextTurnStart,
        });
        assert_ne!(
            weapon_spec_fingerprint(&base_weapon),
            weapon_spec_fingerprint(&thrown_weapon)
        );

        // Two SkillCoords with same sum (4) but different (h, c) coordinates hash distinctly
        let mut h1 = FingerprintHasher::new();
        h1.write_skill_coord(SkillCoord::new(
            Rational::from_integer(3),
            Rational::from_integer(1),
        ));
        let mut h2 = FingerprintHasher::new();
        h2.write_skill_coord(SkillCoord::new(
            Rational::from_integer(0),
            Rational::from_integer(4),
        ));
        assert_ne!(h1.finish(), h2.finish());

        // FacetMask sensitivity
        let mut f1 = FingerprintHasher::new();
        f1.write_facet_mask(FacetMask::ACROBATICS);
        let mut f2 = FingerprintHasher::new();
        f2.write_facet_mask(FacetMask::STEALTH);
        assert_ne!(f1.finish(), f2.finish());
    }

    #[test]
    fn extension_manifest_and_cut_spec_fingerprints_are_deterministic() {
        let manifest = ExtensionPackManifest {
            pack_id: ExtensionPackId::new("sample_pack"),
            semver: "0.1.0".to_string(),
            description: "Synthetic test manifest".to_string(),
            lenses: vec![LensId::new("sample_lens")],
            content_sha256: "0000".to_string(),
        };
        let fp1 = extension_manifest_fingerprint(&manifest);
        let fp2 = extension_manifest_fingerprint(&manifest);
        assert_eq!(fp1, fp2);

        let mut modified = manifest;
        modified.content_sha256 = "1111".to_string();
        assert_ne!(fp1, extension_manifest_fingerprint(&modified));

        let cut = CutSpec {
            id: CutId::new("dnd35"),
            name: "3.5e Core".to_string(),
            skills: vec![CutSkillEntry {
                id: "jump".to_string(),
                name: "Jump".to_string(),
                mask: FacetMask::JUMP,
                key_ability: "STR".to_string(),
                armor_check_penalty: true,
                trained_only: false,
                sub_track: None,
            }],
        };
        assert!(cut_spec_fingerprint(&cut).starts_with("fnv1a64:"));
    }
}
