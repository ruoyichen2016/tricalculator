//! SRD core domain caster-level benefits apply to the actual spell.
use crate::{CharacterDraft, Engine};
impl Engine {
    pub fn domain_spell_caster_level_bonus(
        &self,
        d: &CharacterDraft,
        school: &str,
        subschool: Option<&str>,
        descriptors: &[String],
    ) -> i32 {
        let mut domains = std::collections::BTreeSet::new();
        for domain in &d.domains {
            if crate::cleric_faith::domain_available(&self.pack, d, domain) {
                domains.insert(domain.to_ascii_lowercase());
            }
        }
        for lane in d
            .advancement
            .iter()
            .flat_map(|frame| frame.lanes.iter())
            .filter(|lane| {
                !lane.class_id.eq_ignore_ascii_case("Cleric") || crate::cleric_faith::active(d)
            })
        {
            domains.extend(lane.domains.iter().map(|name| name.to_ascii_lowercase()));
        }
        for level in crate::engine::effective_class_levels(&self.pack, d)
            .iter()
            .filter(|level| {
                !level.class_id.eq_ignore_ascii_case("Cleric") || crate::cleric_faith::active(d)
            })
        {
            if let Some(magic) = crate::magic::class_magic(&self.pack, &level.class_id)
                .filter(|m| m.descriptor_bonuses.is_empty())
            {
                domains.extend(
                    magic
                        .domains
                        .iter()
                        .filter(|grant| level.level >= grant.level)
                        .map(|grant| grant.domain.to_ascii_lowercase()),
                );
            }
        }
        let has = |name: &str| {
            domains.iter().any(|id| {
                id.eq_ignore_ascii_case(name)
                    || self
                        .pack
                        .domains
                        .iter()
                        .find(|(key, _)| key.eq_ignore_ascii_case(id))
                        .is_some_and(|(_, domain)| domain.name.eq_ignore_ascii_case(name))
            })
        };
        let descriptor = |names: &[&str]| {
            descriptors
                .iter()
                .any(|actual| names.iter().any(|name| actual.eq_ignore_ascii_case(name)))
        };
        let mut bonus = 0;
        for (domain, names) in [
            ("Good", &["Good"][..]),
            ("Evil", &["Evil"][..]),
            ("Law", &["Law", "Lawful"][..]),
            ("Chaos", &["Chaos", "Chaotic"][..]),
        ] {
            if has(domain) && descriptor(names) {
                bonus += 1;
            }
        }
        if has("Healing")
            && subschool.is_some_and(|subschool| subschool.eq_ignore_ascii_case("Healing"))
        {
            bonus += 1;
        }
        if has("Knowledge") && school.eq_ignore_ascii_case("Divination") {
            bonus += 1;
        }
        bonus
    }
}
