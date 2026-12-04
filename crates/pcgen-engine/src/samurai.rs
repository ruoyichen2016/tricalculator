//! Complete Warrior pp.8–10; Charisma-dependent features require current standing.
use crate::{class_play::PlayResult, CharacterDraft, Engine};
pub(crate) fn daisho_one_handed(
    d: &CharacterDraft,
    weapon: &pcgen_core::EquipmentDefinition,
) -> bool {
    d.level_in_class("Samurai") > 0
        && ["sword (bastard)", "bastard sword", "katana"].contains(
            &weapon
                .proficiency
                .as_deref()
                .unwrap_or(&weapon.id)
                .trim()
                .to_ascii_lowercase()
                .as_str(),
        )
}
pub(crate) fn charisma_features_active(d: &CharacterDraft) -> bool {
    d.level_in_class("Samurai") > 0
        && crate::knight_defense::lawful(d)
        && d.class_play.combat.samurai_dishonor.is_none()
}
pub(crate) fn skill_bonuses(d: &CharacterDraft) -> Vec<crate::effects::TypedBonus> {
    if d.level_in_class("Samurai") < 6 || !charisma_features_active(d) {
        return vec![];
    }
    vec![crate::effects::TypedBonus {
        target: "SKILL.Intimidate".into(),
        value: 4,
        bonus_type: None,
        stack_key: Some("Samurai Staredown".into()),
    }]
}
pub(crate) fn kiai_bonus(d: &CharacterDraft) -> i32 {
    if charisma_features_active(d) {
        d.class_play.combat.samurai_kiai_bonus.unwrap_or(0)
    } else {
        0
    }
}
pub(crate) fn consume_kiai(
    state: &mut pcgen_core::class_play::ClassPlay,
    bonus: i32,
    facts: &mut Vec<String>,
) {
    if state.combat.samurai_kiai_bonus.take().is_some() {
        facts.push(format!("Kiai Smite next attack consumed: attack +{bonus}; HP-damage bonus applies only to this hit, not later touches or non-damage effects."));
    }
}
pub(crate) fn attach_kiai_damage(
    state: &mut pcgen_core::class_play::ClassPlay,
    casting: &str,
    bonus: i32,
) {
    if let Some(event) = state.scene.cast_effects.get_mut(casting) {
        if event.hit_point_damage == Some(true) && event.damage_bounds.is_some() {
            event.attack_damage_bonus = bonus;
        }
    }
}
impl Engine {
    pub fn initialize_samurai_blade(
        &self,
        d: &CharacterDraft,
        equipment: &str,
        drawn: bool,
        daisho_confirmed: bool,
        source: &str,
    ) -> Result<PlayResult, String> {
        if d.level_in_class("Samurai") == 0
            || source.trim().is_empty()
            || source.len() > 2000
            || d.class_play
                .combat
                .samurai_blade_readiness
                .contains_key(equipment)
        {
            return Err("Initialize each Samurai blade's actual readiness once with a source; later changes require draw or sheath actions".into());
        }
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() {
            return Err(snapshot.diagnostics.join("; "));
        }
        if !snapshot.equipment.iter().any(|item| {
            item.id == equipment
                && item
                    .type_tags
                    .iter()
                    .any(|tag| tag.eq_ignore_ascii_case("Weapon"))
        }) {
            return Err("Initialize a current native equipment weapon".into());
        }
        let mut state = d.class_play.clone();
        state.combat.samurai_blade_readiness.insert(
            equipment.into(),
            pcgen_core::samurai::SamuraiBladeReadiness {
                drawn,
                daisho_confirmed,
                source: source.into(),
            },
        );
        crate::feature_resolution::finish(state,true,vec![format!("Initial blade readiness: {equipment}, drawn {drawn}, source {source}. This is a scene initialization, not a new draw trigger.")])
    }
    pub fn draw_samurai_blade(
        &self,
        d: &CharacterDraft,
        event: &str,
        equipment: &str,
        free_draw: bool,
        free_hand: bool,
        source: &str,
    ) -> Result<PlayResult, String> {
        crate::painful_strike::require_lacerate_free_hand(&d.class_play)?;
        crate::monk_actions::require_action_available(d)?;
        if d.level_in_class("Samurai") == 0
            || !free_hand
            || event.trim().is_empty()
            || event.len() > 200
            || source.trim().is_empty()
            || source.len() > 2000
            || d.class_play
                .combat
                .samurai_native_draw_events
                .contains(event)
        {
            return Err("Identify a unique blade draw with an actual free hand and source".into());
        }
        if !d
            .class_play
            .combat
            .tactics
            .reactive_actions
            .as_ref()
            .is_some_and(|turn| turn.own_turn_open)
        {
            return Err("Track the actual own turn before drawing a blade".into());
        }
        let actor = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or("Register Samurai")?;
        if actor.dead
            || actor.unconscious
            || [
                "paralyzed",
                "bound",
                "hands_bound",
                "hands_full",
                "fascinated",
            ]
            .iter()
            .any(|name| crate::combat::condition(&d.class_play, "self", name))
        {
            return Err("The Samurai cannot draw under these physical restrictions".into());
        }
        let readiness = d
            .class_play
            .combat
            .samurai_blade_readiness
            .get(equipment)
            .ok_or("Initialize actual blade readiness first")?;
        if readiness.drawn {
            return Err(
                "This blade is already drawn; redrawing cannot create another fear trigger".into(),
            );
        }
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() {
            return Err(snapshot.diagnostics.join("; "));
        }
        let weapon = snapshot
            .equipment
            .iter()
            .find(|item| {
                item.id == equipment
                    && item
                        .type_tags
                        .iter()
                        .any(|tag| tag.eq_ignore_ascii_case("Weapon"))
            })
            .ok_or("Draw a current usable weapon, not absent or melded equipment")?;
        let short = ["sword (short)", "short sword", "shortsword", "wakizashi"].contains(
            &weapon
                .proficiency
                .as_deref()
                .unwrap_or(&weapon.id)
                .trim()
                .to_ascii_lowercase()
                .as_str(),
        );
        if free_draw
            && (d.level_in_class("Samurai") < 5
                || !(daisho_one_handed(d, weapon) || short)
                || !readiness.daisho_confirmed)
        {
            return Err(
                "Iaijutsu Master grants free drawing only for katana or wakizashi at Samurai 5"
                    .into(),
            );
        }
        let mut state = d.class_play.clone();
        if !free_draw {
            crate::reactive_actions::spend_move_action(&mut state)?;
        }
        if crate::painful_strike::require_both_hands(&state, "self").is_err() {
            let hand = state
                .martial_stealth
                .lacerate_hands
                .get("self")
                .and_then(|profile| {
                    profile
                        .hands
                        .iter()
                        .find(|(hand, item)| {
                            item.is_none()
                                && !crate::painful_strike::hand_disabled(&state, "self", hand)
                        })
                        .map(|(hand, _)| hand.clone())
                })
                .ok_or("No usable empty hand remains for the drawn blade")?;
            state
                .martial_stealth
                .lacerate_hands
                .get_mut("self")
                .ok_or("Hand profile disappeared")?
                .hands
                .insert(hand, Some(equipment.into()));
        }
        state.combat.samurai_native_draw_events.insert(event.into());
        state.combat.samurai_blade_readiness.insert(
            equipment.into(),
            pcgen_core::samurai::SamuraiBladeReadiness {
                drawn: true,
                daisho_confirmed: readiness.daisho_confirmed,
                source: format!("Native draw {event}: {source}"),
            },
        );
        let mut working = d.clone();
        working.class_play = state;
        let mut result = if d.level_in_class("Samurai") >= 20 && charisma_features_active(d) {
            self.record_samurai_blade_draw(&working, event, equipment, source, true)?
        } else {
            crate::feature_resolution::finish(working.class_play, true, vec![])?
        };
        result.facts.push(format!("Native blade draw {event}: {equipment}; {} action. Readiness changed once; this does not waive actual hand occupancy. Iaijutsu Master remains available after dishonor because it is not Charisma-dependent.",if free_draw {"free (Iaijutsu Master)"} else {"move"}));
        Ok(result)
    }
    pub fn sheathe_samurai_blade(
        &self,
        d: &CharacterDraft,
        equipment: &str,
    ) -> Result<PlayResult, String> {
        crate::monk_actions::require_action_available(d)?;
        if !d
            .class_play
            .combat
            .tactics
            .reactive_actions
            .as_ref()
            .is_some_and(|turn| turn.own_turn_open)
        {
            return Err("Track the actual own turn before sheathing a blade".into());
        }
        let actor = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or("Register Samurai")?;
        if actor.dead || actor.unconscious {
            return Err("A conscious acting Samurai is required to sheathe the blade".into());
        }
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() {
            return Err(snapshot.diagnostics.join("; "));
        }
        if !snapshot.equipment.iter().any(|item| item.id == equipment)
            || crate::druid_actions::equipment_is_melded(d, equipment)
        {
            return Err("An absent or melded blade cannot be sheathed".into());
        }
        if !d
            .class_play
            .combat
            .samurai_blade_readiness
            .get(equipment)
            .is_some_and(|blade| blade.drawn)
        {
            return Err("Only an actually drawn tracked blade can be sheathed".into());
        }
        if ["paralyzed", "bound", "hands_bound", "fascinated"]
            .iter()
            .any(|name| crate::combat::condition(&d.class_play, "self", name))
        {
            return Err("The Samurai cannot sheathe under these physical restrictions".into());
        }
        let daisho_confirmed = d
            .class_play
            .combat
            .samurai_blade_readiness
            .get(equipment)
            .is_some_and(|blade| blade.daisho_confirmed);
        let mut state = d.class_play.clone();
        crate::reactive_actions::spend_move_action(&mut state)?;
        state.combat.samurai_blade_readiness.insert(
            equipment.into(),
            pcgen_core::samurai::SamuraiBladeReadiness {
                drawn: false,
                daisho_confirmed,
                source: "Native move-action sheathing".into(),
            },
        );
        crate::feature_resolution::finish(state,true,vec![format!("{equipment} sheathed: one move action. Quick Draw and Iaijutsu Master do not grant free sheathing.")])
    }
    pub fn samurai_daisho_full_attack(
        &self,
        d: &CharacterDraft,
        katana: &pcgen_core::combat::WeaponSetup,
        wakizashi: &pcgen_core::combat::WeaponSetup,
        strikes: &[pcgen_core::samurai::DaishoStrike],
        draws_and_hands_resolved: bool,
    ) -> Result<PlayResult, String> {
        crate::native_charge::require_attack_action(d)?;
        crate::monk_actions::require_action_available(d)?;
        let level = d.level_in_class("Samurai");
        if level < 2 || !draws_and_hands_resolved || strikes.is_empty() || strikes.len() > 7 {
            return Err("Two Swords as One requires Samurai 2, actual drawn daisho in both hands and a bounded full attack".into());
        }
        let katana = self.validated_melee_weapon_setup(d, katana.clone())?;
        let wakizashi = self.validated_melee_weapon_setup(d, wakizashi.clone())?;
        if [&katana.equipment, &wakizashi.equipment].iter().any(|id| {
            d.class_play
                .combat
                .samurai_blade_readiness
                .get(*id)
                .is_some_and(|blade| !blade.drawn)
        }) {
            return Err(
                "A tracked sheathed blade must actually be drawn before a daisho full attack"
                    .into(),
            );
        }
        let main = self
            .pack()
            .equipment
            .get(&katana.equipment)
            .ok_or("Unknown katana")?;
        let off = self
            .pack()
            .equipment
            .get(&wakizashi.equipment)
            .ok_or("Unknown wakizashi")?;
        let short = ["sword (short)", "short sword", "shortsword", "wakizashi"].contains(
            &off.proficiency
                .as_deref()
                .unwrap_or(&off.id)
                .trim()
                .to_ascii_lowercase()
                .as_str(),
        );
        if katana.equipment == wakizashi.equipment
            || !daisho_one_handed(d, main)
            || !short
            || katana.two_handed
            || wakizashi.two_handed
            || !(katana.masterwork
                || matches!(
                    katana.material,
                    pcgen_core::combat::WeaponMaterial::Adamantine
                )
                || katana.enhancement > 0)
            || !(wakizashi.masterwork
                || matches!(
                    wakizashi.material,
                    pcgen_core::combat::WeaponMaterial::Adamantine
                )
                || wakizashi.enhancement > 0)
        {
            return Err("Daisho requires a masterwork bastard-sword katana and masterwork short-sword wakizashi, each in one hand".into());
        }
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() {
            return Err(snapshot.diagnostics.join("; "));
        }
        if [&katana.equipment, &wakizashi.equipment].iter().any(|id| {
            !snapshot.equipment.iter().any(|item| &item.id == *id)
                || crate::druid_actions::equipment_is_melded(d, id)
        }) {
            return Err(
                "Both daisho blades must be current usable equipment, not melded or absent".into(),
            );
        }
        let main_limit = if snapshot.base_attack_bonus > 0 {
            ((snapshot.base_attack_bonus - 1) / 5 + 1).min(4) as usize
        } else {
            1
        };
        let off_limit = if level >= 16 {
            3
        } else if level >= 11 {
            2
        } else {
            1
        };
        let mut counts = [0usize; 2];
        for strike in strikes {
            let hand = usize::from(strike.off_hand);
            counts[hand] += 1;
            if counts[hand] > if hand == 0 { main_limit } else { off_limit } {
                return Err(
                    "Daisho attack count exceeds BAB or the Samurai's conditional two-weapon tier"
                        .into(),
                );
            }
        }
        let mut working = d.clone();
        crate::reactive_actions::spend_full_round_action(&mut working.class_play)?;
        let mut facts=vec!["Daisho full attack: one full-round action, -2 on both hands with the light wakizashi; conditional Two-Weapon Fighting tiers ignore feat prerequisites. Omitted attacks are forfeited. Drawing/hands were already resolved; no free draw or equipment swap is granted.".into()];
        let mut indices = [0i32; 2];
        let mut any_hit = false;
        for attack in strikes {
            let hand = usize::from(attack.off_hand);
            let penalty = 2 + 5 * indices[hand];
            indices[hand] += 1;
            let (setup, equipment) = if attack.off_hand {
                (&wakizashi, off)
            } else {
                (&katana, main)
            };
            let (state, hit, events) = self.weapon_hit_with_profile(
                &working,
                &attack.strike,
                penalty,
                false,
                setup,
                equipment,
                attack.off_hand,
                None,
            )?;
            working.class_play = state;
            any_hit |= hit;
            facts.push(format!("Daisho {} attack {}: total attack penalty -{penalty}; positive Strength damage {}.",if attack.off_hand {"off-hand"} else {"main-hand"},indices[hand],if attack.off_hand {"halved"} else {"full"}));
            facts.extend(events);
        }
        for weapon in [&katana.equipment, &wakizashi.equipment] {
            crate::weapon_finesse::close_sequence(&mut working.class_play, weapon, &mut facts);
        }
        crate::feature_resolution::finish(working.class_play, any_hit, facts)
    }
    pub fn record_samurai_prestige_permission(
        &self,
        d: &CharacterDraft,
        class_id: &str,
        source: &str,
        dm_approved: bool,
    ) -> Result<PlayResult, String> {
        if d.level_in_class("Samurai") == 0
            || !dm_approved
            || source.trim().is_empty()
            || source.len() > 4000
        {
            return Err("Record the DM's actual approval of an additional Samurai-compatible prestige class and its source".into());
        }
        let class = self
            .pack()
            .classes
            .values()
            .find(|class| class.id.eq_ignore_ascii_case(class_id))
            .ok_or("Unknown prestige class")?;
        if !class.is_prestige {
            return Err(
                "This exception applies only to a prestige class, not an ordinary base class"
                    .into(),
            );
        }
        if ["Kensai", "Knight Protector", "Dwarven Defender"]
            .iter()
            .any(|allowed| class.id.eq_ignore_ascii_case(allowed))
        {
            return Err("The original Samurai rule already exempts this prestige class".into());
        }
        if d.class_play
            .combat
            .samurai_prestige_permissions
            .keys()
            .any(|id| id.eq_ignore_ascii_case(&class.id))
        {
            return Err("Permission for this prestige class is already recorded".into());
        }
        let mut state = d.class_play.clone();
        state.combat.samurai_prestige_permissions.insert(
            class.id.clone(),
            pcgen_core::samurai::SamuraiPrestigePermission {
                source: source.into(),
                recorded_at: state.scene.encounter.seconds,
            },
        );
        crate::feature_resolution::finish(state,true,vec![format!("DM permission recorded for future Samurai-compatible {} advancement: {source}. This does not waive that class's prerequisites or remove any already acquired permanent multiclass lock.",class.id)])
    }
    pub fn record_samurai_atonement(
        &self,
        d: &CharacterDraft,
        source: &str,
        completed: bool,
        lord_offered_redemption: bool,
    ) -> Result<PlayResult, String> {
        if d.level_in_class("Samurai") == 0
            || !crate::knight_defense::lawful(d)
            || !completed
            || !lord_offered_redemption
            || source.trim().is_empty()
            || source.len() > 4000
        {
            return Err("Restore lawful alignment and record completed appropriate atonement with the lord's offered chance of redemption".into());
        }
        let mut state = d.class_play.clone();
        let dishonor = state
            .combat
            .samurai_dishonor
            .take()
            .ok_or("No recorded Samurai dishonor awaits atonement")?;
        state
            .combat
            .samurai_atonements
            .push(pcgen_core::samurai::SamuraiAtonement {
                dishonor,
                source: source.into(),
                seconds: state.scene.encounter.seconds,
            });
        crate::feature_resolution::finish(state,true,vec!["Completed Samurai atonement recorded; Charisma-dependent features restored. Daily uses and the independent permanent multiclass advancement lock are unchanged. This records an externally completed ritual, not a free Atonement casting.".into()])
    }
    pub fn reconcile_samurai_edit(
        &self,
        before: &CharacterDraft,
        after: &CharacterDraft,
    ) -> Result<CharacterDraft, String> {
        let mut result = after.clone();
        if before.level_in_class("Samurai") == 0 {
            return Ok(result);
        }
        result.class_play.combat.samurai_prestige_permissions = before
            .class_play
            .combat
            .samurai_prestige_permissions
            .clone();
        if after.level_in_class("Samurai") > before.level_in_class("Samurai")
            && (before.class_play.combat.samurai_advancement_lock.is_some()
                || before.class_play.combat.samurai_dishonor.is_some()
                || !crate::knight_defense::lawful(before)
                || !crate::knight_defense::lawful(after))
        {
            return Err("Samurai advancement is unavailable while disgraced, nonlawful or permanently locked by multiclass advancement".into());
        }
        if before.class_play.combat.samurai_advancement_lock.is_some() {
            result.class_play.combat.samurai_advancement_lock =
                before.class_play.combat.samurai_advancement_lock.clone();
        }
        if before.class_play.combat.samurai_dishonor.is_some() {
            result.class_play.combat.samurai_dishonor =
                before.class_play.combat.samurai_dishonor.clone();
        }
        if crate::knight_defense::lawful(before) && !crate::knight_defense::lawful(after) {
            result
                .class_play
                .combat
                .samurai_dishonor
                .get_or_insert_with(|| {
                    "Samurai ceased to be lawful during a recorded character edit".into()
                });
            result.class_play.combat.samurai_kiai_bonus = None;
        }
        for class in self.pack().classes.values() {
            if class.id.eq_ignore_ascii_case("Samurai")
                || ["Kensai", "Knight Protector", "Dwarven Defender"]
                    .iter()
                    .any(|allowed| class.id.eq_ignore_ascii_case(allowed))
            {
                continue;
            }
            if class.is_prestige
                && before
                    .class_play
                    .combat
                    .samurai_prestige_permissions
                    .keys()
                    .any(|id| id.eq_ignore_ascii_case(&class.id))
            {
                continue;
            }
            if after.level_in_class(&class.id) > before.level_in_class(&class.id) {
                if after.level_in_class("Samurai") > before.level_in_class("Samurai") {
                    return Err("Simultaneous Samurai and nonexempt multiclass advancement needs an explicit ordered acquisition path".into());
                }
                result
                    .class_play
                    .combat
                    .samurai_advancement_lock
                    .get_or_insert_with(|| {
                        format!("Advanced {} after acquiring Samurai", class.id)
                    });
            }
        }
        Ok(result)
    }
    pub fn record_samurai_blade_draw(
        &self,
        d: &CharacterDraft,
        event: &str,
        equipment: &str,
        source: &str,
        actual_blade_draw_completed: bool,
    ) -> Result<PlayResult, String> {
        crate::monk_actions::require_action_available(d)?;
        if d.level_in_class("Samurai") < 20 || !charisma_features_active(d) {
            return Err("Frightful Presence requires honorable Samurai 20".into());
        }
        if !actual_blade_draw_completed
            || event.trim().is_empty()
            || event.len() > 200
            || source.trim().is_empty()
            || source.len() > 2000
            || d.class_play.combat.samurai_blade_draws.contains_key(event)
            || d.class_play
                .scene
                .frightful_presence_events
                .contains_key(event)
        {
            return Err("Identify a unique actual completed blade draw and its source/action resolution; drawing is not granted by this operation".into());
        }
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() {
            return Err(snapshot.diagnostics.join("; "));
        }
        if !snapshot.equipment.iter().any(|item| {
            item.id == equipment
                && item
                    .type_tags
                    .iter()
                    .any(|tag| tag.eq_ignore_ascii_case("Weapon"))
        }) {
            return Err("The drawn blade must be a current native equipment weapon; blade identity and completed drawing are source facts".into());
        }
        let actor = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or("Register Samurai")?;
        if actor.dead
            || actor.unconscious
            || crate::combat::condition(&d.class_play, "self", "paralyzed")
        {
            return Err("The Samurai must be able to draw the blade".into());
        }
        let charisma =
            (*snapshot.stats.get("CHA").ok_or("Charisma unavailable")? - 10).div_euclid(2);
        let mut recipients = std::collections::BTreeMap::new();
        for (id, target) in &d.class_play.scene.actors {
            if id == "self"
                || target.allied
                || target.dead
                || crate::targeting::distance(actor, target) > 30
                || crate::monk_actions::actor_plane(&d.class_play, id)
                    != crate::monk_actions::actor_plane(&d.class_play, "self")
            {
                continue;
            }
            let hd = d
                .class_play
                .scene
                .encounter
                .combat
                .get(id)
                .ok_or("Record HD for each opponent in the draw's 30-foot radius")?
                .hit_dice;
            recipients.insert(id.clone(), hd);
        }
        let mut state = d.class_play.clone();
        let dc = 20 + charisma;
        state.combat.samurai_blade_draws.insert(
            event.into(),
            pcgen_core::samurai::SamuraiBladeDraw {
                equipment: equipment.into(),
                source: source.into(),
                seconds: state.scene.encounter.seconds,
                dc,
                next_resolution_revision: Some(
                    state
                        .revision
                        .checked_add(1)
                        .ok_or("Draw event revision overflow")?,
                ),
                recipients,
            },
        );
        crate::feature_resolution::finish(state,true,vec![format!("Samurai blade draw {event}: original DC {dc}, recipient HD and 30-foot set frozen. Resolve recipients in this encounter second. Drawing action, hands and blade identity were completed externally: {source}. No additional action or daily use is charged.")])
    }
    pub fn resolve_samurai_frightful_presence(
        &self,
        d: &CharacterDraft,
        event: &str,
        target: &str,
        save_die: Option<u32>,
        duration_dice: [u32; 4],
    ) -> Result<PlayResult, String> {
        let draw = d
            .class_play
            .combat
            .samurai_blade_draws
            .get(event)
            .ok_or("Record the actual Samurai blade-draw trigger first")?;
        if draw.seconds != d.class_play.scene.encounter.seconds
            || draw.next_resolution_revision != Some(d.class_play.revision)
        {
            return Err("Resolve this draw's recipients consecutively in its encounter second, before another committed action; old triggers cannot be banked".into());
        }
        let hd = *draw
            .recipients
            .get(target)
            .ok_or("Target was not an opponent in the frozen 30-foot draw radius")?;
        if hd >= 20 {
            let mut state = d.class_play.clone();
            let entry = state
                .scene
                .frightful_presence_events
                .entry(event.into())
                .or_insert_with(|| pcgen_core::fear::FrightfulPresenceEvent {
                    origin: "self".into(),
                    recipients: Default::default(),
                });
            if !entry.recipients.insert(target.into()) {
                return Err("This draw already resolved the recipient".into());
            }
            let mut result=crate::feature_resolution::finish(state,true,vec![format!("{target}: {hd} HD; immune to Samurai Frightful Presence at 20+ HD. No save or duration dice used.")])?;
            if let Some(draw) = result.state.combat.samurai_blade_draws.get_mut(event) {
                draw.next_resolution_revision = Some(result.state.revision);
            }
            return Ok(result);
        }
        if duration_dice.iter().any(|die| !(1..=6).contains(die)) {
            return Err("Supply the four actual duration d6 results".into());
        }
        let request = pcgen_core::fear::FrightfulPresenceRequest {
            event: event.into(),
            origin: "self".into(),
            target: target.into(),
            source: format!("Complete Warrior Samurai blade draw: {}", draw.source),
            trigger_and_eligibility_confirmed: true,
            radius_feet: 30,
            dc: draw.dc,
            save_die,
            failed_condition: (if hd <= 4 { "panicked" } else { "shaken" }).into(),
            duration_rounds: duration_dice.iter().sum(),
        };
        let mut result = self.resolve_external_frightful_presence(d, &request)?;
        if let Some(draw) = result.state.combat.samurai_blade_draws.get_mut(event) {
            draw.next_resolution_revision = Some(result.state.revision);
        }
        if let Some(first) = result.facts.first_mut() {
            *first=format!("Native Samurai Frightful Presence from draw {event}, blade {}, frozen HD {hd}, DC {}. Draw action resolved separately; no new action or use.",draw.equipment,draw.dc);
        }
        Ok(result)
    }
    pub fn resolve_samurai_staredown(
        &self,
        d: &CharacterDraft,
        intimidate_die: u32,
        mass: bool,
        use_move: bool,
        opponents: &[pcgen_core::samurai::StaredownOpponent],
    ) -> Result<PlayResult, String> {
        crate::native_charge::require_ordinary_action(d)?;
        crate::monk_actions::require_action_available(d)?;
        let level = d.level_in_class("Samurai");
        if level < 6 || !charisma_features_active(d) || mass && level < 10 || use_move && level < 14
        {
            return Err("Staredown requires honorable Samurai 6; mass use requires 10, move-action use requires 14".into());
        }
        if opponents.is_empty() || opponents.len() > 100 || !mass && opponents.len() != 1 {
            return Err("Supply one opponent, or all opponents for a bounded mass attempt".into());
        }
        let actor = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or("Register Samurai")?;
        if actor.dead
            || actor.unconscious
            || crate::bard::fascinated(d, "self")
            || crate::combat::condition(&d.class_play, "self", "paralyzed")
        {
            return Err("The Samurai must be able to act and present the staredown".into());
        }
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() {
            return Err(snapshot.diagnostics.join("; "));
        }
        let base_total = self.skill_check_total(d, "Intimidate", Some(intimidate_die), true)?;
        let base_modifier = base_total - i64::from(intimidate_die);
        let mut seen = std::collections::BTreeSet::new();
        let mut affected = Vec::new();
        let mut facts = Vec::new();
        for opponent in opponents {
            if !seen.insert(opponent.target.clone())
                || opponent.target == "self"
                || !(1..=20).contains(&opponent.level_die)
                || opponent.fear_save_modifier.unsigned_abs() > 1000
                || opponent.source.trim().is_empty()
                || opponent.source.len() > 2000
            {
                return Err("Supply distinct opponents with bounded modified-level-check facts and a source".into());
            }
            let target = d
                .class_play
                .scene
                .actors
                .get(&opponent.target)
                .ok_or("Register each opponent")?;
            let distance = crate::targeting::distance(actor, target);
            if target.allied
                || target.dead
                || !matches!(
                    target.path,
                    pcgen_core::class_play::TargetPath::Clear
                        | pcgen_core::class_play::TargetPath::Obscured
                )
                || mass && distance > 30
                || !mass && (!opponent.threatened_in_melee || distance > actor.touch_reach_feet)
            {
                return Err("Staredown requires visible opponents; ordinary use requires actual melee threat and mass use is limited to 30 feet".into());
            }
            if !opponent.can_see_samurai || crate::combat::blinded(&d.class_play, &opponent.target)
            {
                if !mass {
                    return Err(
                        "The ordinary demoralize opponent must be able to see the Samurai".into(),
                    );
                }
                facts.push(format!(
                    "{} cannot see the Samurai and is unaffected",
                    opponent.target
                ));
                continue;
            }
            crate::monk_actions::require_same_plane(&d.class_play, "self", &opponent.target)?;
            let combat = d
                .class_play
                .scene
                .encounter
                .combat
                .get(&opponent.target)
                .ok_or("Record opponent HD, intelligence and fear immunity")?;
            if combat.fear_immune
                || combat.intelligence == 0
                || crate::paladin::fear_immune(d, &opponent.target)
                || crate::combat::immune(
                    &d.class_play,
                    &opponent.target,
                    pcgen_core::class_play::BodyImmunity::MindAffecting,
                )
            {
                facts.push(format!(
                    "{}: immune to intimidation; no opposed result used",
                    opponent.target
                ));
                continue;
            }
            let size = *d
                .class_play
                .combat
                .tactics
                .actor_size_categories
                .get(&opponent.target)
                .ok_or("Record opponent's actual size category")? as i64;
            let modifier = base_modifier + 4 * (snapshot.size_rank as i64 - size);
            let total = i64::from(intimidate_die) + modifier;
            let wisdom = (crate::necromancy::score(&d.class_play, &opponent.target, "WIS")? - 10)
                .div_euclid(2)
                .max(0);
            let opposing_modifier = i64::from(combat.hit_dice)
                + i64::from(wisdom)
                + i64::from(opponent.fear_save_modifier);
            let opposing = i64::from(opponent.level_die) + opposing_modifier;
            if total == opposing && modifier == opposing_modifier {
                return Err("Opposed totals and modifiers tie; reroll the checks before committing this action".into());
            }
            let won = total > opposing || total == opposing && modifier > opposing_modifier;
            if won {
                affected.push(opponent.target.clone());
            }
            facts.push(format!("{}: Intimidate {intimidate_die}+{modifier}={total}, opposed level check {}+{opposing_modifier}={opposing}; demoralized {won}. Fear-specific modifiers from {}",opponent.target,opponent.level_die,opponent.source));
        }
        if mass
            && d.class_play.scene.actors.iter().any(|(id, target)| {
                id != "self"
                    && !target.allied
                    && !target.dead
                    && matches!(
                        target.path,
                        pcgen_core::class_play::TargetPath::Clear
                            | pcgen_core::class_play::TargetPath::Obscured
                    )
                    && crate::monk_actions::actor_plane(&d.class_play, id)
                        == crate::monk_actions::actor_plane(&d.class_play, "self")
                    && crate::targeting::distance(actor, target) <= 30
                    && !seen.contains(id)
            })
        {
            return Err("Mass Staredown must include every visible opponent within 30 feet; provide facts for omitted opponents".into());
        }
        let mut state = d.class_play.clone();
        if use_move {
            crate::reactive_actions::spend_move_action(&mut state)?;
        } else {
            crate::reactive_actions::spend_standard_action(&mut state)?;
        }
        for target in &affected {
            crate::fear::apply_cumulative_fear(
                &mut state,
                "Samurai Staredown",
                target,
                "shaken",
                6,
            );
            facts.push(format!("{target}: effective cumulative fear severity {} (1 shaken, 2 frightened, 3 panicked); the base Staredown contribution lasts one round.",crate::fear::effective_severity(&state,target)));
        }
        facts.push(format!("One {} action spent; {} opponent(s) shaken for one round. This is an opposed skill/level check, not a Will save; natural 1/20 are not automatic outcomes.",if use_move {"move"} else {"standard"},affected.len()));
        crate::feature_resolution::finish(state, !affected.is_empty(), facts)
    }
    pub fn activate_samurai_kiai(&self, d: &CharacterDraft) -> Result<PlayResult, String> {
        crate::monk_actions::require_action_available(d)?;
        if d.level_in_class("Samurai") < 3 || !charisma_features_active(d) {
            return Err(
                "Kiai Smite requires Samurai 3 and current lawful, honorable standing".into(),
            );
        }
        let actor = d
            .class_play
            .scene
            .actors
            .get("self")
            .ok_or("Register self before shouting")?;
        if actor.dead
            || actor.unconscious
            || ["silenced", "gagged", "paralyzed", "fascinated"]
                .iter()
                .any(|name| crate::combat::condition(&d.class_play, "self", name))
        {
            return Err("A conscious Samurai must be able to give the great cry".into());
        }
        if d.class_play.combat.samurai_kiai_bonus.is_some() {
            return Err(
                "Resolve the existing Kiai-empowered next attack before shouting again".into(),
            );
        }
        if !d
            .class_play
            .combat
            .tactics
            .reactive_actions
            .as_ref()
            .is_some_and(|turn| turn.own_turn_open)
        {
            return Err(
                "Track the Samurai's actual own turn before taking this free action".into(),
            );
        }
        let turn = d
            .class_play
            .combat
            .tactics
            .reactive_actions
            .as_ref()
            .ok_or("Restore actual own-turn tracking")?
            .turn;
        if d.class_play.combat.samurai_kiai_turn == Some(turn) {
            return Err("Complete Warrior errata permits at most one Kiai Smite in any given round; consuming the next-attack bonus does not refresh that limit".into());
        }
        let level = d.level_in_class("Samurai");
        let capacity = if level >= 17 {
            4
        } else if level >= 12 {
            3
        } else if level >= 7 {
            2
        } else {
            1
        };
        let used = d
            .class_play
            .scene
            .resources
            .daily
            .get("samurai_kiai_smite")
            .copied()
            .unwrap_or(0);
        if used >= capacity {
            return Err("No Kiai Smite daily uses remain".into());
        }
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() {
            return Err(snapshot.diagnostics.join("; "));
        }
        let bonus =
            ((*snapshot.stats.get("CHA").ok_or("Charisma unavailable")? - 10).div_euclid(2)).max(1);
        let mut state = d.class_play.clone();
        state.combat.samurai_kiai_bonus = Some(bonus);
        state.combat.samurai_kiai_turn = Some(turn);
        state
            .scene
            .resources
            .daily
            .insert("samurai_kiai_smite".into(), used + 1);
        crate::feature_resolution::finish(state,true,vec![format!("Kiai Smite: free-action great cry; use {}/{capacity} spent. Next attack and damage gain +{bonus}; a miss spends the pending attack benefit. This extraordinary feature is not an alignment-targeted Paladin smite.",used+1)])
    }
    pub fn record_samurai_dishonor(
        &self,
        d: &CharacterDraft,
        source: &str,
    ) -> Result<PlayResult, String> {
        if d.level_in_class("Samurai") == 0 || source.trim().is_empty() || source.len() > 2000 {
            return Err("Identify a Samurai's actual grave breach of bushido; minor embarrassment is insufficient".into());
        }
        if d.class_play.combat.samurai_dishonor.is_some() {
            return Err("An unresolved grave dishonor is already recorded".into());
        }
        let mut state = d.class_play.clone();
        state.combat.samurai_dishonor = Some(source.into());
        crate::feature_resolution::finish(state,true,vec![format!("Grave Samurai dishonor recorded: {source}. Charisma-dependent class features are unavailable; other Samurai features are retained. Atonement and advancement eligibility require their own implementation.")])
    }
}
