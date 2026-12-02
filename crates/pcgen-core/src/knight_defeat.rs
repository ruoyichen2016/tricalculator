//! PHB II pp.25-26: actual HP defeat attributed to its original opponent.
use serde::{Deserialize, Serialize};
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct KnightDefeat {
    #[serde(default)]
    pub original_target: Option<String>,
    pub attacker: String,
    pub before: i64,
    pub after: i64,
    pub seconds: u64,
    pub lost_uses: u32,
    pub gained_use: bool,
    pub source: String,
}
