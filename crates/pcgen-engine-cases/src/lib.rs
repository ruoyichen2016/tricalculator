//! Canonical CharOp / MinMax and forum stress-case fixtures and audit adapters.
//!
//! Separated from `pcgen-engine` so benchmark/regression case fixtures and forum
//! build audits stay out of the core encounter engine's production dependency graph.

pub mod cases;
pub mod incarnum_case;
pub mod joker;
pub mod martial_case;
pub mod minmax_cases;
pub mod pf1_golden_builds;

use pcgen_engine::{Engine, EngineResult};

/// Extension methods adding case-audit and summary entrypoints to [`pcgen_engine::Engine`].
pub trait EngineCasesExt {
    fn case_summary(&self, id: &str) -> EngineResult<cases::CaseSummary>;
    fn audit_joker_case(&self, case: &joker::JokerCase) -> joker::JokerReport;
    fn audit_martial_case(&self, c: &martial_case::MartialCase) -> martial_case::MartialCaseReport;
    fn audit_incarnum_case(
        &self,
        c: &incarnum_case::IncarnumCase,
    ) -> incarnum_case::IncarnumCaseReport;
    fn audit_minmax_case(&self, id: &str) -> EngineResult<minmax_cases::MinMaxCaseReport>;
    fn audit_minmax_case_with(
        &self,
        case: &minmax_cases::MinMaxBuildCase,
        expectations: &minmax_cases::MinMaxCaseExpectations,
    ) -> minmax_cases::MinMaxCaseReport;
    fn audit_pf1_golden_build(
        &self,
        id: &str,
    ) -> EngineResult<pf1_golden_builds::Pf1GoldenBuildReport>;
    fn audit_pf1_golden_build_with(
        &self,
        case: &pf1_golden_builds::Pf1GoldenBuildCase,
    ) -> pf1_golden_builds::Pf1GoldenBuildReport;
}

impl EngineCasesExt for Engine {
    fn case_summary(&self, id: &str) -> EngineResult<cases::CaseSummary> {
        cases::case_summary(self, id)
    }

    fn audit_joker_case(&self, case: &joker::JokerCase) -> joker::JokerReport {
        joker::audit_joker_case(self, case)
    }

    fn audit_martial_case(&self, c: &martial_case::MartialCase) -> martial_case::MartialCaseReport {
        martial_case::audit_martial_case(self, c)
    }

    fn audit_incarnum_case(
        &self,
        c: &incarnum_case::IncarnumCase,
    ) -> incarnum_case::IncarnumCaseReport {
        incarnum_case::audit_incarnum_case(self, c)
    }

    fn audit_minmax_case(&self, id: &str) -> EngineResult<minmax_cases::MinMaxCaseReport> {
        minmax_cases::audit_minmax_case(self, id)
    }

    fn audit_minmax_case_with(
        &self,
        case: &minmax_cases::MinMaxBuildCase,
        expectations: &minmax_cases::MinMaxCaseExpectations,
    ) -> minmax_cases::MinMaxCaseReport {
        minmax_cases::audit_minmax_case_with(self, case, expectations)
    }

    fn audit_pf1_golden_build(
        &self,
        id: &str,
    ) -> EngineResult<pf1_golden_builds::Pf1GoldenBuildReport> {
        pf1_golden_builds::audit_pf1_golden_build(self, id)
    }

    fn audit_pf1_golden_build_with(
        &self,
        case: &pf1_golden_builds::Pf1GoldenBuildCase,
    ) -> pf1_golden_builds::Pf1GoldenBuildReport {
        pf1_golden_builds::audit_pf1_golden_build_with(self, case)
    }
}
