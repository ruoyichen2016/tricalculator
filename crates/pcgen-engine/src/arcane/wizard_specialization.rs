//! PHB permanent Wizard-1 generalist/specialist selection and PF1 2-slot
//! Arcane School opposition school rules.
use crate::magic::schools::{
    parse_pf1_wizard_school_choices, validate_pf1_school_selection, WizardSchoolAccess,
    WizardSchoolPolicy, PF1_WIZARD_OPPOSITION_CHOICE_KEY, PF1_WIZARD_SCHOOL_CHOICE_KEY,
};
use crate::{CharacterDraft, Engine, EngineError, EngineResult};
use pcgen_engine_core::play_queries::wizard_specialization::canonical;
pub(crate) use pcgen_engine_core::play_queries::wizard_specialization::choices;
impl Engine {
    pub fn select_wizard_specialization(
        &self,
        input: &CharacterDraft,
        school: Option<&str>,
        prohibited: &[String],
        source: &str,
        actual: bool,
    ) -> EngineResult<CharacterDraft> {
        let mut d = input.materialized().map_err(EngineError::from_legacy)?;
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
            return Err(EngineError::rule_failure(
                "Choose generalist or specialist once at actual Wizard 1 before book spells; later specialization/retraining is not granted",
            ));
        }
        if !d.advancement.iter().any(|frame| {
            frame.character_level == d.total_level()
                && frame.lanes.iter().any(|lane| {
                    lane.class_id.eq_ignore_ascii_case("Wizard") && lane.class_level == 1
                })
        }) {
            return Err(EngineError::rule_failure(
                "Wizard school choice belongs to the actual Wizard-1 frame",
            ));
        }
        let record = pcgen_core::class_play::WizardSpecialization {
            school: school.map(canonical).transpose()?,
            prohibited: prohibited
                .iter()
                .map(|name| canonical(name))
                .collect::<EngineResult<Vec<_>>>()?,
            source: source.trim().into(),
            seconds: d.class_play.scene.encounter.seconds,
        };
        d.class_play.arcane.wizard_specialization = Some(record.clone());
        choices(&d)?;
        let level = d.total_level();
        if let Some(history) = d.build_history.as_mut() {
            if history.recorded_through < level {
                return Err(EngineError::missing_evidence(
                    "Record history through Wizard 1 before selecting its schools",
                ));
            }
            let at = history.events.partition_point(|event| event.level <= level);
            history.events.insert(
                at,
                pcgen_core::build::BuildEvent {
                    level,
                    action: pcgen_core::build::Acquisition::WizardSpecialization { record },
                },
            );
            d.refresh_build_projection()
                .map_err(EngineError::from_legacy)?;
        }
        d.class_play.revision = d
            .class_play
            .revision
            .checked_add(1)
            .ok_or_else(|| EngineError::overflow("Revision overflow"))?;
        Ok(d)
    }

    /// Return the active Wizard school specialization policy based on the draft's `RuleLens`.
    pub fn wizard_school_policy(&self, draft: &CharacterDraft) -> WizardSchoolPolicy {
        if self.is_pf1_casting_rules(draft) {
            WizardSchoolPolicy::Pf1OppositionTwoSlot
        } else {
            WizardSchoolPolicy::Dnd35Prohibited
        }
    }

    /// Select a PF1 Wizard Arcane School (or Universalist when `school` is `None`)
    /// and its 2 distinct opposition schools (0 for Universalist).
    ///
    /// Unlike 3.5e, PF1 Diviners select 2 opposition schools, and Divination may
    /// itself be chosen as an opposition school.
    pub fn select_pf1_arcane_school(
        &self,
        input: &CharacterDraft,
        school: Option<&str>,
        oppositions: &[String],
    ) -> EngineResult<CharacterDraft> {
        if !self.is_pf1_casting_rules(input) {
            return Err(EngineError::rule_failure(
                "PF1 Arcane School selection requires a PF1 Core or PF1 Unchained rule lens",
            ));
        }
        if input.level_in_class("Wizard") == 0 {
            return Err(EngineError::rule_failure(
                "PF1 Arcane School selection requires at least 1 Wizard level",
            ));
        }
        let canonical_school = match school {
            None => None,
            Some(s) if s.trim().eq_ignore_ascii_case("Universalist") => None,
            Some(s) => Some(canonical(s)?),
        };
        let canonical_oppositions = oppositions
            .iter()
            .map(|name| canonical(name))
            .collect::<EngineResult<Vec<_>>>()?;
        validate_pf1_school_selection(canonical_school.as_deref(), &canonical_oppositions)?;

        let mut out = input.clone();
        out.choices.insert(
            PF1_WIZARD_SCHOOL_CHOICE_KEY.to_string(),
            canonical_school.unwrap_or_else(|| "Universalist".to_string()),
        );
        out.choices.insert(
            PF1_WIZARD_OPPOSITION_CHOICE_KEY.to_string(),
            canonical_oppositions.join(","),
        );
        out.class_play.revision = out
            .class_play
            .revision
            .checked_add(1)
            .ok_or_else(|| EngineError::overflow("Revision overflow"))?;
        Ok(out)
    }

    /// Resolve the Wizard's active `(specialty, prohibited_or_opposition_schools)` under
    /// the draft's active edition policy.
    pub fn effective_wizard_school_choices(
        &self,
        draft: &CharacterDraft,
    ) -> EngineResult<(Option<String>, Vec<String>)> {
        if self.is_pf1_casting_rules(draft) {
            if let Some(pf1) = parse_pf1_wizard_school_choices(draft)? {
                return Ok(pf1);
            }
        }
        choices(draft)
    }

    /// Evaluate how a Wizard's edition-specific school policy governs preparing,
    /// casting, and identifying spells of `spell_school`.
    pub fn evaluate_wizard_school_access(
        &self,
        draft: &CharacterDraft,
        spell_school: &str,
    ) -> EngineResult<WizardSchoolAccess> {
        let policy = self.wizard_school_policy(draft);
        if spell_school.trim().eq_ignore_ascii_case("Universal") {
            return Ok(WizardSchoolAccess {
                policy,
                school: "Universal".to_string(),
                is_specialty: false,
                is_prohibited_or_opposition: false,
                allowed: true,
                preparation_slot_cost: 1,
                allowed_in_school_bonus_slot: false,
                spellcraft_modifier: 0,
            });
        }
        let canonical_school = canonical(spell_school)?;
        if draft.level_in_class("Wizard") == 0 {
            return Ok(WizardSchoolAccess {
                policy,
                school: canonical_school,
                is_specialty: false,
                is_prohibited_or_opposition: false,
                allowed: true,
                preparation_slot_cost: 1,
                allowed_in_school_bonus_slot: false,
                spellcraft_modifier: 0,
            });
        }
        let (specialty, restricted) = self.effective_wizard_school_choices(draft)?;
        let is_specialty = specialty
            .as_deref()
            .is_some_and(|s| s.eq_ignore_ascii_case(&canonical_school));
        let is_restricted = restricted
            .iter()
            .any(|s| s.eq_ignore_ascii_case(&canonical_school));

        match policy {
            WizardSchoolPolicy::Dnd35Prohibited => Ok(WizardSchoolAccess {
                policy,
                school: canonical_school,
                is_specialty,
                is_prohibited_or_opposition: is_restricted,
                allowed: !is_restricted,
                preparation_slot_cost: if is_restricted { 0 } else { 1 },
                allowed_in_school_bonus_slot: is_specialty,
                spellcraft_modifier: if is_specialty {
                    2
                } else if is_restricted {
                    -5
                } else {
                    0
                },
            }),
            WizardSchoolPolicy::Pf1OppositionTwoSlot => Ok(WizardSchoolAccess {
                policy,
                school: canonical_school,
                is_specialty,
                is_prohibited_or_opposition: is_restricted,
                allowed: true,
                preparation_slot_cost: if is_restricted { 2 } else { 1 },
                allowed_in_school_bonus_slot: is_specialty,
                spellcraft_modifier: if is_specialty {
                    2
                } else if is_restricted {
                    -4
                } else {
                    0
                },
            }),
        }
    }

    /// Return the number of spell slots a Wizard must spend to prepare a spell of `spell_school`
    /// (`1` normally, `2` for a PF1 opposition school; returns an error if 3.5e prohibits it).
    pub fn wizard_preparation_slot_cost(
        &self,
        draft: &CharacterDraft,
        spell_school: &str,
    ) -> EngineResult<u32> {
        let access = self.evaluate_wizard_school_access(draft, spell_school)?;
        if !access.allowed {
            return Err(EngineError::rule_failure(format!(
                "Wizard prohibited school '{}' cannot be prepared or cast under 3.5e rules",
                access.school
            )));
        }
        Ok(access.preparation_slot_cost)
    }
}

impl Engine {
    pub(crate) fn spellcraft_school_adjustment(
        &self,
        d: &CharacterDraft,
        spell: &str,
        legacy: i32,
        included: bool,
    ) -> EngineResult<i32> {
        crate::magic_domain::require_specialist_check_modifier(d, legacy)
            .map_err(EngineError::from_legacy)?;
        let modifier = if d.level_in_class("Wizard") > 0
            && (d.class_play.arcane.wizard_specialization.is_some()
                || (self.is_pf1_casting_rules(d)
                    && d.choices.contains_key(PF1_WIZARD_SCHOOL_CHOICE_KEY)))
        {
            let definition = self
                .pack()
                .spells
                .values()
                .find(|definition| {
                    definition.name.eq_ignore_ascii_case(spell)
                        || definition.id.eq_ignore_ascii_case(spell)
                })
                .ok_or_else(|| {
                    EngineError::rule_data(
                        "Native spell school unavailable for specialist Spellcraft",
                    )
                })?;
            let access = self.evaluate_wizard_school_access(d, &definition.school)?;
            let native = access.spellcraft_modifier;
            if legacy != 0 && legacy != native {
                return Err(EngineError::rule_failure(
                    "The supplied specialist modifier contradicts the permanent native Wizard school choice",
                ));
            }
            native
        } else {
            legacy
        };
        Ok(if included { 0 } else { modifier })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pcgen_core::advancement::{AdvancementFrame, AdvancementLane};
    use pcgen_core::rule_lens::HorizonLens;
    use pcgen_core::CompiledRulePack;

    fn wizard_draft_with_lens(lens: HorizonLens) -> CharacterDraft {
        let mut draft = CharacterDraft {
            horizon_lens: Some(lens),
            ..Default::default()
        };
        draft.advancement.push(AdvancementFrame::new(
            1,
            vec![AdvancementLane::primary("Wizard", 1, 4, 0)],
        ));
        draft
    }

    #[test]
    fn pf1_opposition_schools_allow_casting_at_two_slots_and_allow_divination_opposition() {
        let engine = Engine::new(CompiledRulePack::default());
        let base = wizard_draft_with_lens(HorizonLens::pf1_core());
        assert_eq!(
            engine.wizard_school_policy(&base),
            WizardSchoolPolicy::Pf1OppositionTwoSlot
        );

        // PF1 Diviner must pick 2 opposition schools (unlike 3.5e's 1).
        assert!(engine
            .select_pf1_arcane_school(&base, Some("Divination"), &["Necromancy".to_string()])
            .is_err());

        // PF1 Evoker may choose Divination + Necromancy as its 2 opposition schools!
        let evoker = match engine.select_pf1_arcane_school(
            &base,
            Some("Evocation"),
            &["Divination".to_string(), "Necromancy".to_string()],
        ) {
            Ok(d) => d,
            Err(err) => panic!("PF1 Evoker selection failed: {err}"),
        };

        let evo = match engine.evaluate_wizard_school_access(&evoker, "Evocation") {
            Ok(a) => a,
            Err(err) => panic!("Evocation access failed: {err}"),
        };
        assert!(evo.allowed && evo.is_specialty && evo.allowed_in_school_bonus_slot);
        assert_eq!(evo.preparation_slot_cost, 1);
        assert_eq!(evo.spellcraft_modifier, 2);

        let div = match engine.evaluate_wizard_school_access(&evoker, "Divination") {
            Ok(a) => a,
            Err(err) => panic!("Divination opposition access failed: {err}"),
        };
        assert!(div.allowed);
        assert!(div.is_prohibited_or_opposition);
        assert!(!div.allowed_in_school_bonus_slot);
        assert_eq!(div.preparation_slot_cost, 2);
        assert_eq!(div.spellcraft_modifier, -4);
        assert_eq!(
            engine.wizard_preparation_slot_cost(&evoker, "Necromancy"),
            Ok(2)
        );
        assert_eq!(
            engine.wizard_preparation_slot_cost(&evoker, "Conjuration"),
            Ok(1)
        );

        // PF1 Universalist takes 0 opposition schools.
        let univ = match engine.select_pf1_arcane_school(&base, None, &[]) {
            Ok(d) => d,
            Err(err) => panic!("PF1 Universalist failed: {err}"),
        };
        assert_eq!(
            engine.wizard_preparation_slot_cost(&univ, "Necromancy"),
            Ok(1)
        );
    }

    #[test]
    fn dnd35_prohibited_schools_hard_block_casting_and_apply_minus_five_spellcraft() {
        let engine = Engine::new(CompiledRulePack::default());
        let base = wizard_draft_with_lens(HorizonLens::dnd35());
        assert_eq!(
            engine.wizard_school_policy(&base),
            WizardSchoolPolicy::Dnd35Prohibited
        );
        assert!(engine
            .select_pf1_arcane_school(
                &base,
                Some("Evocation"),
                &["Enchantment".to_string(), "Necromancy".to_string()],
            )
            .is_err());

        let spec = match engine.select_wizard_specialization(
            &base,
            Some("Evocation"),
            &["Enchantment".to_string(), "Necromancy".to_string()],
            "PHB p.57",
            true,
        ) {
            Ok(d) => d,
            Err(err) => panic!("3.5e specialization failed: {err}"),
        };

        let necro = match engine.evaluate_wizard_school_access(&spec, "Necromancy") {
            Ok(a) => a,
            Err(err) => panic!("3.5e access eval failed: {err}"),
        };
        assert!(!necro.allowed);
        assert!(necro.is_prohibited_or_opposition);
        assert_eq!(necro.preparation_slot_cost, 0);
        assert_eq!(necro.spellcraft_modifier, -5);
        assert!(engine
            .wizard_preparation_slot_cost(&spec, "Necromancy")
            .is_err());
    }
}
