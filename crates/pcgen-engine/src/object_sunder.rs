//! PHB/SRD Sunder; CPsi p.12 Destruction affects this attack's hardness only.
use crate::{class_play::PlayResult, CharacterDraft, Engine};
use pcgen_core::{class_play::TargetPath, combat::WeaponMaterial, sunder::*};

fn source(value: &str) -> bool {
    !value.trim().is_empty() && value.len() <= 4000
}
fn require_actual_held_object(
    state: &pcgen_core::class_play::ClassPlay,
    id: &str,
    object: &SunderObject,
) -> Result<(), String> {
    if !matches!(
        object.kind,
        SunderObjectKind::HeldWeapon | SunderObjectKind::HeldShield
    ) {
        return Ok(());
    }
    if let Some(profile) = state.martial_stealth.lacerate_hands.get(&object.holder) {
        let actor = state
            .scene
            .actors
            .get(&object.holder)
            .ok_or("Register the actual object's holder")?;
        if profile.body != actor.body || profile.creature_type != actor.creature_type {
            return Err("Resolve changed hand anatomy before a held-object opposed defense".into());
        }
        if !profile.hands.iter().any(|(hand, item)| {
            !crate::painful_strike::hand_disabled(state, &object.holder, hand)
                && item.as_ref().is_some_and(|item| {
                    item == id
                        || item.eq_ignore_ascii_case(&object.name)
                        || object.equipment.as_ref() == Some(item)
                })
        }) {
            return Err("This object is no longer in a usable recorded hand; dropped/unattended objects cannot use the original holder's opposed weapon defense".into());
        }
    }
    Ok(())
}
pub(crate) fn note_attack_roll(state: &mut pcgen_core::class_play::ClassPlay) {
    if let Some(turn) = &state.combat.tactics.reactive_actions {
        state.combat.native_attack_roll_turn = Some(turn.turn);
    }
    state.psionics.lurk_solid_strike = None;
    state.psionics.lurk_mental_assault = None;
    state.psionics.lurk_ghost_touch = None;
    state.psionics.lurk_ignore_concealment = None;
    state.psionics.lurk_deceptive_strike = None;
    state.psionics.lurk_planar_attack = None;
    state.psionics.lurk_stygian = None;
    state.psionics.lurk_power_drain = None;
    state.psionics.lurk_unfocusing = None;
    state.psionics.lurk_stunning = None;
    state.psionics.lurk_synaptic = None;
    state.psionics.lurk_aligned_attack = None;
    state.psionics.lurk_sneak_undead = None;
    state.psionics.lurk_sneak_constructs = None;
    state.psionics.lurk_extra_sneak = None;
}
pub(crate) fn power_attack_penalty(d: &CharacterDraft) -> i32 {
    d.class_play
        .combat
        .power_attack_round
        .as_ref()
        .filter(|choice| {
            d.class_play
                .combat
                .tactics
                .reactive_actions
                .as_ref()
                .is_some_and(|turn| turn.turn == choice.own_turn)
        })
        .map_or(0, |choice| choice.penalty as i32)
}
pub(crate) fn power_attack_modifiers(
    engine: &Engine,
    d: &CharacterDraft,
    snapshot: &crate::CharacterSnapshot,
    weapon: &pcgen_core::EquipmentDefinition,
    two_handed: bool,
    natural_attack: bool,
) -> (i32, i32) {
    let penalty = power_attack_penalty(d);
    if penalty == 0 {
        return (0, 0);
    }
    // Losing a prerequisite cannot turn an already committed attack penalty
    // into free damage, or silently revise the round's original choice.
    if snapshot.stats.get("STR").copied().unwrap_or(0) < 13
        || !engine.pack().entities.iter().any(|entity| {
            entity.name.eq_ignore_ascii_case("Power Attack")
                && crate::effects::ability_matches_draft(engine.pack(), d, entity)
        })
    {
        return (penalty, 0);
    }
    let unarmed = weapon
        .type_tags
        .iter()
        .any(|tag| tag.eq_ignore_ascii_case("Unarmed"));
    let natural = natural_attack
        || weapon
            .type_tags
            .iter()
            .any(|tag| tag.eq_ignore_ascii_case("Natural"));
    let light = unarmed
        || natural
        || weapon
            .wield
            .as_deref()
            .is_some_and(|grip| grip.eq_ignore_ascii_case("Light"));
    (
        penalty,
        if light && !unarmed && !natural {
            0
        } else if two_handed && !light {
            2 * penalty
        } else {
            penalty
        },
    )
}
fn grip_modifier(grip: SunderGrip) -> i32 {
    match grip {
        SunderGrip::Light => -4,
        SunderGrip::OneHanded => 0,
        SunderGrip::TwoHanded => 4,
    }
}
fn size_ac(size: pcgen_core::tactics::CreatureSize) -> i32 {
    [8, 4, 2, 1, 0, -1, -2, -4, -8][size as usize]
}
fn damage_dice(profile: &str) -> Result<(usize, u32), String> {
    let (number, sides) = profile
        .trim()
        .split_once('d')
        .ok_or("Native weapon damage dice unavailable")?;
    let number = number
        .parse::<usize>()
        .map_err(|_| "Unsupported weapon dice count")?;
    let sides = sides
        .parse::<u32>()
        .map_err(|_| "Unsupported weapon die size")?;
    if !(1..=100).contains(&number) || !(2..=100).contains(&sides) {
        return Err("Unsupported weapon dice profile".into());
    }
    Ok((number, sides))
}
fn sunder_hardness(
    normal: u32,
    aura: bool,
    focus: bool,
    adamantine: bool,
    order: Option<&SunderHardnessOrder>,
) -> Result<(u32, bool, Vec<SunderHardnessStep>), String> {
    let mut applicable = Vec::new();
    if aura {
        applicable.push(SunderHardnessOperation::DestructionAura);
    }
    if focus {
        applicable.push(SunderHardnessOperation::DestructionFocus);
    }
    if adamantine {
        applicable.push(SunderHardnessOperation::Adamantine);
    }
    let operations = if let Some(order) = order {
        if !source(&order.source)
            || order.operations.len() != applicable.len()
            || applicable.iter().any(|operation| {
                order
                    .operations
                    .iter()
                    .filter(|candidate| *candidate == operation)
                    .count()
                    != 1
            })
        {
            return Err("The sourced hardness order must contain each actually applicable aura/focus/adamantine operation exactly once, with no extra operation".into());
        }
        order.operations.clone()
    } else {
        if applicable.len() > 1 {
            return Err("Combining aura halving, focus subtraction or adamantine requires an explicit sourced order; their primary texts provide no combined sequence".into());
        }
        applicable
    };
    let mut hardness = normal;
    let mut bypassed = false;
    let mut steps = Vec::new();
    for operation in operations {
        let before = hardness;
        hardness = match operation {
            SunderHardnessOperation::DestructionAura => hardness / 2,
            SunderHardnessOperation::DestructionFocus => hardness.saturating_sub(4),
            SunderHardnessOperation::Adamantine => {
                if hardness < 20 {
                    bypassed = true;
                    0
                } else {
                    hardness
                }
            }
        };
        steps.push(SunderHardnessStep {
            operation,
            before,
            after: hardness,
        });
    }
    Ok((hardness, bypassed, steps))
}

impl Engine {
    pub fn declare_power_attack(
        &self,
        d: &CharacterDraft,
        penalty: u32,
        evidence: &str,
        before_attacks: bool,
    ) -> Result<PlayResult, String> {
        crate::monk_actions::require_action_available(d)?;
        let turn = d
            .class_play
            .combat
            .tactics
            .reactive_actions
            .as_ref()
            .filter(|turn| turn.own_turn_open)
            .ok_or("Open the actual own turn before choosing Power Attack")?;
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() {
            return Err(snapshot.diagnostics.join("; "));
        }
        let feat = self.pack().entities.iter().any(|entity| {
            entity.name.eq_ignore_ascii_case("Power Attack")
                && crate::effects::ability_matches_draft(self.pack(), d, entity)
        });
        if !feat
            || snapshot.stats.get("STR").copied().unwrap_or(0) < 13
            || !before_attacks
            || !source(evidence)
            || penalty > snapshot.base_attack_bonus.max(0) as u32
            || d.class_play.combat.native_attack_roll_turn == Some(turn.turn)
            || d.class_play
                .combat
                .power_attack_round
                .as_ref()
                .is_some_and(|choice| choice.own_turn == turn.turn)
        {
            return Err("Acquire Power Attack and record one sourced choice before this turn's first attack, bounded by actual BAB; the choice cannot be revised this round".into());
        }
        let mut state = d.class_play.clone();
        state.combat.power_attack_round = Some(pcgen_core::class_play::PowerAttackRound {
            own_turn: turn.turn,
            penalty,
            source: evidence.trim().into(),
        });
        crate::feature_resolution::finish(state,true,vec![format!("Power Attack chosen before attacks: melee attack penalty {penalty}, until the next actual own turn. Unarmed/natural attacks retain the light-weapon exception; no action spent. Source: {evidence}")])
    }
    fn validate_sunder_defending_weapon(
        &self,
        weapon: &SunderDefendingWeapon,
    ) -> Result<(), String> {
        let definition = self
            .pack()
            .equipment
            .get(&weapon.equipment)
            .ok_or("Select the defender's actual native weapon identity")?;
        if definition.damage.is_none()
            || !(-1000..=1000).contains(&weapon.attack_modifier)
            || !source(&weapon.source)
        {
            return Err("Record the defender's complete current ordinary weapon attack modifier and source, excluding sunder grip and relative-size modifiers".into());
        }
        if definition
            .wield
            .as_deref()
            .is_some_and(|wield| wield.eq_ignore_ascii_case("Light"))
            && weapon.grip != SunderGrip::Light
        {
            return Err("A light defending weapon retains the light-weapon sunder category".into());
        }
        Ok(())
    }
    pub fn register_sunder_object(
        &self,
        d: &CharacterDraft,
        id: &str,
        object: SunderObject,
    ) -> Result<PlayResult, String> {
        if id.trim().is_empty()
            || id.len() > 200
            || d.class_play.combat.sunder_objects.contains_key(id)
            || object.name.trim().is_empty()
            || object.name.len() > 200
            || !source(&object.source)
            || object.hardness > 10000
            || object.maximum_hp == 0
            || object.maximum_hp > 1_000_000
            || object.current_hp > object.maximum_hp
            || !d.class_play.scene.actors.contains_key(&object.holder)
        {
            return Err("Register one new physical object identity, its actual holder, bounded normal hardness/current and maximum HP, and source evidence".into());
        }
        if let Some(equipment) = &object.equipment {
            if !self.pack().equipment.contains_key(equipment) {
                return Err("Object equipment identity is absent from the native catalog".into());
            }
        }
        match object.kind {
            SunderObjectKind::HeldWeapon | SunderObjectKind::HeldShield => {
                let weapon = object.defending_weapon.as_ref().ok_or(
                    "A held weapon or shield needs the holder's actual defending weapon profile",
                )?;
                self.validate_sunder_defending_weapon(weapon)?;
                if object.kind == SunderObjectKind::HeldWeapon
                    && object.equipment.as_deref() != Some(weapon.equipment.as_str())
                {
                    return Err(
                        "The opposed defense of a held weapon uses that same recorded weapon"
                            .into(),
                    );
                }
            }
            _ => {
                if object.defending_weapon.is_some() {
                    return Err(
                        "A carried/worn object uses object AC, not a defending weapon profile"
                            .into(),
                    );
                }
            }
        }
        let mut state = d.class_play.clone();
        state.combat.sunder_objects.insert(id.into(), object);
        crate::feature_resolution::finish(state,true,vec![format!("Registered object {id}. Its sourced normal hardness and HP include actual material, size and enhancement effects. Registration grants no attack and cannot replace an existing object's damage ledger.")])
    }
    pub fn update_sunder_defending_weapon(
        &self,
        d: &CharacterDraft,
        id: &str,
        weapon: SunderDefendingWeapon,
    ) -> Result<PlayResult, String> {
        self.validate_sunder_defending_weapon(&weapon)?;
        let object = d
            .class_play
            .combat
            .sunder_objects
            .get(id)
            .ok_or("Register the sunder object first")?;
        require_actual_held_object(&d.class_play, id, object)?;
        if !matches!(
            object.kind,
            SunderObjectKind::HeldWeapon | SunderObjectKind::HeldShield
        ) || object.current_hp == 0
        {
            return Err(
                "Only an intact held weapon or shield has an opposed weapon defense".into(),
            );
        }
        if object.kind == SunderObjectKind::HeldWeapon
            && object.equipment.as_deref() != Some(weapon.equipment.as_str())
        {
            return Err("Defend the held weapon with that same weapon identity".into());
        }
        let mut state = d.class_play.clone();
        state
            .combat
            .sunder_objects
            .get_mut(id)
            .ok_or("Object unavailable")?
            .defending_weapon = Some(weapon);
        crate::feature_resolution::finish(state,true,vec![format!("Updated {id}'s actual current defending weapon attack profile. Object HP and hardness were not reset.")])
    }
    pub fn resolve_native_sunder(
        &self,
        d: &CharacterDraft,
        r: &NativeSunderRequest,
    ) -> Result<PlayResult, String> {
        let mut destruction_mantle_sources = Vec::new();
        if crate::psionic_focus::focused(&d.class_play) {
            if crate::ardent::mantle_granted(d, "Destruction") {
                if let Some(record) = crate::ardent::granted_mantle(d, "Destruction") {
                    destruction_mantle_sources.push(SunderMantleSource {
                        class_id: "Ardent".into(),
                        acquisition_source: record.source.clone(),
                    });
                }
            }
            if crate::divine_mind::mantle_granted(d, "Destruction") {
                if let Some(record) = crate::divine_mind::granted_mantle(d, "Destruction") {
                    destruction_mantle_sources.push(SunderMantleSource {
                        class_id: "Divine Mind".into(),
                        acquisition_source: record.source.clone(),
                    });
                }
            }
        }
        let spent_focus = if let Some(declaration) = &r.destruction_focus {
            if !declaration.declared_before_roll
                || !source(&declaration.source)
                || !crate::mantle_access::acquired(d, "Destruction")
                || !crate::psionic_focus::focused(&d.class_play)
            {
                return Err("Destruction focus expenditure requires the acquired active mantle, actual native focus, and a sourced pre-roll declaration of timing that also spends focus on a miss".into());
            }
            crate::spellthief::require_supernatural_use(d, "self")?;
            d.class_play.psionics.psionic_focus.clone()
        } else {
            None
        };
        // The declaration is immutable through this attempt. BeforeAttack
        // removes focused grants before evaluating the attack; either timing
        // removes them from the damage context, including on a miss.
        let mut attack_context = d.clone();
        if r.destruction_focus
            .as_ref()
            .is_some_and(|declaration| declaration.timing == SunderFocusTiming::BeforeAttack)
        {
            attack_context.class_play.psionics.psionic_focus = None;
        }
        let mut damage_context = attack_context.clone();
        if spent_focus.is_some() {
            damage_context.class_play.psionics.psionic_focus = None;
        }
        let d = &attack_context;
        let damage_d = &damage_context;
        if !r.actual_context
            || r.event.trim().is_empty()
            || r.event.len() > 200
            || d.class_play.combat.sunder_results.contains_key(&r.event)
            || !source(&r.source)
            || !(1..=20).contains(&r.die)
            || r.tie_rerolls.len() > 100
            || r.concealment > 50
            || !r.opportunities_resolved
            || !r.weapon_effective
        {
            return Err("Identify one actual sunder attack, d20, resolved opportunity/reaction facts, effective physical weapon and bounded source evidence".into());
        }
        crate::monk_actions::require_action_available(d)?;
        crate::native_charge::require_attack_action(d)?;
        crate::combat::require_attention(d)?;
        if !d
            .class_play
            .combat
            .tactics
            .reactive_actions
            .as_ref()
            .is_some_and(|turn| turn.own_turn_open)
        {
            return Err("A native single sunder attack requires an open tracked own turn".into());
        }
        let object = d
            .class_play
            .combat
            .sunder_objects
            .get(&r.object)
            .ok_or("Register the actual object and its holder before sundering")?;
        require_actual_held_object(&d.class_play, &r.object, object)?;
        if object.current_hp == 0
            || object.kind == SunderObjectKind::WornArmor
            || object.holder == "self"
        {
            return Err(
                "Choose an intact opponent-held/carried object; worn armor cannot be sundered"
                    .into(),
            );
        }
        let attacker = d
            .class_play
            .scene
            .actors
            .get("self")
            .filter(|actor| !actor.dead && !actor.unconscious)
            .ok_or("Register capable self")?;
        let holder = d
            .class_play
            .scene
            .actors
            .get(&object.holder)
            .filter(|actor| !actor.dead)
            .ok_or("Register the object's current living holder")?;
        crate::monk_actions::require_same_plane(&d.class_play, "self", &object.holder)?;
        if crate::spirit_form::incorporeal(&d.class_play, "self")
            || crate::spirit_form::incorporeal(&d.class_play, &object.holder)
            || crate::targeting::distance(attacker, holder) > attacker.touch_reach_feet
            || !matches!(holder.path, TargetPath::Clear | TargetPath::Obscured)
            || ["paralyzed", "fascinated", "panicked", "bound"]
                .iter()
                .any(|name| crate::combat::condition(&d.class_play, "self", name))
        {
            return Err("Require a capable corporeal attacker and accessible corporeal held object within actual melee reach".into());
        }
        if crate::mantle_confusion::confused(d, "self") {
            return Err("Confusion's creature-target attack requirement needs separate adjudication before substituting an object attack".into());
        }
        let setup = self.validated_melee_weapon_setup(
            d,
            d.class_play
                .combat
                .combat_state
                .weapon
                .clone()
                .ok_or("Save the actual wielded melee weapon setup first")?,
        )?;
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() {
            return Err(snapshot.diagnostics.join("; "));
        }
        let weapon = snapshot
            .equipment
            .iter()
            .find(|weapon| weapon.id == setup.equipment)
            .ok_or("The selected sunder weapon is not current character equipment")?;
        if crate::druid_actions::equipment_is_melded(d, &setup.equipment)
            || !weapon.type_tags.iter().any(|tag| {
                tag.eq_ignore_ascii_case("Slashing") || tag.eq_ignore_ascii_case("Bludgeoning")
            })
        {
            return Err("Sunder requires an available slashing or bludgeoning melee weapon".into());
        }
        let unarmed = weapon
            .type_tags
            .iter()
            .any(|tag| tag.eq_ignore_ascii_case("Unarmed"));
        let monk_unarmed = unarmed && d.level_in_class("Monk") > 0;
        if unarmed
            && (setup.two_handed || setup.masterwork || setup.material != WeaponMaterial::Ordinary)
        {
            return Err("Native unarmed sunder uses an ordinary, non-masterwork, non-two-handed body profile; Ki Strike supplies its own current hardness trait without changing material".into());
        }
        if unarmed && !monk_unarmed
            || !unarmed
                && weapon
                    .type_tags
                    .iter()
                    .any(|tag| tag.eq_ignore_ascii_case("Natural"))
        {
            return Err("This sunder path supports manufactured weapons and Monk unarmed strikes; other natural/unarmed profiles need their own damage and proficiency rules".into());
        }
        let nonlethal = d
            .class_play
            .combat
            .tactics
            .weapon_nonlethal_modes
            .get(&setup.equipment)
            .copied()
            .unwrap_or_else(|| {
                !monk_unarmed
                    && weapon
                        .type_tags
                        .iter()
                        .any(|tag| tag.eq_ignore_ascii_case("Nonlethal"))
            });
        if nonlethal {
            return Err("Objects are immune to nonlethal damage; select a lethal weapon mode before this sunder".into());
        }
        if d.class_play.divine.pending_smite_target.is_some()
            || d.class_play.combat.tactics.rogue_sneak_attack.is_some()
            || d.class_play.combat.tactics.sudden_strike.is_some()
            || d.class_play.combat.tactics.skirmish_strike.is_some()
            || d.class_play.martial_stealth.burning_link_attack.is_some()
            || d.class_play.martial_stealth.lacerate_attack.is_some()
            || d.class_play
                .martial_stealth
                .eldritch_erosion_attack
                .is_some()
            || d.class_play.martial_stealth.hinder_attack.is_some()
            || d.class_play
                .martial_stealth
                .dazzling_strike_attack
                .is_some()
            || d.class_play.martial_stealth.ring_the_ear_attack.is_some()
            || d.class_play.martial_stealth.painful_strike_attack.is_some()
            || d.class_play.martial_stealth.weaken_heart_attack.is_some()
            || d.class_play.martial_stealth.hamper_magic_attack.is_some()
            || d.class_play.combat.tactics.steal_spell_attack.is_some()
            || d.class_play.combat.tactics.steal_sla_attack.is_some()
            || d.class_play.combat.tactics.steal_effect_attack.is_some()
            || d.class_play.combat.tactics.steal_sr_attack.is_some()
            || d.class_play.combat.tactics.steal_energy_attack.is_some()
            || d.class_play.combat.tactics.next_lucky_attack.is_some()
            || d.class_play.combat.tactics.next_melee_flank.is_some()
            || d.class_play.combat.tactics.next_blind_melee.is_some()
            || d.class_play.combat.tactics.channel.is_some()
            || d.class_play.combat.tactics.ninja_ghost_strike.is_some()
            || d.class_play
                .combat
                .tactics
                .next_poison_attack_reflex
                .is_some()
            || d.class_play
                .combat
                .tactics
                .weapon_poisons
                .contains_key(&setup.equipment)
            || d.class_play
                .psionics
                .fate_aura_pending
                .values()
                .any(|declaration| {
                    declaration.recipient == "self"
                        && matches!(
                            declaration.roll,
                            pcgen_core::magic::FateAuraRoll::MeleeAttack
                                | pcgen_core::magic::FateAuraRoll::MeleeConfirmation
                        )
                })
            || d.class_play
                .combat
                .tactics
                .flurry
                .as_ref()
                .is_some_and(|round| round.expires > d.class_play.scene.encounter.seconds)
        {
            return Err("Resolve or cancel queued creature-target precision/ambush/theft/smite, Lucky/Fate, flank/concealment, poison, Ghost Strike or channel declarations and active flurry before a separate native sunder; they cannot silently survive another actual weapon attack".into());
        }
        if crate::ninja_ghost::invisible(&d.class_play)
            || crate::combat::condition(&d.class_play, "self", "invisible")
        {
            return Err("Invisible-attacker opposed weapon/object defense interactions require their own sourced sunder path".into());
        }
        if crate::divine_mind::weapon_energy(damage_d, "self")?.is_some()
            || crate::divine_mind::focused_mantle_element(damage_d)
                == Some(pcgen_core::magic::MantleElement::Fire)
        {
            return Err("Mixed physical and mantle-energy object damage still needs packet-specific object interaction rules".into());
        }
        let improved = snapshot
            .active_abilities
            .iter()
            .any(|id| id.eq_ignore_ascii_case("improved_sunder"))
            || self.pack().entities.iter().any(|entity| {
                entity.name.eq_ignore_ascii_case("Improved Sunder")
                    && crate::effects::ability_matches_draft(self.pack(), d, entity)
            })
            || crate::mantle_access::acquired(d, "Destruction")
                && crate::psionic_focus::focused(&d.class_play);
        let effects = self.apply_effects(d);
        if !effects.diagnostics.is_empty() {
            return Err(effects.diagnostics.join("; "));
        }
        let normalized = |name: &str| name.trim().to_ascii_lowercase().replace(' ', "_");
        let proficient = monk_unarmed
            || effects.weapon_proficiencies.contains(&normalized(
                weapon.proficiency.as_deref().unwrap_or(&weapon.name),
            ))
            || effects
                .weapon_proficiencies
                .contains(&normalized(&weapon.name));
        let grip = if unarmed
            || weapon
                .wield
                .as_deref()
                .is_some_and(|wield| wield.eq_ignore_ascii_case("Light"))
        {
            SunderGrip::Light
        } else if setup.two_handed {
            SunderGrip::TwoHanded
        } else {
            SunderGrip::OneHanded
        };
        let finesse = crate::weapon_finesse::attack_delta(d, &snapshot, weapon, false)?;
        let (power_penalty, _) =
            power_attack_modifiers(self, d, &snapshot, weapon, setup.two_handed, false);
        let kiai = crate::samurai::kiai_bonus(d);
        let morale =
            crate::bard::courage_bonus(d, "self").max(crate::divine_mind::basic_aura_bonus(
                d,
                "self",
                pcgen_core::magic::DivineMindAura::Attack,
            ));
        let global: [&str; 5] = [
            "ALL",
            "COMBAT.TOHIT",
            "COMBAT.TOHIT.MELEE",
            "TOHIT",
            "TOHIT.MELEE",
        ];
        // SRD Improved Sunder explicitly grants +4 to any attack roll against
        // an object held or carried by another character, including object AC.
        let mut attack_modifier = snapshot.melee_attack
            + global
                .iter()
                .map(|key| snapshot.attack_bonuses.get(*key).copied().unwrap_or(0))
                .sum::<i32>()
            + finesse
            + kiai
            + morale
            - power_penalty
            + if improved { 4 } else { 0 }
            + setup.enhancement.max(u32::from(
                setup.masterwork || setup.material == WeaponMaterial::Adamantine,
            )) as i32
            + crate::feature_resolution::knight_code_delta(d, "self")
            + crate::paladin::mount_death_penalty(d)
            + crate::bard_greatness::attack_delta(&d.class_play, "self")
            + self
                .knight_lance_focus_bonus(d, &weapon.name)
                .max(self.favored_soul_weapon_focus_bonus(d, weapon, snapshot.base_attack_bonus))
            - if proficient { 0 } else { 4 }
            - crate::combat::attack_condition_penalty(&d.class_play, "self")
            - crate::combat::prone_melee_penalty(&d.class_play, "self");
        // Converting a normally nonlethal manufactured weapon to lethal
        // damage retains its ordinary -4 attack penalty.
        if !monk_unarmed
            && weapon
                .type_tags
                .iter()
                .any(|tag| tag.eq_ignore_ascii_case("Nonlethal"))
        {
            attack_modifier -= 4;
        }
        let mut final_die = r.die;
        let mut opposed_modifier = None;
        let mut opposed_total = None;
        let mut armor_class = None;
        let won = match object.kind {
            SunderObjectKind::HeldWeapon | SunderObjectKind::HeldShield => {
                if holder.unconscious {
                    return Err("The ordinary opposed weapon defense requires a conscious holder; helpless-object treatment needs its separate rule path".into());
                }
                let defender = object
                    .defending_weapon
                    .as_ref()
                    .ok_or("Record the actual defending weapon profile")?;
                self.validate_sunder_defending_weapon(defender)?;
                let mut other_die = r
                    .opposed_die
                    .filter(|die| (1..=20).contains(die))
                    .ok_or("Supply the actual opposing weapon d20")?;
                let size = *d
                    .class_play
                    .combat
                    .tactics
                    .actor_size_categories
                    .get(&object.holder)
                    .ok_or("Record the holder's actual creature size category")?
                    as usize;
                attack_modifier +=
                    grip_modifier(grip) + 4 * snapshot.size_rank.saturating_sub(size) as i32;
                let other = defender.attack_modifier
                    + grip_modifier(defender.grip)
                    + 4 * size.saturating_sub(snapshot.size_rank) as i32;
                let mut rerolls = r.tie_rerolls.iter();
                while i64::from(final_die) + i64::from(attack_modifier)
                    == i64::from(other_die) + i64::from(other)
                    && attack_modifier == other
                {
                    let pair=rerolls.next().ok_or("Exact opposed totals and modifiers tie; supply the next actual attacker/defender d20 pair")?;
                    if pair.iter().any(|die| !(1..=20).contains(die)) {
                        return Err("Each sunder tie-break die must be from 1 to 20".into());
                    }
                    final_die = pair[0];
                    other_die = pair[1];
                }
                if rerolls.next().is_some() {
                    return Err(
                        "Unused tie-break rolls cannot replace a resolved sunder result".into(),
                    );
                }
                let own = i64::from(final_die) + i64::from(attack_modifier);
                let opposing = i64::from(other_die) + i64::from(other);
                opposed_modifier = Some(other);
                opposed_total = Some(opposing);
                own > opposing || own == opposing && attack_modifier > other
            }
            SunderObjectKind::CarriedOrWornItem => {
                if r.opposed_die.is_some() || !r.tie_rerolls.is_empty() {
                    return Err("A carried/worn item is attacked against object AC, without an opposed weapon roll".into());
                }
                let dexterity = (crate::necromancy::score_for_character(d, &object.holder, "DEX")?
                    - 10)
                    .div_euclid(2);
                let ac = 10 + size_ac(object.size) + dexterity;
                armor_class = Some(ac);
                final_die == 20
                    || final_die != 1
                        && i64::from(final_die) + i64::from(attack_modifier) >= i64::from(ac)
            }
            SunderObjectKind::WornArmor => return Err("Worn armor cannot be sundered".into()),
        };
        let blindsight = self.scout_attack_blindsight(d, &object.holder)?;
        let concealment = r.concealment.max(
            if !blindsight
                && (crate::combat::blinded(&d.class_play, "self")
                    || crate::combat::condition(&d.class_play, &object.holder, "invisible"))
            {
                50
            } else {
                0
            },
        );
        let mut concealed = false;
        if won && concealment > 0 {
            let die = r
                .concealment_die
                .filter(|die| (1..=100).contains(die))
                .ok_or("Supply actual concealment percentile for the successful sunder attack")?;
            concealed = die <= concealment;
            if let Some(retry) = r.concealment_retry {
                let blind_fight = self.pack().entities.iter().any(|entity| {
                    entity.name.eq_ignore_ascii_case("Blind-Fight")
                        && crate::effects::ability_matches_draft(self.pack(), d, entity)
                });
                if !concealed || !blind_fight || !(1..=100).contains(&retry) {
                    return Err("A concealment reroll requires Blind-Fight and an actual failed melee concealment roll".into());
                }
                concealed = retry <= concealment;
            }
        } else if r.concealment_die.is_some() || r.concealment_retry.is_some() {
            return Err("This resolved attack does not use concealment dice".into());
        }
        let hit = won && !concealed;
        let damage_snapshot = self.evaluate(damage_d);
        if !damage_snapshot.is_available() {
            return Err(damage_snapshot.diagnostics.join("; "));
        }
        let (_, power_damage) = power_attack_modifiers(
            self,
            damage_d,
            &damage_snapshot,
            weapon,
            setup.two_handed,
            false,
        );
        let (number, sides) = if monk_unarmed {
            let (number, sides) = self
                .monk_unarmed_damage_dice(damage_d, damage_snapshot.size_rank)?
                .ok_or("Monk unarmed damage unavailable")?;
            (
                usize::try_from(number).map_err(|_| "Unarmed dice count overflow")?,
                u32::try_from(sides).map_err(|_| "Unarmed die size overflow")?,
            )
        } else {
            damage_dice(
                weapon
                    .damage
                    .as_deref()
                    .ok_or("Weapon damage profile unavailable")?,
            )?
        };
        if hit && r.damage_dice.len() != number
            || !r.damage_dice.is_empty()
                && (r.damage_dice.len() != number
                    || r.damage_dice.iter().any(|die| !(1..=sides).contains(die)))
        {
            return Err(format!("Supply the actual {number}d{sides} unmultiplied weapon damage dice for a successful sunder"));
        }
        let strength = (*damage_snapshot
            .stats
            .get("STR")
            .ok_or("Strength unavailable")?
            - 10)
            .div_euclid(2);
        let strength_damage =
            if !unarmed && setup.two_handed && grip != SunderGrip::Light && strength > 0 {
                strength * 3 / 2
            } else {
                strength
            };
        let silver = i32::from(
            setup.material == WeaponMaterial::Silver
                && weapon.type_tags.iter().any(|tag| {
                    tag.eq_ignore_ascii_case("Slashing") || tag.eq_ignore_ascii_case("Piercing")
                }),
        );
        let damage_morale =
            crate::bard::courage_bonus(damage_d, "self").max(crate::divine_mind::basic_aura_bonus(
                damage_d,
                "self",
                pcgen_core::magic::DivineMindAura::Attack,
            ));
        let solid = if crate::rogue_strike::solid_strike_active(&damage_d.class_play) {
            damage_d
                .class_play
                .psionics
                .lurk_solid_strike
                .as_ref()
                .map_or(0, |augment| augment.damage)
        } else {
            0
        };
        let damage_modifier = self.favored_soul_weapon_specialization_bonus(
            damage_d,
            weapon,
            damage_snapshot.base_attack_bonus,
        ) + strength_damage
            + power_damage
            + setup.enhancement as i32
            + damage_morale
            + crate::samurai::kiai_bonus(damage_d)
            - silver
            + solid
            + crate::dragon_aura::bonus(
                self.pack(),
                damage_d,
                "self",
                pcgen_core::dragon_aura::DraconicAura::Power,
            ) as i32
            - crate::hexblade::curse_penalty(&damage_d.class_play, "self")
            + crate::paladin::mount_death_penalty(damage_d)
            - if crate::combat::condition(&damage_d.class_play, "self", "sickened") {
                2
            } else {
                0
            };
        let rolled_damage = r.damage_dice.iter().map(|die| i64::from(*die)).sum::<i64>();
        let damage_before_hardness = if hit {
            (rolled_damage + i64::from(damage_modifier)).max(1)
        } else {
            0
        };
        let destruction = crate::divine_mind::basic_aura_bonus(
            damage_d,
            "self",
            pcgen_core::magic::DivineMindAura::Destruction,
        ) > 0;
        let ki_adamantine = monk_unarmed
            && self
                .monk_ki_strike_traits(damage_d)
                .contains(&pcgen_core::combat::WeaponTrait::Adamantine);
        let (effective_hardness, adamantine_bypassed, hardness_steps) = sunder_hardness(
            object.hardness,
            destruction,
            spent_focus.is_some(),
            setup.material == WeaponMaterial::Adamantine || ki_adamantine,
            r.hardness_order.as_ref(),
        )?;
        let hp_lost = (damage_before_hardness - i64::from(effective_hardness))
            .max(0)
            .min(i64::from(object.current_hp)) as u32;
        let remaining_hp = object.current_hp - hp_lost;
        let mut state = damage_d.class_play.clone();
        note_attack_roll(&mut state);
        crate::reactive_actions::spend_standard_action(&mut state)?;
        crate::divine_mind::consume_force_attack(&mut state, "self");
        if let Some(sequence) = state
            .combat
            .tactics
            .weapon_finesse_sequences
            .get_mut(&weapon.id)
            .filter(|sequence| !sequence.is_empty())
        {
            sequence.remove(0);
            if sequence.is_empty() {
                state
                    .combat
                    .tactics
                    .weapon_finesse_sequences
                    .remove(&weapon.id);
            }
        } else {
            state.combat.tactics.next_weapon_finesse.remove(&weapon.id);
        }
        state.combat.samurai_kiai_bonus = None;
        state
            .combat
            .sunder_objects
            .get_mut(&r.object)
            .ok_or("Object unavailable")?
            .current_hp = remaining_hp;
        state.combat.sunder_results.insert(
            r.event.clone(),
            SunderOutcome {
                monk_unarmed,
                ki_adamantine,
                damage_profile: Some((number, sides)),
                destruction_mantle_sources,
                request: r.clone(),
                seconds: state.scene.encounter.seconds,
                weapon: setup,
                object_before: object.clone(),
                attack_modifier,
                opposed_modifier,
                attack_total: i64::from(final_die) + i64::from(attack_modifier),
                opposed_total,
                armor_class,
                improved_sunder: improved,
                hit,
                rolled_damage,
                damage_modifier,
                damage_before_hardness,
                normal_hardness: object.hardness,
                effective_hardness,
                adamantine_bypassed,
                destruction_aura: if destruction {
                    damage_d.class_play.psionics.divine_mind_auras.clone()
                } else {
                    None
                },
                spent_destruction_focus: spent_focus.clone(),
                hardness_steps: hardness_steps.clone(),
                hp_lost,
                remaining_hp,
                destroyed: remaining_hp == 0,
            },
        );
        crate::feature_resolution::finish(state,hit,vec![
            format!("Sunder {} against {}: native attack modifier {attack_modifier}, hit {hit}; Improved Sunder {improved}. One actual standard action spent on success or failure. Held-weapon/shield rolls compare opposed totals, with higher-modifier ties and recorded exact-tie rerolls; carried/worn items use object AC and ordinary natural 1/20 rules.",r.event,r.object),
            format!("Physical damage {damage_before_hardness}; normal hardness {}, Destruction aura {destruction}, focus spent {}, hardness steps {hardness_steps:?}, adamantine bypass {adamantine_bypassed}, effective hardness {effective_hardness}; object loses {hp_lost} HP, {remaining_hp} remain. No critical/precision/nonlethal damage or creature DR applies. The stored normal hardness remains unchanged.",object.hardness,spent_focus.is_some()),
            format!("Monk unarmed sunder {monk_unarmed}: actual damage profile {number}d{sides}, full unarmed Strength modifier, current Ki Strike adamantine hardness eligibility {ki_adamantine}. Ki Strike grants no enhancement attack/damage bonus or manufactured material change."),
            format!("Current Power Attack: melee attack -{power_penalty}, eligible physical damage +{power_damage}; the own-turn declaration remains in force until the next tracked own turn."),
            format!("Destruction focus declaration {:?}; its predeclared expenditure applies on a hit or miss without another action or power-point payment. Focus-dependent attack benefits use the declared timing; damage and the resulting state use the post-expenditure context. Combined hardness ordering is an explicit table ruling: {:?}.",r.destruction_focus,r.hardness_order),
            format!("Complete defender attack profile, object material/enhancement values, weapon suitability, concealment and prior opportunity/reaction resolution are sourced scene facts: {}. A destroyed object cannot be sundered again; its owner's external equipment/AC/attack records still require their source-specific update.",r.source),
        ])
    }
}
