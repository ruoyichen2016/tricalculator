//! PHB permanent Wizard-1 generalist/specialist selection.
use crate::{CharacterDraft, Engine};
const SCHOOLS: [&str; 8] = [
    "Abjuration",
    "Conjuration",
    "Divination",
    "Enchantment",
    "Evocation",
    "Illusion",
    "Necromancy",
    "Transmutation",
];
fn canonical(name: &str) -> Result<String, String> {
    SCHOOLS
        .iter()
        .find(|school| school.eq_ignore_ascii_case(name.trim()))
        .map(|school| school.to_string())
        .ok_or("Choose one of the eight actual schools; Universal is not a specialty".into())
}
pub(crate) fn choices(d: &CharacterDraft) -> Result<(Option<String>, Vec<String>), String> {
    let Some(record) = &d.class_play.arcane.wizard_specialization else {
        return Ok((None, Vec::new()));
    };
    if record.source.trim().is_empty() || record.source.len() > 1000 {
        return Err("Wizard school selection requires its actual bounded source".into());
    }
    let school = record.school.as_deref().map(canonical).transpose()?;
    let prohibited = record
        .prohibited
        .iter()
        .map(|school| canonical(school))
        .collect::<Result<Vec<_>, _>>()?;
    let unique = prohibited.iter().collect::<std::collections::BTreeSet<_>>();
    let required = match school.as_deref() {
        None => 0,
        Some("Divination") => 1,
        Some(_) => 2,
    };
    if prohibited.len() != required
        || unique.len() != required
        || prohibited
            .iter()
            .any(|ban| ban == "Divination" || Some(ban) == school.as_ref())
    {
        return Err("A generalist bans no school; a Diviner bans one, other specialists two distinct schools, excluding Divination and their specialty".into());
    }
    Ok((school, prohibited))
}
impl Engine {
    pub fn select_wizard_specialization(
        &self,
        input: &CharacterDraft,
        school: Option<&str>,
        prohibited: &[String],
        source: &str,
        actual: bool,
    ) -> Result<CharacterDraft, String> {
        let mut d = input.materialized()?;
        d.build_history = input.build_history.clone();
        if !actual
            || d.level_in_class("Wizard") != 1
            || d.class_play.arcane.wizard_specialization.is_some()
            || d.class_play.arcane.wizard_initial_book.is_some()
            || d.spells.iter().any(|spell| {
                spell
                    .class_id
                    .as_deref()
                    .is_some_and(|class| class.eq_ignore_ascii_case("Wizard"))
            })
            || source.trim().is_empty()
            || source.len() > 1000
        {
            return Err("Choose generalist or specialist once at actual Wizard 1 before book spells; later specialization/retraining is not granted".into());
        }
        if !d.advancement.iter().any(|frame| {
            frame.character_level == d.total_level()
                && frame.lanes.iter().any(|lane| {
                    lane.class_id.eq_ignore_ascii_case("Wizard") && lane.class_level == 1
                })
        }) {
            return Err("Wizard school choice belongs to the actual Wizard-1 frame".into());
        }
        let record = pcgen_core::class_play::WizardSpecialization {
            school: school.map(canonical).transpose()?,
            prohibited: prohibited
                .iter()
                .map(|name| canonical(name))
                .collect::<Result<Vec<_>, _>>()?,
            source: source.trim().into(),
            seconds: d.class_play.scene.encounter.seconds,
        };
        d.class_play.arcane.wizard_specialization = Some(record.clone());
        choices(&d)?;
        let level = d.total_level();
        if let Some(history) = d.build_history.as_mut() {
            if history.recorded_through < level {
                return Err("Record history through Wizard 1 before selecting its schools".into());
            }
            let at = history.events.partition_point(|event| event.level <= level);
            history.events.insert(
                at,
                pcgen_core::build::BuildEvent {
                    level,
                    action: pcgen_core::build::Acquisition::WizardSpecialization { record },
                },
            );
            d.refresh_build_projection()?;
        }
        d.class_play.revision = d
            .class_play
            .revision
            .checked_add(1)
            .ok_or("Revision overflow")?;
        Ok(d)
    }
}

impl Engine {
    pub(crate) fn spellcraft_school_adjustment(
        &self,
        d: &CharacterDraft,
        spell: &str,
        legacy: i32,
        included: bool,
    ) -> Result<i32, String> {
        crate::magic_domain::require_specialist_check_modifier(d, legacy)?;
        let modifier = if d.level_in_class("Wizard") > 0
            && d.class_play.arcane.wizard_specialization.is_some()
        {
            let (specialty, bans) = choices(d)?;
            let definition = self
                .pack()
                .spells
                .values()
                .find(|definition| {
                    definition.name.eq_ignore_ascii_case(spell)
                        || definition.id.eq_ignore_ascii_case(spell)
                })
                .ok_or("Native spell school unavailable for specialist Spellcraft")?;
            let native = if specialty
                .as_deref()
                .is_some_and(|school| school.eq_ignore_ascii_case(&definition.school))
            {
                2
            } else if bans
                .iter()
                .any(|school| school.eq_ignore_ascii_case(&definition.school))
            {
                -5
            } else {
                0
            };
            if legacy != 0 && legacy != native {
                return Err("The supplied specialist modifier contradicts the permanent native Wizard school choice".into());
            }
            native
        } else {
            legacy
        };
        Ok(if included { 0 } else { modifier })
    }
}
