//! Consolidated integration tests for all 25 PCGen PRE* predicate forms.
//!
//! Submodules are located in `predicates/*.rs`. Grouping these into a single
//! test binary eliminates 24 separate cargo link and debuginfo phases.

mod preability_forms;
mod prealign_forms;
mod precampaign_forms;
mod precharactertype_forms;
mod precheck_forms;
mod preclass_forms;
mod preclasslevelmax_forms;
mod precskill;
mod predr_forms;
mod preequip_forms;
mod prefact_forms;
mod preitem_forms;
mod prelegs_forms;
mod prerace_forms;
mod prereach_forms;
mod presa_forms;
mod preskill_forms;
mod preskilltot_forms;
mod prespellcast_forms;
mod prespelldescriptor_forms;
mod prespellschool_forms;
mod prespellschoolsub_forms;
mod prespelltype_forms;
mod preuatt_forms;
mod prevar_forms;
