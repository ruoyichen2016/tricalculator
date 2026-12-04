//! Dragon 353 pp.84–85: literal printed curse policy, with explicit adjudication.
use crate::{class_play::PlayResult, CharacterDraft, Engine};
use pcgen_core::spelltheft::{CursedBlowEffect, SpellthiefSubstitution};
impl Engine {
    pub fn complete_cursed_blow(
        &self,
        d: &CharacterDraft,
        slot_level: u32,
        will_die: u32,
        adjudication: &str,
    ) -> Result<PlayResult, String> {
        self.complete_cursed_blow_with_slot(d, "Spellthief", slot_level, will_die, adjudication)
    }
    pub fn complete_cursed_blow_with_slot(
        &self,
        d: &CharacterDraft,
        payment_class: &str,
        slot_level: u32,
        will_die: u32,
        adjudication: &str,
    ) -> Result<PlayResult, String> {
        self.complete_cursed_blow_payment(
            d,
            payment_class,
            slot_level,
            None,
            will_die,
            adjudication,
        )
    }
    pub fn complete_cursed_blow_payment(
        &self,
        d: &CharacterDraft,
        payment_class: &str,
        slot_level: u32,
        prepared_spell: Option<&str>,
        will_die: u32,
        adjudication: &str,
    ) -> Result<PlayResult, String> {
        crate::monk_actions::require_action_available(d)?;
        let level = d.level_in_class("Spellthief");
        if level < 5
            || !d
                .spellthief_substitutions
                .contains(&SpellthiefSubstitution::CursedBlow)
        {
            return Err("Select Cursed Blow first".into());
        }
        if payment_class.eq_ignore_ascii_case("Spellthief")
            && d.spellthief_substitutions
                .contains(&SpellthiefSubstitution::Spellskill)
        {
            return Err("This payment path requires retained native Spellthief slots; other class slots need a separate payment path".into());
        }
        if !(1..=4).contains(&slot_level) || !(1..=20).contains(&will_die) {
            return Err("Choose an actual Spellthief slot level 1–4 and a Will d20".into());
        }
        if adjudication.trim().is_empty() || adjudication.len() > 2000 {
            return Err("Record adjudication accepting the literal equal penalty on either save result, level-round duration, ability classification and free-action timing".into());
        }
        let opportunity=d.class_play.martial_stealth.cursed_blow_opportunity.as_ref().filter(|event|event.available_revision==d.class_play.revision && event.seconds==d.class_play.scene.encounter.seconds && event.sneak_damage>0 && event.physical_damage>0).ok_or("Complete Cursed Blow immediately after its native damaging Sneak Attack, before another committed transition")?;
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() {
            return Err(snapshot.diagnostics.join("; "));
        }
        let class = self
            .pack()
            .classes
            .values()
            .find(|class| class.id.eq_ignore_ascii_case(payment_class))
            .ok_or("Unknown payment casting class")?;
        if class.is_psionic
            || !matches!(
                class.casting_type,
                pcgen_core::CastingType::Spontaneous | pcgen_core::CastingType::Prepared
            )
        {
            return Err("Payment requires an actual native prepared or spontaneous spell track, not power points".into());
        }
        let prepared_key = if class.casting_type == pcgen_core::CastingType::Prepared {
            let name = prepared_spell
                .filter(|name| !name.trim().is_empty())
                .ok_or("Name the unspent prepared spell to sacrifice")?;
            let definition = self
                .pack()
                .spells
                .values()
                .find(|spell| {
                    spell.name.eq_ignore_ascii_case(name) || spell.id.eq_ignore_ascii_case(name)
                })
                .ok_or("Unknown prepared spell")?;
            let list_level=definition.class_levels.iter().find(|(id,_)|id.eq_ignore_ascii_case(&class.id)).map(|(_,level)|*level).ok_or("Prepared sacrifice requires a recorded ordinary spell on this class list; domain-only and metamagic variants need separate handling")?;
            if list_level != slot_level {
                return Err(
                    "Prepared sacrifice level must match its ordinary class-list level".into(),
                );
            }
            let copies = d.prepared_copies(&class.id, &definition.name)?;
            let key = format!(
                "{}|{}",
                class.id.to_ascii_lowercase(),
                definition.name.to_ascii_lowercase()
            );
            let used = d
                .class_play
                .scene
                .resources
                .prepared_spent
                .get(&key)
                .copied()
                .unwrap_or(0);
            if copies <= used {
                return Err("No unspent prepared copy remains".into());
            }
            Some((key, used))
        } else {
            if prepared_spell.is_some_and(|name| !name.trim().is_empty()) {
                return Err("Spontaneous payment does not consume a prepared copy".into());
            }
            None
        };
        let ability = class
            .spellcasting_ability
            .as_ref()
            .ok_or("Payment track has no casting ability")?;
        let ability_score = *snapshot
            .stats
            .get(ability)
            .ok_or("Payment casting ability unavailable")?;
        let payment_modifier = (ability_score - 10).div_euclid(2);
        let key = format!("{}|{slot_level}", class.id);
        let spent_key = class.id.to_ascii_lowercase();
        let charisma =
            (*snapshot.stats.get("CHA").ok_or("Charisma unavailable")? - 10).div_euclid(2);
        if class.casting_type == pcgen_core::CastingType::Spontaneous
            && snapshot.known_limits.get(&key).copied().unwrap_or(0) == 0
        {
            return Err("A bonus slot cannot grant a spell level not yet acquired by this casting progression".into());
        }
        let base = *snapshot
            .spell_slots
            .get(&key)
            .ok_or("This casting progression has no slot at the selected level")?;
        let bonus = if payment_modifier >= slot_level as i32 {
            1 + (payment_modifier - slot_level as i32) / 4
        } else {
            0
        };
        let capacity = base
            .checked_add(bonus as u32)
            .ok_or("Slot capacity overflow")?;
        let spent = d
            .class_play
            .scene
            .resources
            .slots_spent
            .get(&spent_key)
            .and_then(|slots| slots.get(&slot_level))
            .copied()
            .unwrap_or(0);
        if spent >= capacity {
            return Err(
                "No unspent slot remains on the selected casting track at this level".into(),
            );
        }
        let cl = *snapshot
            .caster_levels
            .get("Spellthief")
            .ok_or("Spellthief caster level unavailable")?;
        let cl = crate::spellthief::hampered_caster_level(&d.class_play, "self", cl)?;
        let dc = 10 + i64::from(charisma) + i64::from(cl);
        let save =
            self.effective_save_bonus(d, &opportunity.target, pcgen_core::magic::SaveKind::Will)?;
        let saved = crate::feature_resolution::saving_throw_succeeds(
            d,
            &opportunity.target,
            will_die,
            save,
            dc,
        );
        let expires = d
            .class_play
            .scene
            .encounter
            .seconds
            .checked_add(u64::from(level) * 6)
            .ok_or("Curse duration overflow")?;
        let mut state = d.class_play.clone();
        state.martial_stealth.cursed_blow_opportunity = None;
        if let Some((key, used)) = prepared_key {
            state.scene.resources.prepared_spent.insert(
                key,
                used.checked_add(1).ok_or("Prepared expenditure overflow")?,
            );
        }
        state
            .scene
            .resources
            .slots_spent
            .entry(spent_key)
            .or_default()
            .insert(
                slot_level,
                spent.checked_add(1).ok_or("Slot expenditure overflow")?,
            );
        state
            .martial_stealth
            .cursed_blow_effects
            .retain(|effect| effect.expires > state.scene.encounter.seconds);
        state
            .martial_stealth
            .cursed_blow_effects
            .push(CursedBlowEffect {
                target: opportunity.target.clone(),
                penalty: slot_level,
                expires,
                saved,
                dc,
                adjudication: adjudication.into(),
            });
        crate::feature_resolution::finish(state,true,vec![format!("Cursed Blow on {}: one level-{slot_level} {} slot spent as a free-action rider; Will {will_die}+{save} vs DC {dc}, saved {saved}. Literal printed penalty -{slot_level} on attacks, saves and skills on either save result, until second {expires}; only the highest Cursed Blow penalty applies. SR bypassed. Adjudication: {adjudication}",opportunity.target,class.id)])
    }
}
