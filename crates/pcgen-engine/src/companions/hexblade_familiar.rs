//! CW p.7: timed acquisition, with an explicitly external material payment.
use crate::{CharacterDraft, Engine};
pub(crate) use pcgen_engine_core::play_queries::hexblade_familiar::ordinary_profile_active;

#[derive(Debug, Clone, Copy)]
pub struct FamiliarTouchDelivery<'a> {
    pub request: &'a pcgen_core::class_play::DefenseRequest,
    pub event: &'a str,
    pub source: &'a str,
    pub standard_spent: bool,
    pub path: pcgen_core::class_play::TargetPath,
}

#[derive(Debug, Clone, Copy)]
struct FamiliarTouchAttackContext<'a> {
    familiar: &'a str,
    target_id: &'a str,
    target: &'a pcgen_core::class_play::SceneActor,
    cast: &'a pcgen_core::class_play::CastEffect,
    attack: &'a pcgen_core::hexblade::FamiliarTouchAttack,
    target_incorporeal: bool,
}

#[derive(Debug, Clone, Copy)]
struct FamiliarIncorporealDefenseContext<'a> {
    casting: &'a str,
    target_id: &'a str,
    cast: &'a pcgen_core::class_play::CastEffect,
    attack: &'a pcgen_core::hexblade::FamiliarTouchAttack,
    force_aura: bool,
}

struct ValidatedFamiliarTouch<'a> {
    designation: &'a pcgen_core::hexblade::FamiliarTouchDesignation,
    charge: pcgen_core::tactics::ChannelState,
    target: &'a pcgen_core::class_play::SceneActor,
    cast: &'a pcgen_core::class_play::CastEffect,
}
const SPECIES: &[&str] = &[
    "Bat",
    "Cat",
    "Hawk",
    "Lizard",
    "Owl",
    "Rat",
    "Raven",
    "Snake (Tiny Viper)",
    "Toad",
    "Weasel",
];
pub(crate) fn capture_bound_death(state: &mut pcgen_core::class_play::ClassPlay) {
    let Some(binding) = state
        .companions
        .hexblade_familiar_binding
        .as_mut()
        .filter(|binding| !binding.retired)
    else {
        return;
    };
    if state
        .scene
        .actors
        .get(&binding.actor)
        .is_some_and(|actor| actor.dead)
    {
        if binding.death_pending.is_none() {
            binding.death_pending = Some(pcgen_core::hexblade::HexbladeFamiliarDeath {
                seconds: state.scene.encounter.seconds,
                class_level: binding.class_level,
                source: format!("Resolved death of native familiar actor {}", binding.actor),
            });
        }
        let actor = binding.actor.clone();
        crate::ambush::end_native_burning_links(
            state,
            "self",
            &actor,
            "Hexblade",
            "native familiar death captured before loss/resurrection resolution",
        );
    }
}
fn revise(mut d: CharacterDraft) -> Result<CharacterDraft, String> {
    refresh_touch_designation(&mut d.class_play);
    d.class_play.revision = d
        .class_play
        .revision
        .checked_add(1)
        .ok_or("Revision overflow")?;
    Ok(d)
}
pub(crate) fn refresh_touch_designation(state: &mut pcgen_core::class_play::ClassPlay) {
    let Some(designation) = state.companions.familiar_touch_designation.as_ref() else {
        return;
    };
    let held = state.combat.tactics.channel.as_ref().is_some_and(|charge| {
        charge.casting == designation.casting
            && charge.mode == pcgen_core::tactics::ChargeMode::Touch
            && charge.remaining > 0
    }) && state
        .scene
        .cast_effects
        .get(&designation.casting)
        .is_some_and(|cast| !cast.ended);
    if !held {
        state.companions.familiar_touch_designation = None;
        return;
    }
    let reason=match state.scene.actors.get(&designation.familiar) {
        None=>Some("Designated familiar actor is unavailable; identity reconciliation is required"),
        Some(actor) if actor.dead=>Some("Designated familiar is dead; resurrection/loss resolution is required"),
        Some(_) if !ordinary_profile_active(state,&designation.familiar)=>Some("Ordinary familiar identity or relationship is unavailable; no delivery or master reassignment is inferred"),
        _=>None,
    };
    if let Some(designation) = state.companions.familiar_touch_designation.as_mut() {
        designation.unavailable = reason.map(str::to_string);
    }
}
fn capable(d: &CharacterDraft) -> Result<(), String> {
    crate::monk_actions::require_action_available(d)?;
    if !crate::hexblade::active(d) || d.level_in_class("Hexblade") < 4 {
        return Err("Familiar acquisition requires active Hexblade 4".into());
    }
    let actor = d
        .class_play
        .scene
        .actors
        .get("self")
        .ok_or("Register the master")?;
    if actor.dead || actor.unconscious || crate::bard::fascinated(d, "self") {
        return Err("The master must be alive, conscious and capable of the ritual".into());
    }
    if d.build_history.is_some() {
        return Err("Historical familiar acquisition requires an ordered advancement path".into());
    }
    Ok(())
}
impl Engine {
    pub fn synchronize_familiar_growth(
        &self,
        d: &CharacterDraft,
        target: &str,
        included: Option<(i32, i32)>,
        source: &str,
        native_adjustments_excluded: bool,
    ) -> Result<crate::class_play::PlayResult, String> {
        if target == "self" {
            return Err("Synchronizing a familiar played as the active character requires its own character-sheet ability/AC integration; use a separate encounter familiar actor here".into());
        }
        if source.trim().is_empty() || source.len() > 1000 || !native_adjustments_excluded {
            return Err("Supply current intelligence/natural-armor component evidence and confirm registered totals exclude native ability/condition adjustments".into());
        }
        let level = self.familiar_effective_level(d, target)?;
        if !(1..=20).contains(&level) {
            return Err("This operation implements the printed familiar level 1–20 table only; epic/unusual progression requires separate source rules".into());
        }
        let master = d
            .class_play
            .combat
            .tactics
            .encounter_familiars
            .get(target)
            .ok_or("Familiar relationship unavailable")?
            .0
            .clone();
        let old_intelligence = *d
            .class_play
            .divine
            .necromancy
            .actors
            .get(target)
            .and_then(|actor| actor.scores.get("INT"))
            .ok_or("Record the familiar's raw Intelligence score separately from damage/drain")?;
        let old_ac = d
            .class_play
            .combat
            .tactics
            .actors
            .get(target)
            .ok_or("Record familiar normal AC")?
            .armor_class;
        let (included_intelligence,included_armor)=match included {
            Some((intelligence,armor)) if (1..=1000).contains(&intelligence) && (0..=1000).contains(&armor)=>(intelligence,armor),
            Some(_)=>return Err("Included Intelligence base must be 1–1000 and familiar natural-armor adjustment 0–1000; species armor and enhancement bonuses are separate components".into()),
            None=>{
                let binding=d.class_play.companions.familiar_growth_bindings.get(target).ok_or("First growth synchronization requires both actually included components")?;
                if binding.master!=master || binding.registered_intelligence!=old_intelligence || binding.registered_armor_class!=old_ac || binding.source.trim().is_empty() {return Err("Familiar registered growth components changed; provide both current components with a new source instead of reusing a stale binding".into());}
                (binding.intelligence_base,binding.natural_armor_adjustment)
            },
        };
        let adjustment = level.div_ceil(2) as i32;
        let intelligence = 5 + adjustment;
        let new_intelligence = old_intelligence
            .checked_sub(included_intelligence)
            .and_then(|value| value.checked_add(intelligence))
            .ok_or("Familiar Intelligence overflow")?;
        if !(0..=1000).contains(&new_intelligence) {
            return Err("Synchronized Intelligence is outside the supported score range".into());
        }
        let new_ac = old_ac
            .checked_sub(included_armor)
            .and_then(|value| value.checked_add(adjustment))
            .ok_or("Familiar natural armor overflow")?;
        let current_before = crate::necromancy::score(&d.class_play, target, "INT")?;
        if d.class_play
            .scene
            .encounter
            .combat
            .get(target)
            .is_some_and(|facts| i64::from(facts.intelligence) != i64::from(current_before))
        {
            return Err("Encounter Intelligence conflicts with the current native score; reconcile those facts before growth synchronization".into());
        }
        let mut state = d.class_play.clone();
        state
            .divine
            .necromancy
            .actors
            .get_mut(target)
            .ok_or("Familiar scores disappeared")?
            .scores
            .insert("INT".into(), new_intelligence);
        state
            .combat
            .tactics
            .actors
            .get_mut(target)
            .ok_or("Familiar AC disappeared")?
            .armor_class = new_ac;
        let current_after = crate::necromancy::score(&state, target, "INT")?;
        if let Some(facts) = state.scene.encounter.combat.get_mut(target) {
            facts.intelligence = u32::try_from(current_after)
                .map_err(|_| "Negative current familiar Intelligence")?;
        }
        state.companions.familiar_growth_bindings.insert(
            target.into(),
            pcgen_core::hexblade::FamiliarGrowthBinding {
                master,
                effective_level: level,
                intelligence_base: intelligence,
                natural_armor_adjustment: adjustment,
                registered_intelligence: new_intelligence,
                registered_armor_class: new_ac,
                source: source.trim().into(),
            },
        );
        crate::feature_resolution::finish(state,true,vec![format!("Ordinary familiar level {level}: Intelligence base {intelligence}, natural-armor adjustment +{adjustment}. Raw INT {old_intelligence} -> {new_intelligence}; normal AC {old_ac} -> {new_ac}. Other registered components, ability damage/drain and touch AC preserved. No extra skill ranks, healing, status recovery or action granted. Reusing a current binding does not stack growth twice.")])
    }
    pub fn record_familiar_finesse(
        &self,
        d: &CharacterDraft,
        target: &str,
        has_weapon_finesse: bool,
        source: &str,
    ) -> Result<crate::class_play::PlayResult, String> {
        if !ordinary_profile_active(&d.class_play, target)
            || source.trim().is_empty()
            || source.len() > 1000
        {
            return Err("Record a current ordinary familiar's actual Weapon Finesse possession and its source; this does not grant a feat".into());
        }
        let mut state = d.class_play.clone();
        state.companions.familiar_finesse_facts.insert(
            target.into(),
            pcgen_core::hexblade::FamiliarFinesseFact {
                has_weapon_finesse,
                source: source.trim().into(),
            },
        );
        crate::feature_resolution::finish(state,true,vec![format!("Familiar {target}: actual Weapon Finesse possession {has_weapon_finesse} recorded. The master's feat is not copied, and Dexterity is not automatically substituted for a spell touch attack.")])
    }
    pub fn familiar_touch_attack_terms(
        &self,
        d: &CharacterDraft,
        target: &str,
        use_finesse: bool,
    ) -> Result<pcgen_core::hexblade::FamiliarTouchAttackTerms, String> {
        let natural = self.familiar_natural_attack_terms(d, target)?;
        if use_finesse
            && !d
                .class_play
                .companions
                .familiar_finesse_facts
                .get(target)
                .is_some_and(|fact| fact.has_weapon_finesse && !fact.source.trim().is_empty())
        {
            return Err("Dexterity-based spell touch attacks require the familiar's actual sourced Weapon Finesse feat; its natural-weapon higher-ability rule is not sufficient".into());
        }
        let ability = if use_finesse {
            natural.dexterity_modifier
        } else {
            natural.strength_modifier
        };
        let melee_touch_attack = natural
            .master_base_attack
            .checked_add(ability)
            .and_then(|value| value.checked_add(natural.size_modifier))
            .ok_or("Familiar touch attack overflow")?;
        Ok(pcgen_core::hexblade::FamiliarTouchAttackTerms {
            master: natural.master,
            master_base_attack: natural.master_base_attack,
            strength_modifier: natural.strength_modifier,
            dexterity_modifier: natural.dexterity_modifier,
            uses_weapon_finesse: use_finesse,
            size_modifier: natural.size_modifier,
            melee_touch_attack,
        })
    }
    pub fn explain_familiar_touch_attack(
        &self,
        d: &CharacterDraft,
        target: &str,
        use_finesse: bool,
    ) -> Result<crate::class_play::PlayResult, String> {
        let terms = self.familiar_touch_attack_terms(d, target, use_finesse)?;
        crate::feature_resolution::finish(d.class_play.clone(),true,vec![format!("Familiar spell melee touch base {} = master {} BAB {} + own {} modifier {} + size {}. Weapon Finesse chosen {}. Natural-weapon max(STR,DEX) is not applied to the spell touch. This explains base terms only; no attack/action, damage, critical, concealment or other situational modifiers are resolved.",terms.melee_touch_attack,terms.master,terms.master_base_attack,if use_finesse {"DEX"} else {"STR"},if use_finesse {terms.dexterity_modifier} else {terms.strength_modifier},terms.size_modifier,use_finesse)])
    }
    pub fn record_familiar_ineligible_object_contact(
        &self,
        d: &CharacterDraft,
        object: &str,
        event: &str,
        source: &str,
        actual_contact: bool,
        path: pcgen_core::class_play::TargetPath,
    ) -> Result<crate::class_play::PlayResult, String> {
        if !actual_contact
            || event.trim().is_empty()
            || event.len() > 200
            || source.trim().is_empty()
            || source.len() > 1000
            || d.class_play
                .companions
                .familiar_touch_contacts
                .contains_key(event.trim())
        {
            return Err("Record a new actual incidental contact event, ineligible-object evidence and a bounded source; no movement or action is granted".into());
        }
        let designation = d
            .class_play
            .companions
            .familiar_touch_designation
            .as_ref()
            .ok_or("No familiar holds the touch charge")?;
        if !ordinary_profile_active(&d.class_play, &designation.familiar)
            || self.familiar_effective_level(d, &designation.familiar)? < 3
        {
            return Err("The designated familiar's delivery qualification is unavailable".into());
        }
        crate::spellthief::require_supernatural_use(d, &designation.familiar)?;
        let actor = d
            .class_play
            .scene
            .actors
            .get(&designation.familiar)
            .ok_or("Designated familiar unavailable")?;
        let recipient = d
            .class_play
            .scene
            .actors
            .get(object)
            .ok_or("Register the contacted object")?;
        if actor.dead
            || recipient.body != pcgen_core::class_play::TargetBody::Object
            || !matches!(
                path,
                pcgen_core::class_play::TargetPath::Clear
                    | pcgen_core::class_play::TargetPath::Obscured
            )
            || crate::targeting::distance(actor, recipient) > actor.touch_reach_feet
        {
            return Err("Use actual accessible familiar-to-object contact within familiar reach; this is not the master's object contact".into());
        }
        crate::monk_actions::require_same_plane(&d.class_play, &designation.familiar, object)?;
        let mut charge = d
            .class_play
            .combat
            .tactics
            .channel
            .clone()
            .filter(|charge| {
                charge.casting == designation.casting
                    && charge.mode == pcgen_core::tactics::ChargeMode::Touch
                    && charge.remaining > 0
            })
            .ok_or("The designated charge is no longer held")?;
        let cast = d
            .class_play
            .scene
            .cast_effects
            .get(&designation.casting)
            .filter(|cast| !cast.ended)
            .ok_or("The original touch casting has ended")?;
        let definition = self
            .pack()
            .spells
            .values()
            .find(|spell| {
                spell.name.eq_ignore_ascii_case(&cast.spell)
                    || spell.id.eq_ignore_ascii_case(&cast.spell)
            })
            .ok_or("Original spell unavailable")?;
        if definition.profile.affects_objects != Some(false) {
            return Err("This path requires verified object ineligibility; potentially valid or unclassified object effects need source-specific effect resolution".into());
        }
        charge.remaining -= 1;
        let remaining = charge.remaining;
        let mut state = d.class_play.clone();
        state.combat.tactics.channel = Some(charge);
        state.companions.familiar_touch_contacts.insert(
            event.trim().into(),
            pcgen_core::hexblade::FamiliarTouchContact {
                familiar: designation.familiar.clone(),
                object: object.into(),
                casting: designation.casting.clone(),
                seconds: state.scene.encounter.seconds,
                source: source.trim().into(),
            },
        );
        let mut facts=vec![format!("Familiar {} incidentally contacted ineligible object {object}: one held touch consumed, {remaining} remain. No object damage/effect, action, movement or new spell resource is inferred.",designation.familiar)];
        if remaining == 0 {
            if let Some(fact) = crate::touch_charges::discharge(
                &mut state,
                "Familiar incidental contact exhausted the charge",
            ) {
                facts.push(fact);
            }
        }
        crate::feature_resolution::finish(state, true, facts)
    }
    pub fn deliver_familiar_willing_touch(
        &self,
        d: &CharacterDraft,
        request: &pcgen_core::class_play::DefenseRequest,
        event: &str,
        source: &str,
        standard_spent: bool,
        path: pcgen_core::class_play::TargetPath,
    ) -> Result<crate::class_play::PlayResult, String> {
        self.deliver_familiar_touch(
            d,
            FamiliarTouchDelivery {
                request,
                event,
                source,
                standard_spent,
                path,
            },
            None,
        )
    }
    pub fn deliver_familiar_attack_touch(
        &self,
        d: &CharacterDraft,
        delivery: FamiliarTouchDelivery<'_>,
        attack: &pcgen_core::hexblade::FamiliarTouchAttack,
    ) -> Result<crate::class_play::PlayResult, String> {
        self.deliver_familiar_touch(d, delivery, Some(attack))
    }
    fn validate_familiar_touch_delivery<'a>(
        &self,
        d: &'a CharacterDraft,
        delivery: FamiliarTouchDelivery<'_>,
        has_attack: bool,
    ) -> Result<ValidatedFamiliarTouch<'a>, String> {
        let FamiliarTouchDelivery {
            request,
            event,
            source,
            standard_spent,
            path,
        } = delivery;
        if request.trap {
            return Err("An ordinary familiar-delivered spell is not a trap delivery".into());
        }
        if !standard_spent
            || event.trim().is_empty()
            || event.len() > 200
            || source.trim().is_empty()
            || source.len() > 1000
            || d.class_play
                .companions
                .familiar_touch_actions
                .contains_key(event.trim())
        {
            return Err("Record a unique actual familiar standard-action event and its external action evidence; no extra familiar action is granted".into());
        }
        let designation = d
            .class_play
            .companions
            .familiar_touch_designation
            .as_ref()
            .ok_or("Designate the familiar during the original touch casting")?;
        let charge = d
            .class_play
            .combat
            .tactics
            .channel
            .clone()
            .filter(|charge| {
                charge.casting == designation.casting
                    && charge.mode == pcgen_core::tactics::ChargeMode::Touch
                    && charge.remaining > 0
            })
            .ok_or("The designated ordinary touch charge is no longer held")?;
        if !d
            .class_play
            .combat
            .tactics
            .encounter_familiars
            .get(&designation.familiar)
            .is_some_and(|(master, _)| master == "self")
            || self.familiar_effective_level(d, &designation.familiar)? < 3
        {
            return Err("The designated familiar no longer has its delivery qualification".into());
        }
        crate::spellthief::require_supernatural_use(d, &designation.familiar)?;
        let origin = d
            .class_play
            .scene
            .actors
            .get(&designation.familiar)
            .ok_or("Familiar actor unavailable")?;
        let target = d
            .class_play
            .scene
            .actors
            .get(&request.target)
            .ok_or("Register the touch recipient")?;
        if origin.dead
            || origin.unconscious
            || crate::bard::fascinated(d, &designation.familiar)
            || ["paralyzed", "panicked", "stunned", "dazed", "nauseated"]
                .iter()
                .any(|condition| {
                    crate::combat::condition(&d.class_play, &designation.familiar, condition)
                })
        {
            return Err("The familiar is incapable of the recorded touch action".into());
        }
        if ["grappling", "grappled", "pinned"].iter().any(|condition| {
            crate::combat::condition(&d.class_play, &designation.familiar, condition)
        }) {
            return Err("Grappled familiar touch delivery needs its source-specific action workflow; do not infer a free ordinary touch".into());
        }
        if ["frightened", "confused"].iter().any(|condition| {
            crate::combat::condition(&d.class_play, &designation.familiar, condition)
        }) {
            return Err("Resolve the familiar's forced fear/confusion behavior through its own action workflow before ordinary touch delivery".into());
        }
        if target.dead || target.body == pcgen_core::class_play::TargetBody::Object {
            return Err(
                "Use a live creature recipient; object effects require their own eligibility path"
                    .into(),
            );
        }
        if target.willing() == has_attack {
            return Err("Willing contact uses no attack roll; an unwilling recipient requires the familiar's own touch attack".into());
        }
        crate::monk_actions::require_same_plane(
            &d.class_play,
            &designation.familiar,
            &request.target,
        )?;
        if !matches!(
            path,
            pcgen_core::class_play::TargetPath::Clear
                | pcgen_core::class_play::TargetPath::Obscured
        ) || crate::targeting::distance(origin, target) > origin.touch_reach_feet
        {
            return Err("Record actual familiar-to-recipient contact within familiar reach and with an unobstructed physical path".into());
        }
        let cast = d
            .class_play
            .scene
            .cast_effects
            .get(&designation.casting)
            .ok_or("Original casting unavailable")?;
        if cast.ended || !cast.requires_touch || cast.attack_damage_bonus != 0 {
            return Err("Use an active ordinary touch spell without a master's attack-specific damage rider".into());
        }
        Ok(ValidatedFamiliarTouch {
            designation,
            charge,
            target,
            cast,
        })
    }
    fn deliver_familiar_touch(
        &self,
        d: &CharacterDraft,
        delivery: FamiliarTouchDelivery<'_>,
        attack: Option<&pcgen_core::hexblade::FamiliarTouchAttack>,
    ) -> Result<crate::class_play::PlayResult, String> {
        let ValidatedFamiliarTouch {
            designation,
            mut charge,
            target,
            cast,
        } = self.validate_familiar_touch_delivery(d, delivery, attack.is_some())?;
        let FamiliarTouchDelivery {
            request,
            event,
            source,
            ..
        } = delivery;
        let mut current = d.clone();
        let mut attack_outcome = None;
        let mut critical = false;
        let mut facts = Vec::new();
        let force_aura = crate::divine_mind::force_attack_available(d, &designation.familiar);
        let target_incorporeal = crate::spirit_form::incorporeal(&d.class_play, &request.target);
        if let Some(attack) = attack {
            let (outcome, is_critical) = self.resolve_familiar_touch_attack(
                d,
                FamiliarTouchAttackContext {
                    familiar: &designation.familiar,
                    target_id: &request.target,
                    target,
                    cast,
                    attack,
                    target_incorporeal,
                },
                &mut facts,
            )?;
            attack_outcome = Some(outcome);
            critical = is_critical;
            crate::combat::note_confusion_attack(
                d,
                &mut current.class_play,
                &designation.familiar,
                &request.target,
            );
        }
        let hit = attack_outcome.as_ref().is_none_or(|outcome| outcome.hit);
        current.class_play.companions.familiar_touch_actions.insert(
            event.trim().into(),
            pcgen_core::hexblade::FamiliarTouchAction {
                familiar: designation.familiar.clone(),
                target: request.target.clone(),
                seconds: d.class_play.scene.encounter.seconds,
                source: source.trim().into(),
                attack: attack_outcome,
            },
        );
        if !hit {
            facts.push("Familiar touch missed: external action event retained, held charge unchanged; no target save, SR check or spell effect occurred.".into());
            return crate::feature_resolution::finish(current.class_play, true, facts);
        }
        if let Some(attack) = attack.filter(|_| target_incorporeal) {
            self.record_familiar_incorporeal_defense(
                d,
                &mut current.class_play,
                FamiliarIncorporealDefenseContext {
                    casting: &designation.casting,
                    target_id: &request.target,
                    cast,
                    attack,
                    force_aura,
                },
                &mut facts,
            )?;
        }
        let mut result =
            self.resolve_delivered_spell(&current, &designation.casting, request, critical)?;
        result.facts.extend(facts);
        let cast = result
            .state
            .scene
            .cast_effects
            .get_mut(&designation.casting)
            .ok_or("Delivered casting disappeared")?;
        cast.contact_sequence = cast
            .contact_sequence
            .checked_add(1)
            .ok_or("Touch sequence overflow")?;
        charge.remaining -= 1;
        result.state.combat.tactics.channel = Some(charge.clone());
        if charge.remaining == 0 {
            if let Some(fact) = crate::touch_charges::discharge(
                &mut result.state,
                "Familiar delivered all held touches",
            ) {
                result.facts.push(fact);
            }
        }
        result.success = true;
        result.facts.push(format!("Familiar {} delivered contact to {}; actual external standard action {event} recorded. Save/SR still spends one touch; {} remain. Original caster, CL, DC and class identity were retained; no master action, new spell slot or free familiar action was spent/granted.",designation.familiar,request.target,charge.remaining));
        Ok(result)
    }
    fn resolve_familiar_touch_attack(
        &self,
        d: &CharacterDraft,
        ctx: FamiliarTouchAttackContext<'_>,
        facts: &mut Vec<String>,
    ) -> Result<(pcgen_core::hexblade::FamiliarTouchAttackOutcome, bool), String> {
        let FamiliarTouchAttackContext {
            familiar,
            target_id,
            target,
            cast,
            attack,
            target_incorporeal,
        } = ctx;
        if !attack.ordinary_context
            || attack.source.trim().is_empty()
            || attack.source.len() > 1000
            || !(1..=20).contains(&attack.die)
            || attack.shield_check_penalty > 100
            || !(-1000..=1000).contains(&attack.other_attack_bonus)
            || !(-1000..=1000).contains(&attack.other_touch_ac)
            || attack.miss_chance > 50
            || attack
                .confirmation
                .is_some_and(|die| !(1..=20).contains(&die))
            || attack
                .percentile
                .is_some_and(|die| !(1..=100).contains(&die))
        {
            return Err("Supply sourced ordinary corporeal touch-attack circumstances, valid dice and bounded modifiers/miss chance; unusual defenses need their own workflow".into());
        }
        if !attack.use_finesse && attack.shield_check_penalty != 0 {
            return Err(
                "The Weapon Finesse shield check penalty applies only when choosing finesse".into(),
            );
        }
        if attack
            .incorporeal_die
            .is_some_and(|die| !(1..=100).contains(&die))
        {
            return Err("Supply a valid independent incorporeal damage-ignore percentile".into());
        }
        if crate::spirit_form::incorporeal(&d.class_play, familiar) {
            return Err(
                "Incorporeal-source familiar delivery requires its own contact workflow".into(),
            );
        }
        let terms = self.familiar_touch_attack_terms(d, familiar, attack.use_finesse)?;
        let bonus = i64::from(terms.melee_touch_attack) + i64::from(attack.other_attack_bonus)
            - i64::from(attack.shield_check_penalty)
            - i64::from(crate::combat::attack_condition_penalty(
                &d.class_play,
                familiar,
            ))
            - i64::from(crate::combat::prone_melee_penalty(&d.class_play, familiar))
            - i64::from(crate::necromancy::negative_levels(&d.class_play, familiar));
        let touch_ac = i64::from(
            d.class_play
                .scene
                .encounter
                .combat
                .get(target_id)
                .ok_or("Record target touch AC")?
                .touch_ac,
        ) - i64::from(crate::dark_companion::penalty(d, target_id))
            + i64::from(attack.other_touch_ac)
            + i64::from(crate::combat::stunned_ac_delta(&d.class_play, target_id)?)
            + i64::from(crate::combat::helpless_ac_delta(&d.class_play, target_id)?)
            + i64::from(crate::combat::blinded_ac_delta(&d.class_play, target_id)?)
            + i64::from(crate::combat::prone_ac_delta(
                &d.class_play,
                target_id,
                true,
            ))
            + i64::from(crate::necromancy::ability_delta(
                &d.class_play,
                target_id,
                "DEX",
            )?)
            + i64::from(self.inspire_heroics_ac_bonus(d, target_id, false));
        let mut hit =
            attack.die == 20 || attack.die != 1 && i64::from(attack.die) + bonus >= touch_ac;
        let mut chance = attack.miss_chance;
        if crate::combat::blinded(&d.class_play, familiar) {
            chance = chance.max(50);
        }
        if target_id == "self" && crate::hexblade::unluck_active(d) {
            chance = chance.max(20);
        }
        let mut used_percentile = None;
        let mut used_confirmation = None;
        if hit && chance > 0 {
            let percentile = attack
                .percentile
                .filter(|value| (1..=100).contains(value))
                .ok_or(
                    "An otherwise successful familiar touch requires its miss-chance percentile",
                )?;
            used_percentile = Some(percentile);
            hit = percentile > chance;
        }
        let can_critical = cast.damage_bounds.is_some()
            && !crate::combat::immune(
                &d.class_play,
                target_id,
                pcgen_core::class_play::BodyImmunity::CriticalHits,
            )
            && !["undead", "construct", "ooze", "plant", "elemental"]
                .iter()
                .any(|kind| target.creature_type.eq_ignore_ascii_case(kind));
        let mut critical = false;
        if hit && attack.die == 20 && can_critical && !target_incorporeal {
            let confirmation = attack
                .confirmation
                .filter(|value| (1..=20).contains(value))
                .ok_or("Natural-20 familiar damage touch requires a confirmation d20")?;
            used_confirmation = Some(confirmation);
            let confirmation_bonus = bonus
                + i64::from(crate::divine_mind::critical_confirmation_bonus(
                    d, familiar, facts,
                ));
            critical = confirmation == 20
                || confirmation != 1 && i64::from(confirmation) + confirmation_bonus >= touch_ac;
        }
        facts.push(format!("Familiar touch: d20 {} + {bonus} vs touch AC {touch_ac}, miss chance {chance}%, contact {hit}, critical {critical}; no natural-weapon physical damage added.",attack.die));
        Ok((
            pcgen_core::hexblade::FamiliarTouchAttackOutcome {
                die: attack.die,
                bonus,
                touch_ac,
                hit,
                critical,
                confirmation: used_confirmation,
                miss_chance: chance,
                percentile: used_percentile,
                source: attack.source.trim().into(),
            },
            critical,
        ))
    }
    fn record_familiar_incorporeal_defense(
        &self,
        d: &CharacterDraft,
        state: &mut pcgen_core::class_play::ClassPlay,
        ctx: FamiliarIncorporealDefenseContext<'_>,
        facts: &mut Vec<String>,
    ) -> Result<(), String> {
        let FamiliarIncorporealDefenseContext {
            casting,
            target_id,
            cast,
            attack,
            force_aura,
        } = ctx;
        let definition = self
            .pack()
            .spells
            .values()
            .find(|spell| {
                spell.id.eq_ignore_ascii_case(&cast.spell)
                    || spell.name.eq_ignore_ascii_case(&cast.spell)
            })
            .ok_or("Native familiar-delivered spell definition unavailable")?;
        let needs_die = cast.damage_bounds.is_some()
            && cast.hit_point_damage != Some(false)
            && !force_aura
            && !crate::spirit_shaman::weakened(&d.class_play, target_id)
            && cast.damage_kind != Some(pcgen_core::combat::DamageKind::NegativeEnergy)
            && !definition
                .descriptors
                .iter()
                .any(|descriptor| descriptor.eq_ignore_ascii_case("Force"));
        if needs_die != attack.incorporeal_die.is_some() {
            return Err("Supply a separate incorporeal percentile only for a successful corporeal-source HP-damage touch requiring that check; Force, negative energy, weakening and non-HP exceptions require none".into());
        }
        let die = attack.incorporeal_die;
        let ignored = die.is_some_and(|die| die <= 50);
        let key = format!("{casting}:touch-{}:{target_id}", cast.contact_sequence);
        if state.scene.touch_incorporeal_defenses.contains_key(&key) {
            return Err(
                "This familiar touch contact already has an incorporeal defense result".into(),
            );
        }
        state.scene.touch_incorporeal_defenses.insert(
            key,
            pcgen_core::magic::TouchIncorporealDefense {
                casting: casting.into(),
                contact: cast.contact_sequence,
                target: target_id.into(),
                seconds: d.class_play.scene.encounter.seconds,
                force_aura,
                die,
                ignored,
            },
        );
        facts.push(format!("Familiar contact incorporeal defense: own Force grant {force_aura}, independent percentile {die:?}, HP damage ignored {ignored}. Contact still spends a touch; no critical-hit immunity is removed."));
        Ok(())
    }
    pub fn cast_familiar_spell(
        &self,
        d: &CharacterDraft,
        request: &pcgen_core::magic::CastRequest,
        mode: pcgen_core::druid::CompanionSpellMode,
        with_animal: bool,
        with_mount: bool,
    ) -> Result<crate::class_play::PlayResult, String> {
        use pcgen_core::druid::CompanionSpellMode;
        let targets = d
            .class_play
            .combat
            .tactics
            .encounter_familiars
            .iter()
            .filter(|(target, (master, _))| {
                master == "self" && ordinary_profile_active(&d.class_play, target)
            })
            .map(|(target, _)| target.as_str())
            .collect::<Vec<_>>();
        if targets.len() != 1 {
            return Err("Share Spells requires exactly one current sourced ordinary familiar belonging to self".into());
        }
        let target = targets[0];
        if mode == CompanionSpellMode::PersonalInstead && (with_animal || with_mount) {
            return Err("Personal Instead selects one recipient; simultaneous familiar/companion/mount sharing requires Share Self for all recipients".into());
        }
        let mut result = if !with_animal && !with_mount {
            self.cast_bound_shared_spell(d, request, mode, target, "familiar")?
        } else {
            let master = d
                .class_play
                .scene
                .actors
                .get("self")
                .ok_or("Register self")?;
            let familiar = d
                .class_play
                .scene
                .actors
                .get(target)
                .ok_or("Register the familiar")?;
            crate::monk_actions::require_same_plane(&d.class_play, "self", target)?;
            if familiar.dead
                || !familiar.willing()
                || crate::targeting::distance(master, familiar) > 5
                || !matches!(
                    familiar.path,
                    pcgen_core::class_play::TargetPath::Clear
                        | pcgen_core::class_play::TargetPath::Obscured
                )
            {
                return Err("The actual willing familiar must be within five feet and accessible when sharing begins".into());
            }
            if with_animal
                && d.animal_companion
                    .as_ref()
                    .and_then(|selection| selection.actor_id.as_deref())
                    == Some(target)
                || with_mount
                    && d.class_play
                        .companions
                        .paladin_mount
                        .as_ref()
                        .is_some_and(|mount| mount.actor_id == target)
            {
                return Err(
                    "Familiar, animal companion and mount recipients must be distinct creatures"
                        .into(),
                );
            }
            let mut result = if with_animal && with_mount {
                self.cast_companion_and_mount_spell(d, request)?
            } else if with_animal {
                self.cast_companion_spell(d, request, CompanionSpellMode::ShareSelf)?
            } else {
                self.cast_paladin_mount_spell(d, request, CompanionSpellMode::ShareSelf)?
            };
            if !result.success {
                return Ok(result);
            }
            let original = result
                .state
                .scene
                .cast_effects
                .iter()
                .find(|(key, cast)| {
                    !d.class_play.scene.cast_effects.contains_key(*key)
                        && cast.bound_target.as_deref() == Some("self")
                })
                .map(|(key, _)| key.clone())
                .ok_or("Original self casting unavailable")?;
            let key = format!("{original}:familiar");
            let mut copy = result
                .state
                .scene
                .cast_effects
                .get(&original)
                .ok_or("Shared casting unavailable")?
                .clone();
            copy.bound_target = Some(target.into());
            copy.requires_touch = false;
            copy.resolved.clear();
            if let Some(targeting) = &mut copy.targeting {
                targeting.creature_types.clear();
            }
            result.state.scene.cast_effects.insert(key.clone(), copy);
            if let Some(plane) = result.state.scene.casting_planes.get(&original).copied() {
                result.state.scene.casting_planes.insert(key.clone(), plane);
            }
            let duration = self
                .pack()
                .spells
                .values()
                .find(|spell| {
                    spell.name.eq_ignore_ascii_case(&request.spell)
                        || spell.id.eq_ignore_ascii_case(&request.spell)
                })
                .and_then(|spell| spell.profile.duration.as_deref())
                .ok_or("Shared duration unavailable")?;
            result.state.companions.companion_shared_spells.insert(
                key,
                pcgen_core::druid::CompanionSharedSpell {
                    familiar: true,
                    companion: target.into(),
                    master_casting: original,
                    range_limited: !duration.eq_ignore_ascii_case("Instantaneous"),
                    ended: false,
                },
            );
            result
        };
        if !result.success {
            return Ok(result);
        }
        for (key, link) in &mut result.state.companions.companion_shared_spells {
            if !d
                .class_play
                .companions
                .companion_shared_spells
                .contains_key(key)
                && link.companion == target
            {
                link.familiar = true;
            }
        }
        result.facts.push("Ordinary familiar Share Spells: one casting pays all spell costs/actions; each delivery keeps its own defenses. Continuing Share Self ends irreversibly beyond five feet or after familiar relationship retirement. Personal Instead uses touch and has no ongoing five-foot leash. SLAs are not shared.".into());
        Ok(result)
    }
    pub fn record_external_familiar_master_level(
        &self,
        d: &CharacterDraft,
        master: &str,
        level: u32,
        source: &str,
    ) -> Result<crate::class_play::PlayResult, String> {
        if master == "self"
            || !d.class_play.scene.actors.contains_key(master)
            || !(1..=1000).contains(&level)
            || source.trim().is_empty()
            || source.len() > 1000
        {
            return Err("Record a registered external master's effective familiar progression level (1–1000) and its source; character level or caster level is not a substitute".into());
        }
        let mut state = d.class_play.clone();
        state.companions.familiar_master_levels.insert(
            master.into(),
            pcgen_core::hexblade::FamiliarMasterLevel {
                effective_level: level,
                source: source.trim().into(),
            },
        );
        crate::feature_resolution::finish(state,true,vec!["External effective familiar progression level recorded separately from total character level and spell caster level.".into()])
    }
    pub(crate) fn familiar_effective_level(
        &self,
        d: &CharacterDraft,
        target: &str,
    ) -> Result<u32, String> {
        if !ordinary_profile_active(&d.class_play, target) {
            return Err("A current sourced ordinary familiar profile is required".into());
        }
        let (master, _) = d
            .class_play
            .combat
            .tactics
            .encounter_familiars
            .get(target)
            .ok_or("Familiar relationship unavailable")?;
        let level = if master == "self" {
            let snapshot = self.evaluate(d);
            if !snapshot.is_available() {
                return Err(snapshot.diagnostics.join("; "));
            }
            let familiars = snapshot
                .companions
                .iter()
                .filter(|companion| companion.companion_type.eq_ignore_ascii_case("Familiar"))
                .collect::<Vec<_>>();
            if familiars.len() != 1 {
                return Err("Ordinary familiar SR requires exactly one current derived familiar progression; resolve missing or duplicate familiar ownership".into());
            }
            familiars[0].master_level
        } else {
            let facts=d.class_play.companions.familiar_master_levels.get(master).ok_or("Record the external master's effective familiar level before deriving ordinary familiar SR")?;
            if facts.source.trim().is_empty() {
                return Err("Effective familiar level requires a source".into());
            }
            facts.effective_level
        };
        Ok(level)
    }
    pub(crate) fn familiar_spell_resistance(
        &self,
        d: &CharacterDraft,
        target: &str,
    ) -> Result<u32, String> {
        if !ordinary_profile_active(&d.class_play, target)
            || d.class_play
                .scene
                .actors
                .get(target)
                .is_some_and(|actor| actor.dead)
        {
            return Ok(0);
        }
        let level = self.familiar_effective_level(d, target)?;
        if level < 11 {
            Ok(0)
        } else {
            level
                .checked_add(5)
                .ok_or("Familiar spell resistance overflow".into())
        }
    }
    pub fn cast_familiar_touch_spell(
        &self,
        d: &CharacterDraft,
        request: &pcgen_core::magic::CastRequest,
        target: &str,
        actual_contact: bool,
    ) -> Result<crate::class_play::PlayResult, String> {
        if !actual_contact
            || !d
                .class_play
                .combat
                .tactics
                .encounter_familiars
                .get(target)
                .is_some_and(|(master, _)| master == "self")
            || self.familiar_effective_level(d, target)? < 3
        {
            return Err("Designate a current self-owned familiar at effective familiar level 3 or higher, actually in contact at casting time".into());
        }
        crate::spellthief::require_supernatural_use(d, target)?;
        crate::monk_actions::require_same_plane(&d.class_play, "self", target)?;
        let master = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or("Register the master")?;
        let familiar = d
            .class_play
            .scene
            .actors
            .get(target)
            .ok_or("Register the familiar")?;
        if familiar.dead
            || crate::targeting::distance(master, familiar) > master.touch_reach_feet
            || !matches!(
                familiar.path,
                pcgen_core::class_play::TargetPath::Clear
                    | pcgen_core::class_play::TargetPath::Obscured
            )
        {
            return Err("The living familiar must be physically accessible and within the master's touch reach at the actual casting".into());
        }
        if request.tapestry || request.quiescent {
            return Err(
                "Familiar touch designation does not combine with tapestry or dormant storage"
                    .into(),
            );
        }
        let spell = self
            .pack()
            .spells
            .values()
            .find(|spell| {
                spell.name.eq_ignore_ascii_case(&request.spell)
                    || spell.id.eq_ignore_ascii_case(&request.spell)
            })
            .ok_or("Unknown touch spell")?;
        if spell.profile.range != pcgen_core::magic::SpellRange::Touch {
            return Err("Deliver Touch Spells requires an actual touch-range spell, not a personal spell or ranged touch attack".into());
        }
        let mut result = self.cast_and_record(d, request)?;
        if !result.success {
            return Ok(result);
        }
        let charge = result
            .state
            .combat
            .tactics
            .channel
            .as_ref()
            .filter(|charge| charge.mode == pcgen_core::tactics::ChargeMode::Touch)
            .ok_or("The completed casting did not create an ordinary touch charge")?;
        result.state.companions.familiar_touch_designation =
            Some(pcgen_core::hexblade::FamiliarTouchDesignation {
                casting: charge.casting.clone(),
                familiar: target.into(),
                seconds: result.state.scene.encounter.seconds,
                unavailable: None,
            });
        result.facts.push(format!("Familiar {target} designated as toucher during casting. One existing charge is held, not duplicated. Master delivery is blocked; another master spell dissipates it. Willing and ordinary corporeal unwilling delivery use actual external familiar standard-action evidence; exceptional attack defenses and full turn tracking remain unfinished."));
        Ok(result)
    }
    pub fn synchronize_familiar_saves(
        &self,
        d: &CharacterDraft,
        target: &str,
        included_base: Option<[i32; 3]>,
        source: &str,
        native_modifiers_excluded: bool,
    ) -> Result<crate::class_play::PlayResult, String> {
        if source.trim().is_empty() || source.len() > 1000 || !native_modifiers_excluded {
            return Err("Supply a current base-component source and confirm registered save totals exclude native ability/condition and Augment Familiar adjustments".into());
        }
        let terms = self.familiar_save_terms(d, target)?;
        let saves = d
            .class_play
            .scene
            .defenses
            .get(target)
            .ok_or("Record actual familiar defense totals first")?;
        let before = [saves.fortitude, saves.reflex, saves.will];
        let included = match included_base {
            Some(values) if values.iter().all(|value| (0..=1000).contains(value)) => values,
            Some(_) => {
                return Err("Included base save components must be between 0 and 1000".into())
            }
            None => {
                let binding=d.class_play.companions.familiar_base_save_bindings.get(target).ok_or("First synchronization requires all three actually included base-save components")?;
                if binding.master != terms.master
                    || binding.save_totals != before
                    || binding.source.trim().is_empty()
                {
                    return Err("Registered familiar save components changed; re-establish all three included bases with a current source rather than reuse a stale binding".into());
                }
                binding.included_base
            }
        };
        let mut after = [0; 3];
        for index in 0..3 {
            after[index] = before[index]
                .checked_sub(included[index])
                .and_then(|value| value.checked_add(terms.selected_base[index]))
                .ok_or("Familiar save synchronization overflow")?;
        }
        let mut state = d.class_play.clone();
        let saves = state
            .scene
            .defenses
            .get_mut(target)
            .ok_or("Familiar defenses disappeared")?;
        saves.fortitude = after[0];
        saves.reflex = after[1];
        saves.will = after[2];
        // This transaction changes base saves only. An already-current typed
        // resistance baseline retains its components and follows the totals.
        if let Some(resistance) = state
            .companions
            .familiar_resistance_baselines
            .get_mut(target)
            .filter(|baseline| baseline.save_totals == before)
        {
            resistance.save_totals = after;
        }
        state.companions.familiar_base_save_bindings.insert(
            target.into(),
            pcgen_core::hexblade::FamiliarBaseSaveBinding {
                master: terms.master,
                included_base: terms.selected_base,
                save_totals: after,
                source: source.trim().into(),
            },
        );
        crate::feature_resolution::finish(state,true,vec![format!("Familiar registered saves synchronized from {before:?} to {after:?}: replaced included bases {included:?} with {:?}. Other registered modifiers and SR preserved; own current ability/condition and typed Augment Familiar adjustments remain in their native resolver paths. Repeating with the current stored binding adds no further base bonus.",terms.selected_base)])
    }
    pub fn record_familiar_master_base_saves(
        &self,
        d: &CharacterDraft,
        master: &str,
        base: [i32; 3],
        source: &str,
        base_only: bool,
    ) -> Result<crate::class_play::PlayResult, String> {
        if master == "self"
            || !d.class_play.scene.actors.contains_key(master)
            || base.iter().any(|value| !(0..=1000).contains(value))
            || source.trim().is_empty()
            || source.len() > 1000
            || !base_only
        {
            return Err("Record a separate registered master's actual base saves (0–1000), excluding ability and all other modifiers, with their source; self uses native class progression".into());
        }
        let mut state = d.class_play.clone();
        state.companions.familiar_master_base_saves.insert(
            master.into(),
            pcgen_core::hexblade::FamiliarMasterBaseSaves {
                base,
                source: source.trim().into(),
            },
        );
        crate::feature_resolution::finish(state,true,vec!["External familiar master base saves recorded separately from save totals. These do not grant the familiar the master's ability modifiers, items, feats or other bonuses.".into()])
    }
    pub fn familiar_save_terms(
        &self,
        d: &CharacterDraft,
        target: &str,
    ) -> Result<pcgen_core::hexblade::FamiliarSaveTerms, String> {
        use pcgen_core::SaveKind;
        let (master, relationship) = d
            .class_play
            .combat
            .tactics
            .encounter_familiars
            .get(target)
            .ok_or("Record the familiar relationship first")?;
        let ordinary = d.class_play.companions.ordinary_familiar_health.get(target).ok_or(
            "Establish the sourced ordinary-familiar profile before using its normal base saves",
        )?;
        if master == target
            || relationship.trim().is_empty()
            || ordinary.master != *master
            || ordinary.source.trim().is_empty()
        {
            return Err("Ordinary familiar identity and master evidence are inconsistent".into());
        }
        let master_base = if master == "self" {
            let effects = self.apply_effects(d);
            if !effects.diagnostics.is_empty() {
                return Err(effects.diagnostics.join("; "));
            }
            let values = crate::bab::derive_base_saves(self.pack(), d, &effects.variables)
                .map_err(|error| format!("Master base saves unavailable: {error}"))?;
            [
                values.get(&SaveKind::Fortitude).copied().unwrap_or(0),
                values.get(&SaveKind::Reflex).copied().unwrap_or(0),
                values.get(&SaveKind::Will).copied().unwrap_or(0),
            ]
        } else {
            let facts = d
                .class_play
                .companions
                .familiar_master_base_saves
                .get(master)
                .ok_or(
                    "Record the external master's base saves; save totals cannot replace them",
                )?;
            if facts.source.trim().is_empty() {
                return Err("External master base-save facts require a source".into());
            }
            facts.base
        };
        let familiar_base = [2, 2, 0];
        let mut selected_base = [0; 3];
        let mut own_ability_modifiers = [0; 3];
        let mut base_plus_ability = [0; 3];
        for (index, key) in ["CON", "DEX", "WIS"].iter().enumerate() {
            selected_base[index] = master_base[index].max(familiar_base[index]);
            own_ability_modifiers[index] =
                (crate::necromancy::score_for_character(d, target, key)? - 10).div_euclid(2);
            base_plus_ability[index] = selected_base[index]
                .checked_add(own_ability_modifiers[index])
                .ok_or("Familiar save bonus overflow")?;
        }
        Ok(pcgen_core::hexblade::FamiliarSaveTerms {
            master: master.clone(),
            master_base,
            familiar_base,
            selected_base,
            own_ability_modifiers,
            base_plus_ability,
        })
    }
    pub fn explain_familiar_saves(
        &self,
        d: &CharacterDraft,
        target: &str,
    ) -> Result<crate::class_play::PlayResult, String> {
        let terms = self.familiar_save_terms(d, target)?;
        let mut facts = Vec::new();
        for (index, name) in ["Fortitude", "Reflex", "Will"].iter().enumerate() {
            facts.push(format!("{target} {name}: better base max(master {}, familiar {}) = {}, plus own ability modifier {} = {} before other modifiers.",terms.master_base[index],terms.familiar_base[index],terms.selected_base[index],terms.own_ability_modifiers[index],terms.base_plus_ability[index]));
        }
        facts.push("These are calculated save terms, not replacement registered defense totals or an automatic save. The familiar does not copy the master's other bonuses; its own typed bonuses, negative levels and other conditions remain separate.".into());
        crate::feature_resolution::finish(d.class_play.clone(), true, facts)
    }
    /// SRD Familiar Basics. These terms do not replace the animal's damage,
    /// natural attack count, secondary penalties, feats or action economy.
    pub fn familiar_natural_attack_terms(
        &self,
        d: &CharacterDraft,
        target: &str,
    ) -> Result<pcgen_core::hexblade::FamiliarNaturalAttackTerms, String> {
        let (master, source) = d
            .class_play
            .combat
            .tactics
            .encounter_familiars
            .get(target)
            .ok_or("Record the sourced encounter familiar relationship")?;
        if source.trim().is_empty() || master == target {
            return Err("A distinct familiar master with relationship evidence is required".into());
        }
        let actor = d
            .class_play
            .scene
            .actors
            .get(target)
            .ok_or("Register the familiar actor")?;
        if actor.body != pcgen_core::class_play::TargetBody::Living
            || !actor.creature_type.eq_ignore_ascii_case("magical beast")
        {
            return Err("These attack terms apply to the ordinary magical-beast familiar profile; exceptional familiar forms need their own rules".into());
        }
        let master_base_attack = if master == "self" {
            let snapshot = self.evaluate(d);
            if !snapshot.is_available() {
                return Err(snapshot.diagnostics.join("; "));
            }
            snapshot.base_attack_bonus
        } else {
            d.class_play.scene.encounter.combat.get(master).ok_or("Record the external master's actual base attack bonus, not a total attack modifier")?.base_attack_bonus
        };
        if master_base_attack < 0 {
            return Err("The master's recorded base attack bonus cannot be negative".into());
        }
        let strength_modifier =
            (crate::necromancy::score_for_character(d, target, "STR")? - 10).div_euclid(2);
        let dexterity_modifier =
            (crate::necromancy::score_for_character(d, target, "DEX")? - 10).div_euclid(2);
        let rank = *d
            .class_play
            .combat
            .tactics
            .actor_size_categories
            .get(target)
            .ok_or(
                "Record the familiar's actual size category; grid space is not a size category",
            )? as usize;
        let size_modifier = *[8, 4, 2, 1, 0, -1, -2, -4, -8]
            .get(rank)
            .ok_or("Invalid familiar size category")?;
        let melee_natural_attack = master_base_attack
            .checked_add(strength_modifier.max(dexterity_modifier))
            .and_then(|value| value.checked_add(size_modifier))
            .ok_or("Familiar attack bonus overflow")?;
        Ok(pcgen_core::hexblade::FamiliarNaturalAttackTerms {
            master: master.clone(),
            master_base_attack,
            strength_modifier,
            dexterity_modifier,
            selected_ability: if dexterity_modifier > strength_modifier {
                "DEX"
            } else {
                "STR"
            }
            .into(),
            size_modifier,
            melee_natural_attack,
        })
    }
    pub fn explain_familiar_natural_attack(
        &self,
        d: &CharacterDraft,
        target: &str,
    ) -> Result<crate::class_play::PlayResult, String> {
        let terms = self.familiar_natural_attack_terms(d, target)?;
        crate::feature_resolution::finish(d.class_play.clone(),true,vec![format!("{target}: natural melee attack base {} = master {} BAB {} + greater own STR/DEX modifier {} ({}) + size {}. This calculates base terms only; no attack is made, action granted, manufactured/ranged attack modified, or damage replaced. Natural attack routines, secondary penalties and other attack modifiers remain separate.",terms.melee_natural_attack,terms.master,terms.master_base_attack,terms.strength_modifier.max(terms.dexterity_modifier),terms.selected_ability,terms.size_modifier)])
    }
    pub fn bind_hexblade_familiar_actor(
        &self,
        d: &CharacterDraft,
        actor: &str,
        source: &str,
    ) -> Result<crate::class_play::PlayResult, String> {
        if !crate::hexblade::active(d)
            || d.level_in_class("Hexblade") < 4
            || source.trim().is_empty()
            || source.len() > 500
        {
            return Err(
                "Supply an active Hexblade familiar and a bounded actor identity source".into(),
            );
        }
        let (index, ritual) = d
            .hexblade_familiar_rituals
            .iter()
            .enumerate()
            .rev()
            .find(|(_, ritual)| ritual.completed)
            .ok_or("Complete native familiar acquisition first")?;
        if d.companions
            .iter()
            .filter(|companion| companion.companion_type.eq_ignore_ascii_case("Familiar"))
            .count()
            != 1
        {
            return Err("Bind exactly one selected familiar across all granting classes".into());
        }
        if !d.companions.iter().any(|companion| {
            companion.companion_type.eq_ignore_ascii_case("Familiar")
                && companion
                    .race_id
                    .as_deref()
                    .is_some_and(|race| race.eq_ignore_ascii_case(&ritual.species))
        }) {
            return Err("The native acquired familiar is not currently selected".into());
        }
        if d.class_play
            .companions
            .hexblade_familiar_binding
            .as_ref()
            .is_some_and(|binding| !binding.retired || binding.ritual_index == index)
        {
            return Err("Retain the existing familiar actor binding; resolve its lifecycle before rebinding or replacement".into());
        }
        let creature = d
            .class_play
            .scene
            .actors
            .get(actor)
            .ok_or("Register the actual familiar actor")?;
        if creature.dead
            || creature.body != pcgen_core::class_play::TargetBody::Living
            || !creature.creature_type.eq_ignore_ascii_case("magical beast")
        {
            return Err("Bind a living magical-beast familiar; this operation does not convert a creature or resurrect one".into());
        }
        if d.class_play
            .combat
            .tactics
            .encounter_familiars
            .iter()
            .any(|(id, (master, _))| master == "self" && id != actor)
        {
            return Err("Another self-owned encounter familiar is already recorded".into());
        }
        let mut result = self.record_encounter_familiar(d, "self", actor, source)?;
        result.state.companions.hexblade_familiar_binding =
            Some(pcgen_core::hexblade::HexbladeFamiliarBinding {
                ritual_index: index,
                actor: actor.into(),
                source: source.trim().into(),
                class_level: d.level_in_class("Hexblade"),
                retired: false,
                death_pending: None,
            });
        result.facts.push(format!("Native ritual {index} ({}) bound to actor {actor}; actual death queues the familiar-loss Fortitude/XP transaction rather than silently dismissing the familiar.",ritual.species));
        Ok(result)
    }
    /// SRD Familiar Basics: no additional Constitution-derived HP is inferred.
    pub fn synchronize_ordinary_familiar_health(
        &self,
        d: &CharacterDraft,
        target: &str,
        source: &str,
        ordinary_confirmed: bool,
    ) -> Result<crate::class_play::PlayResult, String> {
        if !ordinary_confirmed || source.trim().is_empty() || source.len() > 1000 {
            return Err("Confirm an ordinary familiar without an HP exception and give the source; guardian/improved-familiar exceptions require separate rules".into());
        }
        let (master, relationship) = d
            .class_play
            .combat
            .tactics
            .encounter_familiars
            .get(target)
            .ok_or("Record the sourced encounter familiar relationship first")?;
        if relationship.trim().is_empty() || master == target {
            return Err("A sourced distinct familiar master is required".into());
        }
        let actor = d
            .class_play
            .scene
            .actors
            .get(target)
            .ok_or("Register the familiar")?;
        if actor.dead
            || actor.body != pcgen_core::class_play::TargetBody::Living
            || !actor.creature_type.eq_ignore_ascii_case("magical beast")
        {
            return Err("Ordinary familiar HP synchronization requires a living magical-beast familiar; this does not resurrect or convert an actor".into());
        }
        let master_hp = d
            .class_play
            .scene
            .health
            .get(master)
            .ok_or("Record the master's actual non-temporary maximum HP")?;
        let maximum = master_hp.maximum / 2;
        if maximum < 1 {
            return Err("The derived familiar maximum is below one; the current HP model cannot represent this case without a source-specific rule".into());
        }
        let mut hp=d.class_play.scene.health.get(target).cloned().ok_or("Initialize actual familiar HP before synchronizing; do not infer that an injured familiar starts at full HP")?;
        let delta = maximum
            .checked_sub(hp.maximum)
            .ok_or("Familiar HP change overflow")?;
        hp.current = hp
            .current
            .checked_add(delta)
            .ok_or("Familiar current HP overflow")?;
        hp.maximum = maximum;
        let protections = d
            .class_play
            .scene
            .protections
            .get(target)
            .cloned()
            .ok_or("Record the familiar's actual protections")?;
        let mut result = self.save_encounter_health(d, target, hp, protections)?;
        result.state.companions.ordinary_familiar_health.insert(
            target.into(),
            pcgen_core::hexblade::OrdinaryFamiliarHealth {
                master: master.clone(),
                source: source.trim().into(),
                master_maximum_at_sync: master_hp.maximum,
            },
        );
        result.facts.push(format!("Ordinary familiar maximum HP = floor({}/2) = {maximum}; master temporary HP excluded. Existing missing HP and familiar temporary HP preserved. Familiar Constitution changes do not add a second HD-based HP adjustment.",master_hp.maximum));
        Ok(result)
    }
    pub fn record_hexblade_familiar_departure(
        &self,
        d: &CharacterDraft,
        source: &str,
        actually_departed: bool,
    ) -> Result<CharacterDraft, String> {
        if crate::hexblade::active(d) || d.class_play.arcane.hexblade_fall.is_none() {
            return Err(
                "Record ex-Hexblade conversion before the ordinary animal's departure".into(),
            );
        }
        if !actually_departed || source.trim().is_empty() || source.len() > 1000 {
            return Err("Record the actual departure when possible and its source".into());
        }
        let mut result = d.clone();
        let departure=result.hexblade_familiar_departure.as_mut().ok_or("Native familiar conversion unavailable; imported or multiclass ownership needs separate resolution")?;
        if departure.departed.is_some() {
            return Err("This animal's departure is already recorded".into());
        }
        departure.departed = Some((d.class_play.scene.encounter.seconds, source.trim().into()));
        // This is not death/dismissal: no Fortitude roll, XP loss or new
        // year-and-day deadline. The ex-Hexblade still cannot gain a familiar.
        revise(result)
    }
    pub fn begin_hexblade_familiar_ritual(
        &self,
        d: &CharacterDraft,
        species: &str,
        payment_source: &str,
        materials_paid: bool,
    ) -> Result<CharacterDraft, String> {
        if d.class_play.companions.dark_companion.is_some() {
            return Err("Dark Companion replaces the Hexblade familiar grant".into());
        }
        capable(d)?;
        if d.companions
            .iter()
            .any(|companion| companion.companion_type.eq_ignore_ascii_case("Familiar"))
        {
            return Err("Only one familiar is permitted across all granting classes".into());
        }
        if let Some((index, _)) = d
            .hexblade_familiar_rituals
            .iter()
            .enumerate()
            .rev()
            .find(|(_, ritual)| ritual.completed)
        {
            let loss = d
                .hexblade_familiar_losses
                .iter()
                .rev()
                .find(|loss| loss.ritual_index == index && loss.restored.is_none())
                .ok_or("Record the previous familiar's death or dismissal before replacement")?;
            if d.class_play.scene.encounter.seconds < loss.replacement_not_before {
                return Err(format!("The year-and-day familiar replacement waiting period ends at encounter second {}",loss.replacement_not_before));
            }
        }
        if d.hexblade_familiar_rituals
            .last()
            .is_some_and(|ritual| ritual.ended.is_none())
        {
            return Err("Finish or interrupt the current familiar ritual first".into());
        }
        let species=SPECIES.iter().find(|name|name.eq_ignore_ascii_case(species.trim())).ok_or("Choose a supported ordinary familiar species; improved familiars require their own acquisition rules")?;
        if !materials_paid || payment_source.trim().is_empty() || payment_source.len() > 1000 {
            return Err("Record the actual external expenditure of 100 gp of magical materials and its transaction source; no native purse is inferred".into());
        }
        if d.hexblade_familiar_rituals
            .iter()
            .any(|ritual| ritual.material_payment_source.trim() == payment_source.trim())
        {
            return Err(
                "This material-payment transaction was already consumed by a familiar ritual"
                    .into(),
            );
        }
        let started = d.class_play.scene.encounter.seconds;
        let mut result = d.clone();
        result
            .hexblade_familiar_rituals
            .push(pcgen_core::hexblade::HexbladeFamiliarRitual {
                species: (*species).into(),
                material_payment_source: payment_source.trim().into(),
                started,
                completes_at: started.checked_add(86400).ok_or("Ritual time overflow")?,
                ended: None,
                completed: false,
            });
        revise(result)
    }
    /// Record a real loss of a familiar acquired by this native ritual path.
    /// Generic imported familiars need an acquisition-owner migration first.
    pub fn lose_hexblade_familiar(
        &self,
        d: &CharacterDraft,
        died: bool,
        fortitude_die: u32,
        event_source: &str,
        days_per_year: u32,
        calendar_source: &str,
    ) -> Result<CharacterDraft, String> {
        if d.build_history.is_some() {
            return Err(
                "Historical familiar XP loss requires ordered advancement integration".into(),
            );
        }
        let bound = d
            .class_play
            .companions
            .hexblade_familiar_binding
            .as_ref()
            .filter(|binding| !binding.retired);
        let pending = bound.and_then(|binding| binding.death_pending.as_ref());
        if (!crate::hexblade::active(d) && !(died && pending.is_some()))
            || d.level_in_class("Hexblade") < 4
            || !(1..=20).contains(&fortitude_die)
        {
            return Err("Resolve a current Hexblade familiar loss with an actual Fortitude d20; an ex-Hexblade may only resolve a death already captured before conversion".into());
        }
        if let Some(binding) = bound {
            let actor = d
                .class_play
                .scene
                .actors
                .get(&binding.actor)
                .ok_or("Bound familiar actor unavailable")?;
            if died && pending.is_none() && !actor.dead
                || !died && (actor.dead || pending.is_some())
            {
                return Err(
                    "Death/dismissal must match the bound familiar's actual captured state".into(),
                );
            }
        }
        if let Some(death) = pending {
            if death.seconds != d.class_play.scene.encounter.seconds
                || death.class_level != d.level_in_class("Hexblade")
            {
                return Err("Resolve the captured familiar-death save before advancing time or class level; historical modifier replay is not yet implemented".into());
            }
        }
        for source in [event_source, calendar_source] {
            if source.trim().is_empty() || source.len() > 1000 {
                return Err("Supply the actual loss event and campaign-calendar sources".into());
            }
        }
        if !(1..=10000).contains(&days_per_year) {
            return Err("Record the campaign calendar's days per year (1–10000)".into());
        }
        if d.hexblade_familiar_losses
            .iter()
            .any(|loss| loss.event_source.trim() == event_source.trim())
        {
            return Err("This familiar-loss event was already resolved".into());
        }
        let (index, ritual) = d
            .hexblade_familiar_rituals
            .iter()
            .enumerate()
            .rev()
            .find(|(_, ritual)| ritual.completed)
            .ok_or("A native completed familiar acquisition is required")?;
        if bound.is_some_and(|binding| binding.ritual_index != index) {
            return Err("Familiar actor binding belongs to another acquisition; reconcile identity before loss".into());
        }
        if d.hexblade_familiar_losses
            .iter()
            .rev()
            .find(|loss| loss.ritual_index == index)
            .is_some_and(|loss| loss.restored.is_none())
        {
            return Err("This familiar is already dead or dismissed".into());
        }
        let familiar_index = d
            .companions
            .iter()
            .position(|companion| {
                companion.companion_type.eq_ignore_ascii_case("Familiar")
                    && companion
                        .race_id
                        .as_deref()
                        .is_some_and(|race| race.eq_ignore_ascii_case(&ritual.species))
            })
            .ok_or("The actually acquired familiar must still be selected")?;
        if d.companions
            .iter()
            .filter(|companion| companion.companion_type.eq_ignore_ascii_case("Familiar"))
            .count()
            != 1
        {
            return Err("Resolve duplicate familiar selections before the loss event".into());
        }
        let experience_before = d
            .advancement
            .iter()
            .flat_map(|frame| &frame.lanes)
            .try_fold(0i64, |total, lane| {
                total.checked_add(i64::from(lane.experience_gained))
            })
            .ok_or("Experience overflow")?;
        if experience_before < 0 {
            return Err("Experience history totals below zero; resolve the existing ledger before familiar loss".into());
        }
        let mut facts = Vec::new();
        // This is not a spell/SLA attack: no Arcane Resistance or Mettle.
        let saved = self.effective_save(
            d,
            "self",
            pcgen_core::magic::SaveKind::Fortitude,
            15,
            Some(fortitude_die),
            &mut facts,
        )?;
        let nominal = d
            .level_in_class("Hexblade")
            .checked_mul(if saved { 100 } else { 200 })
            .ok_or("Experience loss overflow")?;
        let lost = i64::from(nominal).min(experience_before) as u32;
        let wait = (u64::from(days_per_year) + 1)
            .checked_mul(86400)
            .ok_or("Waiting period overflow")?;
        let now = d.class_play.scene.encounter.seconds;
        let mut result = d.clone();
        let lane = result
            .advancement
            .iter_mut()
            .rev()
            .find_map(|frame| frame.lanes.last_mut())
            .ok_or("An advancement XP ledger is required")?;
        lane.experience_gained = lane
            .experience_gained
            .checked_sub(i32::try_from(lost).map_err(|_| "Experience loss exceeds ledger range")?)
            .ok_or("Experience ledger overflow")?;
        result.companions.remove(familiar_index);
        let companions = &mut *result.class_play.companions;
        if let Some(binding) = companions
            .hexblade_familiar_binding
            .as_mut()
            .filter(|binding| binding.ritual_index == index)
        {
            binding.retired = true;
            result
                .class_play
                .combat
                .tactics
                .encounter_familiars
                .remove(&binding.actor);
            companions.ordinary_familiar_health.remove(&binding.actor);
        }
        result
            .hexblade_familiar_losses
            .push(pcgen_core::hexblade::HexbladeFamiliarLoss {
                ritual_index: index,
                died,
                event_source: event_source.trim().into(),
                occurred: now,
                fortitude_die,
                saved,
                save_facts: facts,
                experience_before,
                experience_lost: lost,
                replacement_not_before: now
                    .checked_add(wait)
                    .ok_or("Waiting period timestamp overflow")?,
                calendar_source: calendar_source.trim().into(),
                days_per_year,
                restored: None,
            });
        if let Some(actor) = result
            .class_play
            .companions
            .hexblade_familiar_binding
            .as_ref()
            .filter(|binding| binding.ritual_index == index && binding.retired)
            .map(|binding| binding.actor.clone())
        {
            crate::ambush::end_native_burning_links(
                &mut result.class_play,
                "self",
                &actor,
                "Hexblade",
                event_source,
            );
        }
        revise(result)
    }
    /// Import a completed resurrection of the same slain familiar. This does
    /// not cast or pay for a resurrection, refund master XP, or create a new pet.
    pub fn restore_hexblade_familiar(
        &self,
        d: &CharacterDraft,
        source: &str,
        completed: bool,
    ) -> Result<CharacterDraft, String> {
        if !crate::hexblade::active(d)
            || d.level_in_class("Hexblade") < 4
            || d.build_history.is_some()
        {
            return Err("Restoring native familiar service requires an eligible current Hexblade; historical and ex-Hexblade paths need separate resolution".into());
        }
        if !completed || source.trim().is_empty() || source.len() > 1000 {
            return Err("Record the completed actual resurrection and its source".into());
        }
        if d.companions
            .iter()
            .any(|companion| companion.companion_type.eq_ignore_ascii_case("Familiar"))
        {
            return Err("Another familiar is already selected".into());
        }
        if d.hexblade_familiar_rituals
            .last()
            .is_some_and(|ritual| ritual.ended.is_none())
        {
            return Err(
                "Interrupt the pending replacement ritual before returning the original familiar"
                    .into(),
            );
        }
        let (ritual_index, ritual) = d
            .hexblade_familiar_rituals
            .iter()
            .enumerate()
            .rev()
            .find(|(_, ritual)| ritual.completed)
            .ok_or("Native familiar acquisition unavailable")?;
        let loss_index = d
            .hexblade_familiar_losses
            .iter()
            .rposition(|loss| loss.ritual_index == ritual_index)
            .ok_or("Record the familiar's death first")?;
        let loss = &d.hexblade_familiar_losses[loss_index];
        if !loss.died || loss.restored.is_some() {
            return Err("Only the same slain, not dismissed or already restored, familiar can return by resurrection".into());
        }
        if let Some(binding) = d
            .class_play
            .companions
            .hexblade_familiar_binding
            .as_ref()
            .filter(|binding| binding.ritual_index == ritual_index)
        {
            let actor = d
                .class_play
                .scene
                .actors
                .get(&binding.actor)
                .ok_or("Restore the original bound familiar actor first")?;
            if d.class_play
                .combat
                .tactics
                .encounter_familiars
                .get(&binding.actor)
                .is_some_and(|(master, _)| master != "self")
            {
                return Err("The original actor is recorded as another master's familiar; resolve ownership rather than overwrite it".into());
            }
            if actor.dead
                || d.class_play
                    .scene
                    .health
                    .get(&binding.actor)
                    .is_none_or(|hp| hp.current <= 0)
            {
                return Err("Record the completed resurrection on the same actor with positive HP before restoring its familiar service; selection alone cannot resurrect it".into());
            }
        }
        let mut result = d.clone();
        result
            .companions
            .push(pcgen_core::character::DraftCompanion {
                companion_type: "Familiar".into(),
                master_level: 0,
                race_id: Some(ritual.species.clone()),
            });
        result.hexblade_familiar_losses[loss_index].restored =
            Some((d.class_play.scene.encounter.seconds, source.trim().into()));
        if let Some(binding) = result
            .class_play
            .companions
            .hexblade_familiar_binding
            .as_mut()
            .filter(|binding| binding.ritual_index == ritual_index)
        {
            binding.retired = false;
            binding.death_pending = None;
            binding.class_level = d.level_in_class("Hexblade");
            result.class_play.combat.tactics.encounter_familiars.insert(
                binding.actor.clone(),
                (
                    "self".into(),
                    format!("Native familiar returned: {}", source.trim()),
                ),
            );
        }
        // No familiar level/Constitution loss; no master XP reimbursement.
        revise(result)
    }
    pub fn interrupt_hexblade_familiar_ritual(
        &self,
        d: &CharacterDraft,
    ) -> Result<CharacterDraft, String> {
        let mut result = d.clone();
        let ritual = result
            .hexblade_familiar_rituals
            .last_mut()
            .filter(|ritual| ritual.ended.is_none() && !ritual.completed)
            .ok_or("No familiar ritual is in progress")?;
        ritual.ended = Some(d.class_play.scene.encounter.seconds);
        // No automatic material refund or reuse of the consumed transaction.
        revise(result)
    }
    pub fn complete_hexblade_familiar_ritual(
        &self,
        d: &CharacterDraft,
        uninterrupted: bool,
    ) -> Result<CharacterDraft, String> {
        capable(d)?;
        let ritual = d
            .hexblade_familiar_rituals
            .last()
            .filter(|ritual| ritual.ended.is_none() && !ritual.completed)
            .ok_or("Begin a familiar ritual first")?;
        if !uninterrupted || d.class_play.scene.encounter.seconds < ritual.completes_at {
            return Err("Confirm 24 elapsed uninterrupted hours of ritual work".into());
        }
        if d.companions
            .iter()
            .any(|companion| companion.companion_type.eq_ignore_ascii_case("Familiar"))
        {
            return Err(
                "Another familiar is already selected; no second familiar can be acquired".into(),
            );
        }
        let mut result = d.clone();
        result
            .companions
            .push(pcgen_core::character::DraftCompanion {
                companion_type: "Familiar".into(),
                master_level: 0,
                race_id: Some(ritual.species.clone()),
            });
        let ritual = result
            .hexblade_familiar_rituals
            .last_mut()
            .ok_or("Ritual disappeared")?;
        ritual.completed = true;
        ritual.ended = Some(d.class_play.scene.encounter.seconds);
        revise(result)
    }
}
