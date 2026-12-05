//! Core identifiers, action economy costs, rebind cadences, parameter schemas,
//! decision slot specs, and top-level [`MechanismSpec`] definitions.

use super::atoms::MechanismAtom;
use crate::coords::AuraSourceKey;
use serde::{Deserialize, Serialize};
use std::borrow::Borrow;
use std::fmt;

macro_rules! define_mechanism_id {
    (
        $(#[$meta:meta])*
        $name:ident
    ) => {
        $(#[$meta])*
        #[derive(
            Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
        )]
        #[serde(transparent)]
        pub struct $name(String);

        impl $name {
            pub fn new(id: impl Into<String>) -> Self {
                Self(id.into())
            }

            pub fn as_str(&self) -> &str {
                self.0.as_str()
            }

            pub fn into_inner(self) -> String {
                self.0
            }

            pub fn is_empty(&self) -> bool {
                self.0.is_empty()
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(self.as_str())
            }
        }

        impl AsRef<str> for $name {
            fn as_ref(&self) -> &str {
                self.as_str()
            }
        }

        impl Borrow<str> for $name {
            fn borrow(&self) -> &str {
                self.as_str()
            }
        }

        impl From<String> for $name {
            fn from(value: String) -> Self {
                Self(value)
            }
        }

        impl From<&str> for $name {
            fn from(value: &str) -> Self {
                Self(value.to_string())
            }
        }
    };
}

define_mechanism_id!(
    /// Stable identifier for a compiled mechanism specification.
    MechanismId
);

define_mechanism_id!(
    /// Stable identifier for an encounter participant (character, ally, enemy, companion).
    ActorId
);

define_mechanism_id!(
    /// Stable identifier for a weighted concurrency group (e.g. `"bardic_performance"`,
    /// `"inquisitor_judgment"`, `"martial_flexibility"`, `"combat_stance"`).
    ConcurrencyGroupId
);

define_mechanism_id!(
    /// Stable identifier for a bounded resource pool (e.g. `"lay_on_hands"`, `"rage_rounds"`,
    /// `"martial_flexibility"`, `"panache"`).
    PoolId
);

define_mechanism_id!(
    /// Stable identifier for a named tabletop condition (e.g. `"fatigued"`, `"shaken"`,
    /// `"prone"`, `"sickened"`, `"confused"`).
    ConditionId
);

define_mechanism_id!(
    /// Open extension hook tag subscribed to by [`super::atoms::RiderHookSpec`] atoms
    /// (e.g. `"lay_on_hands"`, `"channel_energy"`, `"smite_evil"`).
    HookTag
);

/// Action economy cost required to invoke or maintain a mechanism.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum ActionEconomyCost {
    Free,
    Immediate,
    Swift,
    Move,
    #[default]
    Standard,
    FullRound,
    NonAction,
}

impl ActionEconomyCost {
    /// Human-readable tabletop label for UI badges and summaries.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Free => "Free action",
            Self::Immediate => "Immediate action",
            Self::Swift => "Swift action",
            Self::Move => "Move action",
            Self::Standard => "Standard action",
            Self::FullRound => "Full-round action",
            Self::NonAction => "Non-action",
        }
    }
}

/// 3-tier rebind cadence governing when a decision slot or dynamic binding can change.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum RebindCadence {
    /// Fixed at character build/advancement time (e.g. feats, domains, bloodlines).
    #[default]
    BuildPermanent,
    /// Rebound after daily rest/preparation (e.g. Shaman *Wandering Spirit* / *Wandering Hex*).
    DailyRest,
    /// Dynamically leased during an encounter with a monotonic [`crate::coords::LeaseId`]
    /// (e.g. Brawler *Martial Flexibility*, *Paragon Surge*).
    EncounterTimed,
}

impl RebindCadence {
    /// Human-readable label for generic decision forms.
    pub const fn label(self) -> &'static str {
        match self {
            Self::BuildPermanent => "Build permanent",
            Self::DailyRest => "Daily rest",
            Self::EncounterTimed => "Encounter timed",
        }
    }
}

/// Recipient consent stance toward an external projected aura (e.g. Skald *Inspired Rage*).
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum AuraConsent {
    /// Accept the projector's aura modifiers and shared rage powers.
    AcceptExternal,
    /// Accept the aura trigger while substituting the recipient's own Rage statistics.
    UseOwnRageStats,
    /// Decline the external aura entirely.
    #[default]
    Decline,
}

impl AuraConsent {
    /// Stable wire token for HTML form values and serialization.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::AcceptExternal => "accept_external",
            Self::UseOwnRageStats => "use_own_rage_stats",
            Self::Decline => "decline",
        }
    }

    /// Parse a wire token back into an [`AuraConsent`].
    pub fn parse_str(value: &str) -> Option<Self> {
        match value.trim() {
            "accept_external" => Some(Self::AcceptExternal),
            "use_own_rage_stats" => Some(Self::UseOwnRageStats),
            "decline" => Some(Self::Decline),
            _ => None,
        }
    }

    /// Human-readable label for zero-JS form selectors.
    pub const fn label(self) -> &'static str {
        match self {
            Self::AcceptExternal => "Accept external aura",
            Self::UseOwnRageStats => "Use own Rage stats",
            Self::Decline => "Decline aura",
        }
    }
}

/// Selectable choice entry for [`ParamSpec::Select`] and [`DecisionSlotSpec`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ChoiceItem {
    pub value: String,
    pub label: String,
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub prerequisites: Vec<String>,
}

impl ChoiceItem {
    pub fn new(value: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            value: value.into(),
            label: label.into(),
            summary: String::new(),
            prerequisites: Vec::new(),
        }
    }

    pub fn with_summary(mut self, summary: impl Into<String>) -> Self {
        self.summary = summary.into();
        self
    }

    pub fn with_prerequisites(mut self, prerequisites: Vec<String>) -> Self {
        self.prerequisites = prerequisites;
        self
    }
}

/// Declarative invocation parameter specification used to derive generic zero-JS forms.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ParamSpec {
    /// Target actor selector (e.g. Paladin *Smite Evil*, Witch Hex, *Lay on Hands*).
    TargetActor {
        name: String,
        label: String,
        required: bool,
        allow_self: bool,
    },
    /// Explicit eviction selector emitted when a concurrency group has `cap >= 2`
    /// (e.g. Second/Third Judgment, Stance Mastery, Brawler *Martial Flexibility*).
    EvictFromGroup {
        name: String,
        label: String,
        group: ConcurrencyGroupId,
        required_weight: u32,
    },
    /// Per-recipient consent selector for an external aura (e.g. Skald *Inspired Rage*).
    AuraConsent {
        name: String,
        label: String,
        source_key: AuraSourceKey,
        allow_own_rage_stats: bool,
    },
    /// Sequential dynamic choice chain (e.g. Brawler *Martial Flexibility* `[choice_0, choice_1, choice_2]`
    /// or *Paragon Surge* daily-locked choice).
    FlexChoiceChain {
        name: String,
        label: String,
        catalog_key: String,
        max_choices: u32,
        daily_lock_key: Option<String>,
    },
    /// Bounded integer parameter (e.g. 3.5e point-pool Lay on Hands HP to spend).
    Integer {
        name: String,
        label: String,
        min: i32,
        max: i32,
        default_value: i32,
    },
    /// Boolean option toggle (e.g. Empower, Maximize, Selective Channel).
    Boolean {
        name: String,
        label: String,
        default_checked: bool,
    },
    /// Static enum / choice selector.
    Select {
        name: String,
        label: String,
        options: Vec<ChoiceItem>,
        required: bool,
    },
}

/// Generic decision slot descriptor rendered by zero-JS build and rest forms.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct DecisionSlotSpec {
    pub slot_id: String,
    pub label: String,
    #[serde(default)]
    pub prompt: String,
    pub cadence: RebindCadence,
    pub count: u32,
    /// Other slot IDs whose chosen values must remain disjoint from this slot's selections.
    #[serde(default)]
    pub distinct_from: Vec<String>,
    /// When `true`, leaving this slot unbound is legal (no-op binding).
    #[serde(default)]
    pub allow_unbound_no_op: bool,
    #[serde(default)]
    pub options: Vec<ChoiceItem>,
}

impl DecisionSlotSpec {
    pub fn new(
        slot_id: impl Into<String>,
        label: impl Into<String>,
        cadence: RebindCadence,
        count: u32,
    ) -> Self {
        Self {
            slot_id: slot_id.into(),
            label: label.into(),
            prompt: String::new(),
            cadence,
            count,
            distinct_from: Vec::new(),
            allow_unbound_no_op: false,
            options: Vec::new(),
        }
    }
}

/// Complete declarative mechanism built strictly by composing the 9-atom [`MechanismAtom`] basis.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct MechanismSpec {
    pub id: MechanismId,
    pub name: String,
    #[serde(default)]
    pub description: String,
    pub action_cost: ActionEconomyCost,
    /// Open hook tags emitted when this mechanism is invoked so independent riders subscribe cleanly.
    #[serde(default)]
    pub emits_invoke_hooks: Vec<HookTag>,
    /// Required feature tags the actor must possess for this mechanism to be available.
    #[serde(default)]
    pub required_features: Vec<String>,
    /// Declarative parameter specs driving generic form generation.
    #[serde(default)]
    pub params: Vec<ParamSpec>,
    /// Composed 9-atom IR instructions.
    #[serde(default)]
    pub atoms: Vec<MechanismAtom>,
}

impl MechanismSpec {
    pub fn new(
        id: impl Into<MechanismId>,
        name: impl Into<String>,
        action_cost: ActionEconomyCost,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            description: String::new(),
            action_cost,
            emits_invoke_hooks: Vec::new(),
            required_features: Vec::new(),
            params: Vec::new(),
            atoms: Vec::new(),
        }
    }
}
