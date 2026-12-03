//! Case adapters contain inputs and claims; qualification and execution use shared engines.
use crate::Engine;
use serde::Serialize;
use std::sync::OnceLock;

pub fn joker_case() -> Result<&'static crate::joker::JokerCase, String> {
    static CASE: OnceLock<Result<crate::joker::JokerCase, String>> = OnceLock::new();
    CASE.get_or_init(|| {
        serde_json::from_str(include_str!("../../../data/cases/joker.json"))
            .map_err(|e| e.to_string())
    })
    .as_ref()
    .map_err(Clone::clone)
}

pub fn shadow_pounce_case() -> Result<&'static crate::martial_case::MartialCase, String> {
    static CASE: OnceLock<Result<crate::martial_case::MartialCase, String>> = OnceLock::new();
    CASE.get_or_init(|| {
        serde_json::from_str(include_str!("../../../data/cases/shadow-pounce.json"))
            .map_err(|e| e.to_string())
    })
    .as_ref()
    .map_err(Clone::clone)
}

pub fn warforged_umbral_case() -> Result<&'static crate::incarnum_case::IncarnumCase, String> {
    static CASE: OnceLock<Result<crate::incarnum_case::IncarnumCase, String>> = OnceLock::new();
    CASE.get_or_init(|| {
        serde_json::from_str(include_str!("../../../data/cases/warforged-umbral.json"))
            .map_err(|e| e.to_string())
    })
    .as_ref()
    .map_err(Clone::clone)
}

#[derive(Debug, Serialize)]
pub struct CaseSummary {
    pub id: String,
    pub title: String,
    pub acquisition: crate::build::BuildAudit,
    pub claims: Vec<(String, String)>,
    pub assumptions: Vec<String>,
    pub probe_path: String,
}
impl Engine {
    pub fn case_summary(&self, id: &str) -> Result<CaseSummary, String> {
        let (title, acquisition, claims, assumptions, probe_path) = match id {
            "joker" => {
                let c = joker_case()?;
                let r = self.audit_joker_case(c);
                (c.name.clone(),r.acquisition,vec![("18th-level Favored Soul spellcasting".into(),format!("Rejected. {} arcane-only advancements rejected; remaining contributions are diagnostic, not a legal build.",r.milestones.last().map(|m|m.rejected_advancements.len()).unwrap_or(0))),("Share all buffs".into(),"Rejected. Spellguard requires defensive personal arcane spells; Deity's Favor does not change spell type.".into())],r.limits,"/joker")
            }
            "shadow-pounce" => {
                let c = shadow_pounce_case()?;
                let r = self.audit_martial_case(c);
                (c.name.clone(),r.acquisition,vec![("Unlimited free Divine Impetus".into(),"Requires an explicit counterfactual action ruling; strict replay rejects the free-action loop.".into()),("Counterfactual full attacks".into(),format!("{} full attacks, {} main-hand and {} off-hand attacks, only under the separate probe assumptions.",r.resource_probe.full_attacks,r.resource_probe.main_attacks,r.resource_probe.off_attacks))],r.unresolved,"/martial")
            }
            "warforged-umbral" => {
                let c = warforged_umbral_case()?;
                let r = self.audit_incarnum_case(c);
                let last = r.milestones.last().ok_or("Missing milestones")?;
                (c.name.clone(),r.acquisition,vec![("BAB 16".into(),format!("Actual standard multiclass BAB: {}",last.bab)),("16 essentia".into(),format!("Separate repair probe: {} essentia. Repeated Bonus Essentia does not grant a second benefit.",last.essentia))],r.assumptions,"/incarnum")
            }
            other if crate::minmax_cases::MinMaxBuildCase::all_cached()?.contains_key(other) => {
                let r = self.audit_minmax_case(other)?;
                (r.title, r.acquisition, r.claims, r.assumptions, "/build")
            }
            _ => return Err("Unknown case".into()),
        };
        Ok(CaseSummary {
            id: id.into(),
            title,
            acquisition,
            claims,
            assumptions,
            probe_path: probe_path.into(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_case_accessors_return_stable_static_references() {
        let joker_a = joker_case().expect("joker case should parse");
        let joker_b = joker_case().expect("joker case should be cached");
        assert!(std::ptr::eq(joker_a, joker_b));
        assert!(!joker_a.name.is_empty());

        let martial_a = shadow_pounce_case().expect("shadow-pounce case should parse");
        let martial_b = shadow_pounce_case().expect("shadow-pounce case should be cached");
        assert!(std::ptr::eq(martial_a, martial_b));
        assert!(!martial_a.name.is_empty());

        let incarnum_a = warforged_umbral_case().expect("warforged-umbral case should parse");
        let incarnum_b = warforged_umbral_case().expect("warforged-umbral case should be cached");
        assert!(std::ptr::eq(incarnum_a, incarnum_b));
        assert!(!incarnum_a.name.is_empty());
    }
}
