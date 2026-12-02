//! One declared actual Concentration attempt, separate from focused +2.
use serde::{Deserialize, Serialize};
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReposeDeclaration {
    pub seconds: u64,
    pub turn: u64,
    pub source: String,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReposeSource {
    pub class_id: String,
    pub acquisition_source: String,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ReposeUse {
    pub declaration: ReposeDeclaration,
    pub check: String,
    pub seconds: u64,
    pub bonus: i32,
    pub sources: Vec<ReposeSource>,
}
