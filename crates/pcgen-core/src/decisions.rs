//! Unified build, daily, and encounter decision records, domain queries, and
//! keyed fractional Favored Class Bonus (`FcbChoice`) records.
//!
//! Builds directly on [`crate::slot_algebra`] (`DomainQuery`, `DecisionSlotSpec`,
//! `RebindCadence`, `MagicPowerSource`) with zero legacy compatibility shims.

use crate::coords::{ChannelId, ClassFamilyId, FcbOptionId, LeaseId, SlotPath};
use crate::rational::Rational;
pub use crate::slot_algebra::{DecisionSlotSpec, DomainQuery, MagicPowerSource, RebindCadence};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

/// Policy governing whether an unbound [`DecisionSlotSpec`] is a legal no-op.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum UnboundPolicy {
    /// Leaving the slot unbound produces a validation error.
    #[default]
    Required,
    /// Leaving the slot unbound is an explicit legal no-op (e.g. a prestige
    /// class `ActiveMagicTracks` query taken when no eligible track exists).
    AllowUnboundNoOp,
}

pub use UnboundPolicy::AllowUnboundNoOp;

impl UnboundPolicy {
    pub const fn from_allow_flag(allow_unbound_noop: bool) -> Self {
        if allow_unbound_noop {
            Self::AllowUnboundNoOp
        } else {
            Self::Required
        }
    }

    pub const fn allows_unbound_noop(self) -> bool {
        matches!(self, Self::AllowUnboundNoOp)
    }
}

/// Persisted value bound into a [`DecisionSlotSpec`].
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", content = "value", rename_all = "snake_case")]
pub enum DecisionBinding {
    /// Single selected entity, feature, class, or magic-track identifier.
    Bound(String),
    /// Ordered sequential chain of bound choices (e.g. Brawler *Martial Flexibility*).
    BoundChain(Vec<String>),
    /// Explicit legal no-op when the slot permits [`AllowUnboundNoOp`].
    UnboundNoOp,
}

impl DecisionBinding {
    /// Primary bound identifier, if this binding is a single bound choice.
    pub fn primary_value(&self) -> Option<&str> {
        match self {
            Self::Bound(value) => Some(value.as_str()),
            Self::BoundChain(chain) => chain.first().map(String::as_str),
            Self::UnboundNoOp => None,
        }
    }

    /// All bound identifier values carried by this binding.
    pub fn values(&self) -> Vec<&str> {
        match self {
            Self::Bound(value) => vec![value.as_str()],
            Self::BoundChain(chain) => chain.iter().map(String::as_str).collect(),
            Self::UnboundNoOp => Vec::new(),
        }
    }

    pub const fn is_unbound_noop(&self) -> bool {
        matches!(self, Self::UnboundNoOp)
    }
}

/// Persisted record of a character's binding for a [`DecisionSlotSpec`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct DecisionRecord {
    pub slot_path: SlotPath,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner_class_id: Option<String>,
    pub acquired_at_level: u32,
    #[serde(default)]
    pub cadence: RebindCadence,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lease_id: Option<LeaseId>,
    pub binding: DecisionBinding,
    #[serde(default)]
    pub unbound_policy: UnboundPolicy,
    /// Peer slot paths whose bound values must remain distinct from this slot.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub distinct_from: BTreeSet<SlotPath>,
}

impl DecisionRecord {
    /// Create a permanent build-time binding for `slot_path`.
    pub fn permanent(
        slot_path: impl Into<SlotPath>,
        acquired_at_level: u32,
        choice: impl Into<String>,
    ) -> Self {
        Self {
            slot_path: slot_path.into(),
            owner_class_id: None,
            acquired_at_level,
            cadence: RebindCadence::BuildPermanent,
            lease_id: None,
            binding: DecisionBinding::Bound(choice.into()),
            unbound_policy: UnboundPolicy::Required,
            distinct_from: BTreeSet::new(),
        }
    }

    /// Create an explicit legal no-op record for a slot carrying [`AllowUnboundNoOp`].
    pub fn unbound_noop(slot_path: impl Into<SlotPath>, acquired_at_level: u32) -> Self {
        Self {
            slot_path: slot_path.into(),
            owner_class_id: None,
            acquired_at_level,
            cadence: RebindCadence::BuildPermanent,
            lease_id: None,
            binding: DecisionBinding::UnboundNoOp,
            unbound_policy: AllowUnboundNoOp,
            distinct_from: BTreeSet::new(),
        }
    }

    /// Create an encounter-timed lease-backed binding (e.g. *Martial Flexibility*).
    pub fn encounter_lease(
        slot_path: impl Into<SlotPath>,
        acquired_at_level: u32,
        lease_id: LeaseId,
        choices: Vec<String>,
    ) -> Self {
        Self {
            slot_path: slot_path.into(),
            owner_class_id: None,
            acquired_at_level,
            cadence: RebindCadence::EncounterTimed,
            lease_id: Some(lease_id),
            binding: DecisionBinding::BoundChain(choices),
            unbound_policy: UnboundPolicy::Required,
            distinct_from: BTreeSet::new(),
        }
    }

    pub fn with_owner_class(mut self, class_id: impl Into<String>) -> Self {
        self.owner_class_id = Some(class_id.into());
        self
    }

    pub fn with_cadence(mut self, cadence: RebindCadence) -> Self {
        self.cadence = cadence;
        self
    }

    pub fn with_distinct_from(mut self, peer: impl Into<SlotPath>) -> Self {
        self.distinct_from.insert(peer.into());
        self
    }

    pub fn with_unbound_policy(mut self, policy: UnboundPolicy) -> Self {
        self.unbound_policy = policy;
        self
    }
}

/// Active magic track descriptor supplied when evaluating [`DomainQuery::ActiveMagicTracks`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ActiveMagicTrackCandidate {
    pub track_key: String,
    pub power_source: MagicPowerSource,
    pub max_accessible_spell_level: u32,
}

impl ActiveMagicTrackCandidate {
    pub fn new(
        track_key: impl Into<String>,
        power_source: MagicPowerSource,
        max_accessible_spell_level: u32,
    ) -> Self {
        Self {
            track_key: track_key.into(),
            power_source,
            max_accessible_spell_level,
        }
    }
}

/// Evaluate [`DomainQuery::ActiveMagicTracks`] against a character's active magic tracks.
pub fn resolve_active_magic_tracks_query(
    power_filter: Option<MagicPowerSource>,
    min_spell_level: Option<u32>,
    candidates: &[ActiveMagicTrackCandidate],
) -> BTreeSet<String> {
    candidates
        .iter()
        .filter(|track| {
            let power_ok = power_filter.is_none_or(|wanted| track.power_source == wanted);
            let level_ok =
                min_spell_level.is_none_or(|min_lvl| track.max_accessible_spell_level >= min_lvl);
            power_ok && level_ok
        })
        .map(|track| track.track_key.clone())
        .collect()
}

/// Structured validation failure when checking [`DecisionRecord`]s against [`DecisionSlotSpec`]s.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum DecisionValidationError {
    MissingRequiredBinding {
        slot_path: SlotPath,
    },
    UnboundNoOpDisallowed {
        slot_path: SlotPath,
    },
    DuplicateDistinctBinding {
        slot_path: SlotPath,
        peer_slot: SlotPath,
        value: String,
    },
    MissingLeaseId {
        slot_path: SlotPath,
    },
    ValueOutsideDomain {
        slot_path: SlotPath,
        value: String,
    },
}

impl fmt::Display for DecisionValidationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingRequiredBinding { slot_path } => {
                write!(f, "decision slot '{slot_path}' requires a binding")
            }
            Self::UnboundNoOpDisallowed { slot_path } => {
                write!(f, "decision slot '{slot_path}' does not allow unbound no-op")
            }
            Self::DuplicateDistinctBinding {
                slot_path,
                peer_slot,
                value,
            } => write!(
                f,
                "decision slot '{slot_path}' duplicates value '{value}' bound on distinct peer '{peer_slot}'"
            ),
            Self::MissingLeaseId { slot_path } => write!(
                f,
                "encounter-timed decision slot '{slot_path}' requires a monotonic LeaseId"
            ),
            Self::ValueOutsideDomain { slot_path, value } => {
                write!(
                    f,
                    "binding '{value}' is outside legal domain for slot '{slot_path}'"
                )
            }
        }
    }
}

impl std::error::Error for DecisionValidationError {}

/// Validate persisted [`DecisionRecord`]s against declared [`DecisionSlotSpec`]s,
/// enforcing `AllowUnboundNoOp`, `distinct_from` peer disjointness, `EncounterTimed`
/// lease presence, and `DomainQuery::ActiveMagicTracks` / `ExplicitSet` membership.
pub fn validate_decision_records(
    slots: &BTreeMap<SlotPath, DecisionSlotSpec>,
    records: &[DecisionRecord],
    active_magic_tracks: &[ActiveMagicTrackCandidate],
) -> Result<(), Vec<DecisionValidationError>> {
    let mut by_slot: BTreeMap<&SlotPath, &DecisionRecord> = BTreeMap::new();
    for rec in records {
        by_slot.insert(&rec.slot_path, rec);
    }

    let mut errors = Vec::new();
    for (slot_path, spec) in slots {
        let policy = UnboundPolicy::from_allow_flag(spec.allow_unbound_noop);
        let Some(record) = by_slot.get(slot_path).copied() else {
            if !policy.allows_unbound_noop() {
                errors.push(DecisionValidationError::MissingRequiredBinding {
                    slot_path: slot_path.clone(),
                });
            }
            continue;
        };

        if record.binding.is_unbound_noop() {
            if !policy.allows_unbound_noop() {
                errors.push(DecisionValidationError::UnboundNoOpDisallowed {
                    slot_path: slot_path.clone(),
                });
            }
            continue;
        }

        if spec.rebind == RebindCadence::EncounterTimed && record.lease_id.is_none() {
            errors.push(DecisionValidationError::MissingLeaseId {
                slot_path: slot_path.clone(),
            });
        }

        validate_query_membership(
            slot_path,
            &spec.domain_query,
            record,
            active_magic_tracks,
            &mut errors,
        );

        let mut peers: BTreeSet<&SlotPath> = spec.distinct_from.iter().collect();
        peers.extend(record.distinct_from.iter());
        let own_values: BTreeSet<&str> = record.binding.values().into_iter().collect();
        for peer_path in peers {
            if let Some(peer_rec) = by_slot.get(peer_path) {
                for peer_val in peer_rec.binding.values() {
                    if own_values.contains(peer_val) {
                        errors.push(DecisionValidationError::DuplicateDistinctBinding {
                            slot_path: slot_path.clone(),
                            peer_slot: peer_path.clone(),
                            value: peer_val.to_string(),
                        });
                    }
                }
            }
        }
    }

    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors)
    }
}

fn validate_query_membership(
    slot_path: &SlotPath,
    query: &DomainQuery,
    record: &DecisionRecord,
    active_magic_tracks: &[ActiveMagicTrackCandidate],
    errors: &mut Vec<DecisionValidationError>,
) {
    let allowed = match query {
        DomainQuery::ExplicitSet { options } => Some(options.clone()),
        DomainQuery::ActiveMagicTracks {
            power_filter,
            min_spell_level,
        } => Some(resolve_active_magic_tracks_query(
            *power_filter,
            *min_spell_level,
            active_magic_tracks,
        )),
        DomainQuery::EntityTagQuery { .. }
        | DomainQuery::FeaturePool { .. }
        | DomainQuery::ActiveClasses { .. }
        | DomainQuery::Intersection(_)
        | DomainQuery::Union(_) => None,
    };

    if let Some(domain) = allowed {
        for value in record.binding.values() {
            if !domain.contains(value) {
                errors.push(DecisionValidationError::ValueOutsideDomain {
                    slot_path: slot_path.clone(),
                    value: value.to_string(),
                });
            }
        }
    }
}

/// Destination fed by the floored integer grant of a keyed [`FcbChoice`].
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", content = "target", rename_all = "snake_case")]
pub enum FcbChoiceTarget {
    /// Emits floored grant into a `StatDAG` channel (e.g. `vitality.hp`, `pool.ki`).
    Channel(ChannelId),
    /// Emits floored grant into a `DecisionSlot` budget (e.g. `features.rogue.talents`).
    DecisionBudget(SlotPath),
}

/// One per-level favored class bonus selection persisted on [`crate::CharacterDraft`].
///
/// Accumulated strictly per `(class_family, option_id)` key and floored
/// independently so fractional racial bonuses never cross-pool across classes.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct FcbChoice {
    pub character_level: u32,
    pub class_family: ClassFamilyId,
    pub option_id: FcbOptionId,
    pub slope: Rational,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<FcbChoiceTarget>,
}

impl FcbChoice {
    pub fn new(
        character_level: u32,
        class_family: impl Into<ClassFamilyId>,
        option_id: impl Into<FcbOptionId>,
        slope: Rational,
        target: Option<FcbChoiceTarget>,
    ) -> Self {
        Self {
            character_level,
            class_family: class_family.into(),
            option_id: option_id.into(),
            slope,
            target,
        }
    }

    /// Standard `+1 HP` favored class bonus selection.
    pub fn hit_point(character_level: u32, class_family: impl Into<ClassFamilyId>) -> Self {
        Self::new(
            character_level,
            class_family,
            FcbOptionId::new("hp"),
            Rational::ONE,
            Some(FcbChoiceTarget::Channel(ChannelId::new("vitality.hp"))),
        )
    }

    /// Standard `+1 skill point` favored class bonus selection.
    pub fn skill_point(character_level: u32, class_family: impl Into<ClassFamilyId>) -> Self {
        Self::new(
            character_level,
            class_family,
            FcbOptionId::new("skill_point"),
            Rational::ONE,
            Some(FcbChoiceTarget::Channel(ChannelId::new("skill.points"))),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rat(n: i64, d: i64) -> Rational {
        match Rational::new(n, d) {
            Ok(v) => v,
            Err(err) => panic!("invalid test rational {n}/{d}: {err}"),
        }
    }

    #[test]
    fn active_magic_tracks_query_and_distinct_from_validation() {
        let tracks = vec![
            ActiveMagicTrackCandidate::new("wizard", MagicPowerSource::Arcane, 2),
            ActiveMagicTrackCandidate::new("cleric", MagicPowerSource::Divine, 2),
            ActiveMagicTrackCandidate::new("bard", MagicPowerSource::Arcane, 1),
        ];

        let arcane_lvl2 =
            resolve_active_magic_tracks_query(Some(MagicPowerSource::Arcane), Some(2), &tracks);
        assert_eq!(arcane_lvl2, BTreeSet::from(["wizard".to_string()]));

        let all_lvl2 = resolve_active_magic_tracks_query(None, Some(2), &tracks);
        assert_eq!(
            all_lvl2,
            BTreeSet::from(["cleric".to_string(), "wizard".to_string()])
        );

        let slot_a = SlotPath::new("features.mystic_theurge.track_a");
        let slot_b = SlotPath::new("features.mystic_theurge.track_b");
        let optional_slot = SlotPath::new("features.optional_track");

        let mut slots = BTreeMap::new();
        slots.insert(
            slot_a.clone(),
            DecisionSlotSpec {
                rebind: RebindCadence::BuildPermanent,
                domain_query: DomainQuery::ActiveMagicTracks {
                    power_filter: None,
                    min_spell_level: Some(2),
                },
                distinct_from: BTreeSet::from([slot_b.clone()]),
                allow_unbound_noop: false,
                daily_choice_lock: false,
                concurrency_group: None,
            },
        );
        slots.insert(
            slot_b.clone(),
            DecisionSlotSpec {
                rebind: RebindCadence::BuildPermanent,
                domain_query: DomainQuery::ActiveMagicTracks {
                    power_filter: None,
                    min_spell_level: Some(2),
                },
                distinct_from: BTreeSet::from([slot_a.clone()]),
                allow_unbound_noop: false,
                daily_choice_lock: false,
                concurrency_group: None,
            },
        );
        slots.insert(
            optional_slot.clone(),
            DecisionSlotSpec {
                rebind: RebindCadence::BuildPermanent,
                domain_query: DomainQuery::ActiveMagicTracks {
                    power_filter: Some(MagicPowerSource::Psychic),
                    min_spell_level: Some(1),
                },
                distinct_from: BTreeSet::new(),
                allow_unbound_noop: true,
                daily_choice_lock: false,
                concurrency_group: None,
            },
        );

        // Distinct valid bindings + AllowUnboundNoOp pass cleanly.
        let valid = vec![
            DecisionRecord::permanent(slot_a.clone(), 7, "wizard"),
            DecisionRecord::permanent(slot_b.clone(), 7, "cleric"),
            DecisionRecord::unbound_noop(optional_slot.clone(), 7),
        ];
        assert!(validate_decision_records(&slots, &valid, &tracks).is_ok());

        // Duplicate binding across distinct_from peers fails deterministically.
        let dup = vec![
            DecisionRecord::permanent(slot_a.clone(), 7, "wizard"),
            DecisionRecord::permanent(slot_b.clone(), 7, "wizard"),
        ];
        let dup_errs = match validate_decision_records(&slots, &dup, &tracks) {
            Ok(()) => panic!("expected distinct_from validation error"),
            Err(errs) => errs,
        };
        assert!(dup_errs.iter().any(|e| matches!(
            e,
            DecisionValidationError::DuplicateDistinctBinding { value, .. } if value == "wizard"
        )));

        // UnboundNoOp on a Required slot fails.
        let bad_noop = vec![
            DecisionRecord::unbound_noop(slot_a, 7),
            DecisionRecord::permanent(slot_b, 7, "cleric"),
        ];
        assert!(matches!(
            validate_decision_records(&slots, &bad_noop, &tracks),
            Err(errs) if errs.iter().any(|e| matches!(e, DecisionValidationError::UnboundNoOpDisallowed { .. }))
        ));
    }

    #[test]
    fn fcb_choice_preserves_exact_fractional_slope_and_target() {
        let rogue_talent = FcbChoice::new(
            1,
            "rogue",
            "rogue_talent",
            rat(1, 6),
            Some(FcbChoiceTarget::DecisionBudget(SlotPath::new(
                "features.rogue.talents",
            ))),
        );
        assert_eq!(rogue_talent.slope, rat(1, 6));
        assert_eq!(rogue_talent.class_family.as_str(), "rogue");

        let hp = FcbChoice::hit_point(2, "fighter");
        assert_eq!(hp.slope, Rational::ONE);
        assert_eq!(
            hp.target,
            Some(FcbChoiceTarget::Channel(ChannelId::new("vitality.hp")))
        );
    }
}
