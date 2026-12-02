//! Recorded age transitions; base scores must exclude these adjustments.
use serde::{Deserialize, Serialize};
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AgeStage {
    #[default]
    Adult,
    Middle,
    Old,
    Venerable,
}
impl AgeStage {
    pub fn mental_bonus(self) -> i32 {
        match self {
            Self::Adult => 0,
            Self::Middle => 1,
            Self::Old => 2,
            Self::Venerable => 3,
        }
    }
    pub fn physical_penalty(self) -> i32 {
        match self {
            Self::Adult => 0,
            Self::Middle => 1,
            Self::Old => 3,
            Self::Venerable => 6,
        }
    }
}
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AgingState {
    pub stage: AgeStage,
    /// Frozen penalties actually incurred, including those before Timeless Body.
    pub physical_penalty: i32,
    pub mental_bonus: i32,
}
