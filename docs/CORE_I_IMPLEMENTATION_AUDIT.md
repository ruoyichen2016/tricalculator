# Core I: implementation audit of the original 100 unverified feature rows

The active goal now also covers unverified class abilities in PHB II, CAd, CAr,
CC, CD, CM, CPsi, CS and CW. This document preserves the original Core I
sub-inventory; it does not narrow the expanded objective. Verification remains
deferred until the entire active implementation scope is complete.

Execution gate: all 100 original rule rows must be fully implemented before any
tests, compilation checks or audits may run. Partial implementations, summaries
and implementation notes do not satisfy this gate. Complete the remaining rules
first; defer necessary verification until the implementation batch is complete.
Do not add redundant tests or audit reports.

Audit date: 2026-10-20. This list preserves the original scope. A composite row is not complete merely because one component has evidence. The objective remains to audit every component, repair missing logic, and document implementation boundaries.

Current status: 54 original rows have partial evidence and 46 await individual audit. Across all 131 summary rows, 85 are `partial` and 46 are `not_assessed`. These counts do not certify completion. No row has been promoted to fully implemented solely because its summary was filled.

New rules use independent structured runtime data. Reference-project syntax is confined to compatibility concerns; existing imported identities do not imply that migration is complete. Working files and future additions are written in English.

## Fixed audit inventory

Unverified companion scene synchronization: sourced normal/touch AC now feed
derived companion AC together with natural-armor and Dexterity growth. An
explicit synchronization form replaces the bound Animal actor's base scores,
HD, BAB, saves, normal/touch AC and maximum HP with derived values. Existing HP
damage, temporary HP, affliction damage/drain, spell resistance and consciousness
facts are preserved. Constitution loss is recalculated against the updated base
profile. This operation does not resurrect a dead companion; resulting lethal
HP or zero Constitution remains fatal. Required scene/tactical facts and all
growth choices must exist before synchronization. Level loss and acquired feats
whose effects are not supported block synchronization. Other manually included
transient modifiers must be kept separate from replaced base totals; full skill
check and attack execution still require integration. No tests or compilation
checks were run. The active task now also includes unverified Core II abilities;
this file retains the original Core I sub-inventory without narrowing that scope.

Unverified companion feat update: sourced base feats and each new three-HD feat
selection now have independent acquisition records. The next available slot must
be selected in order, after earlier ability/skill choices are recorded. Eligibility
uses companion scores, BAB, ranks and held feats at the acquisition HD, with the
appropriate companion growth tier, not the master's statistics. Basic Boolean,
ability, BAB, HD, feat-name/type and skill-rank prerequisites are supported;
unsupported predicates and feats requiring unresolved target choices are rejected.
Duplicate feats are rejected except repeatable Toughness. Resaving a profile
preserves acquired records. New Toughness, Great Fortitude, Lightning Reflexes and
Iron Will choices update derived HP/saves. Other selected feats' effects are not
automatically executed yet, and the UI does not claim otherwise. Current loss of
prerequisites, target-choice feats, other repeatable feats and complete feat effect
execution remain pending. Source: SRD Improving Monsters / Feat Acquisition and
the selected feat's catalog source.

Unverified companion skill-allocation update: sourced base profiles now record
creature class skills and base ranks in exact half-rank units. Each bonus HD's
skill-point purchases are appended in order, using Intelligence at that HD and
requiring prior acquired ability choices to be recorded. A class-skill point
buys one rank; a cross-class point buys half a rank. Rank caps are checked at the
acquisition HD. All points for that HD must be allocated together. Previously
recorded purchases cannot be overwritten by the allocation operation or erased
by resaving the base profile. Future historical purchases remain inactive after
growth loss. Derived output shows ranks and unallocated points, with no automatic
scene-skill overwrite. Creature class-skill lists remain source inputs; feat-based
skill exceptions, retraining and additional skill-point sources remain pending.
Sources: https://www.d20srd.org/srd/improvingMonsters.htm and
https://www.d20srd.org/srd/skills/skillsSummary.htm .

Unverified companion ability-history update: each four-HD threshold above the
base creature's HD can now record one permanent +1 ability selection. Acquired
choices cannot be overwritten through the selection operation or erased by
resaving the same base profile. Choices beyond current HD remain recorded but
inactive if growth falls. Active choices update derived scores, Constitution HP
and Fortitude, Dexterity Reflex and Wisdom Will. Intelligence affects bonus-HD
skill points from its acquisition HD onward, not earlier awards. Unassigned
thresholds remain explicit. Scene values are still not overwritten. Feat/skill
allocation and interactions of unusually high animal Intelligence remain pending.
Source: https://www.d20srd.org/srd/improvingMonsters.htm#abilityScoreImprovement .

Unverified implementation update — Animal Companion: independent selection and
growth records now cover the Core I normal and alternative species lists,
aquatic-campaign restrictions and the Ranger-only manta ray option. Effective
master level stacks Druid levels with half Ranger levels once Ranger 4 is reached.
Species deductions are defined by the native roster; an adjusted level below one
is rejected. The level 1–20 growth table supplies bonus d8 HD, natural armor,
Strength/Dexterity, bonus tricks, Evasion/Devotion/Multiattack/Improved Evasion
thresholds. Native selections feed the companion snapshot and replace the legacy
Animal Companion snapshot path to avoid double application. The configuration
form records an existing companion; it does not perform an in-world acquisition.
Unverified ceremony update: replacement prayer records a start and a 24-hour
completion threshold. Beginning retires the old companion's growth snapshot;
interruption requires starting again and does not reactivate the released
companion. Completion revalidates selection eligibility and requires explicit
confirmation of uninterrupted prayer. Death/unconsciousness during a recorded
state refresh interrupts prayer. Ordinary actions and unrecorded distractions
are not automatically monitored; uninterrupted prayer remains a GM fact. Existing
companion configuration is a separate character-setup operation. Unverified trick
and Link update: native bonus tricks are appended up to growth-table capacity,
cannot be selected twice, require no training time/check, and remain preserved
when reconfiguring the same active companion. Attack all creatures requires an
additional slot after Attack; Track requires a recorded scent fact. Companion
configuration can bind a separate scene actor. Link handling/pushing works without
trained skill ranks, adds +4 to the Handle Animal total, uses DC 10/25 plus two
for recorded or supplied injury, and reports free/move action cost respectively.
Known ordinary training, command receipt, physical feasibility and unrecorded
injury remain explicit GM facts. Successful commands are reported for the
companion's next action; actual AI/movement/attack execution is not automated.
Source: https://www.d20srd.org/srd/skills/handleAnimal.htm . Remaining work includes
normal training, cross-pool attack-trick upgrades, allocation of bonus-HD feats,
skills, remaining ability-choice interactions and automatic companion actor creation,
conditional
Multiattack execution. Other classes' companion progression and epic advancement
are outside this Core I progression implementation. Sources:
https://www.d20srd.org/srd/classes/druid.htm#theDruidsAnimalCompanion and
https://www.d20srd.org/srd/classes/ranger.htm#animalCompanion . No tests,
compilation checks or completion audit have been run for these additions.

Unverified companion defense update: a bound, active native companion receives
Evasion at adjusted level 3 and Improved Evasion at 15 in the existing encounter
protection resolver. Existing helplessness, consciousness and other defense
eligibility checks remain in force. Devotion supplies up to +4 morale on Will
saves against catalog-identified Enchantment spells, subtracting unconditional
morale already present and taking the maximum with Inspire Courage rather than
adding the two morale bonuses. A separate explicit nonspell Enchantment save
form uses the same Devotion calculation; its source-effect application remains
manual. Link adds +4 to Wild Empathy against the bound companion. Companion
scene HP, protections, saves and ability scores still require recorded facts;
the growth record does not create or advance those actor facts automatically.

Unverified base-profile update: an independent sourced animal profile now records
ordinary HD/HP, scores, BAB, save totals, natural armor and individual bonus d8
rolls. Derived companion statistics add bonus HD with Constitution and minimum
one HP per new HD, three-quarter BAB advancement, good Fortitude/Reflex and poor
Will increments, Dexterity-derived Reflex changes and companion Strength/Dexterity
and natural-armor growth. Base published totals preserve existing racial/feat
components. The report separately counts new skill points, feat slots and still
unassigned four-HD ability increases. These are provisional totals until choices
are allocated; no choices are fabricated and existing scene HP is not overwritten.
Bonus HD do not automatically change companion size. Base facts require source
input rather than being inferred from a species name. Sources:
https://www.d20srd.org/srd/classes/druid.htm#bonusHD and
https://www.d20srd.org/srd/improvingMonsters.htm#abilityScoreImprovement .

Unverified Share Spells update: the ordinary casting form now offers casting on
self and sharing, or casting a Personal spell on the companion by touch instead.
Both paths validate an active bound companion, willingness, plane and initial
range; spell costs are paid once through the ordinary casting path. Sharing makes
a separate companion casting record, binds both deliveries and removes the
companion copy's creature-type filter while retaining other target restrictions.
Only ordinary spells enter this operation, not SLAs or item activations. Catalog
duration data is required to distinguish instantaneous spells. Continuing shared
effects stop irreversibly when recorded positions separate beyond five feet or
planes differ; returning does not resume them. Existing combat effects for that
delivery are removed. Personal-instead delivery requires touch at casting and
does not inherit the ongoing five-foot leash. Remaining integration includes
all noncombat buff/temporary-HP channels, touch-charge edge cases, recipient
replacement, antimagic/dispelling interactions and unsupported personal targeting
profiles. Scene movement must be recorded for range changes to be observed.
Source: https://www.d20srd.org/srd/classes/druid.htm#shareSpells .

Unverified implementation update — A Thousand Faces: native body appearance
state and form require Druid 13, natural form, a description, the same general
body type and a height change within twelve inches. Changing appearance uses a
standard-action transition with no daily resource. Disguise use supplies +10
through the skill-bonus pipeline; Wild Shape suppresses that bonus. Expiration
inherits Disguise Self's ten minutes per effective caster level, using the
default supernatural-ability caster level of total HD. The alteration is physical
and body-only, so no illusion-disbelief save is introduced and possessions/voice
are not changed. Other polymorph states, disguise opposition/task resolution,
antimagic suppression, interactions with other disguise bonuses and class-loss
conditions still require integration. Sources:
https://www.d20srd.org/srd/classes/druid.htm#aThousandFaces ,
https://www.d20srd.org/srd/spells/disguiseSelf.htm and
https://www.d20srd.org/srd/specialAbilities.htm#supernaturalAbilities .

Unverified implementation update — Wild Shape: native form facts and forms now
support class-level/size/type/HD/familiarity/template qualification, independent
normal and elemental daily pools, level-based duration, voluntary reversion,
expiry and death reversion. Normal uses progress at levels 5/6/7/10/14/18;
elemental uses progress at 16/18/20. This is a resource/state implementation,
not complete alternate-form execution. Form Strength, Dexterity and Constitution
now replace natural physical scores before rage and ability loss; original racial
physical adjustments and aging penalties are not added again. The snapshot uses
the new size and new ability modifiers for derived values while class hit-point
calculation retains natural-form Constitution. Mental scores remain unchanged.
Physical creature facts are supplied with a source by the GM, not a verified
creature catalog. Form natural armor replaces the intrinsic Natural/NaturalArmor
bonus group in normal and flat-footed AC; touch AC is unaffected. Separately typed
enhancement bonuses remain. Space and natural reach update the scene actor and
restore on voluntary, expired or death reversion, including successive forms.
Each new use heals one HP per total character level, capped at registered maximum
HP; voluntary return spends no additional use and grants no second healing.
Nonlethal recovery, unusual natural-armor modifier encodings, blocked expansion
and displacement when returning are unresolved. Native shape movement profiles
now replace racial walk/fly/swim/climb/burrow speeds in movement predicates and
snapshot derivation. Retained movement modifiers and movement-clone effects are
then applied by the existing pipeline. Positive fly speed requires a typed flight
maneuverability record. Source creature speeds remain GM-supplied facts.
Flight turns/climb/descent, movement paths, aquatic breathing and load effects
remain pending. Unverified addition: positive form climb/swim speed supplies a
+8 racial bonus to the corresponding skill through typed stacking. Skill checks
permit taking 10 while distracted when the current snapshot has the matching
positive speed. A form's aquatic subtype is added to scene subtype facts without
changing original creature type; reversion and successive forms remove only the
aquatic subtype introduced by the shape. Breathing, accelerated movement, climbing
Dexterity retention and stormy-water task handling remain separate pending paths.
Sources: https://www.d20srd.org/srd/skills/climb.htm and
https://www.d20srd.org/srd/skills/swim.htm .
Unverified natural-attack update: native form profiles now record attack counts,
primary/secondary designation, physical damage types, dice and critical profiles.
The form editor accepts four attack groups; the native request accepts up to 20.
Single and full natural-attack forms use the shared melee resolver for attack
rolls, confirmation, damage reduction, damage, massive damage and existing class
attack effects. Druid proficiency applies automatically. Secondary attacks take
-5 (-2 with active Multiattack) and half positive Strength; primary attacks use
full Strength, or 1.5 times positive Strength for a sole natural weapon. Negative
Strength modifiers remain full penalties. Each group is limited to its recorded
count within the submitted full attack, with no BAB-derived iterative attacks.
Natural attacks do not become Monk unarmed strikes. Mixed manufactured/natural
routines, enhancement spells on natural weapons, fractional/fixed damage profiles,
special attack riders, per-turn full-action enforcement and elemental bonus feats
remain pending. Source: https://www.d20srd.org/srd/specialAbilities.htm#naturalWeapons .
equipment-instance-specific exceptions,
elemental abilities/feats and prohibited-armor consequences remain pending.
Unverified equipment update: equipment present when changing form is captured in
the native shape state. Melded items are filtered from equipment resolution,
equipment entity activation, effect/prerequisite equipment views and equipment
modifier creature traits. Saved weapon attacks reject a melded weapon. Removing
the shape restores availability without rewriting the stored equip slots.
Successive shapes preserve previously melded items and meld newly carried items.
Remaining boundaries: items are identified by existing equipment names rather
than unique physical instances; Wild armor and other explicit meld exceptions,
dropping newly worn items on reversion, trigger-item identities and inventory
updates while transformed still require integration. Material/focus possession
must use original inventory rather than the filtered equipment-effect view.
Unverified casting update: anatomy facts now distinguish intelligible speech,
humanlike hands and physical spell-trigger device use. Animal forms cannot supply
ordinary speech even when a speech flag is supplied. Cast preview checks verbal
and somatic component requirements, with Silent/Still metamagic exceptions and
Natural Spell for an active feat and Wisdom 13. Missing component facts block
affected shape casting with an explicit diagnostic. Spell profiles now support a
native optional verbal-component fact; existing catalog entries still need this
fact populated. Natural Spell does not bypass spell-trigger device anatomy.
Material/focus possession and melded-component access, ordinary conversation in
animal groups, other activation methods and remaining casting paths are pending.
Source: https://www.d20srd.org/srd/feats.htm#naturalSpell .
Source: https://www.d20srd.org/srd/classes/druid.htm#wildShape and
https://www.d20srd.org/srd/specialAbilities.htm#alternateForm . No completion
status or verified row count is changed by this addition.

Unverified implementation update — Combat Reflexes: ordinary melee and channeled
opportunity attacks share the round budget, including positive Dexterity bonus
uses and the flat-footed exception. Each opportunity resolves exactly one attack
against its provoking opponent. Native event IDs prevent duplicate use within
the round; movement through multiple threatened squares by the same opponent
cannot grant multiple movement opportunities that round. Separate nonmovement
provocations remain eligible. Cover and total concealment reject opportunity
attacks before spending uses. Recorded legal five-foot steps, visible-attacker
withdrawal starting squares and successful Tumble checks reject movement
opportunities. Both attack forms collect these typed facts. The GM still supplies
provocation, cover geometry, withdrawal eligibility and Tumble outcomes;
threatened-square paths and skill rolls are not automatically adjudicated.
Rounds currently use six-second clock buckets, not individual initiative turns.
Source: SRD Combat Reflexes and Combat Statistics, Attacks of Opportunity.
These additions have not been compiled, tested or audited.

| Class | Level | Feature | Audit status |
|---|---:|---|---|
| Barbarian | 3 | Trap sense +1 | Values and boundaries verified; execution gaps remain |
| Barbarian | 6 | Trap sense +2 | Values and boundaries verified; execution gaps remain |
| Barbarian | 7 | Damage reduction 1/— | DR formulas and weapon damage integration verified; other components pending |
| Barbarian | 9 | Trap sense +3 | Values and boundaries verified; execution gaps remain |
| Barbarian | 10 | Damage reduction 2/— | DR formulas and weapon damage integration verified; other components pending |
| Barbarian | 13 | Damage reduction 3/— | DR formulas and weapon damage integration verified; other components pending |
| Barbarian | 14 | Indomitable will | Self enchantment-spell Will bonus applied during active rage |
| Barbarian | 15 | Trap sense +5 | Values and boundaries verified; execution gaps remain |
| Barbarian | 18 | Trap sense +6 | Values and boundaries verified; execution gaps remain |
| Barbarian | 19 | Damage reduction 5/— | DR formulas and weapon damage integration verified; other components pending |
| Bard | 1 | Bardic music, bardic knowledge, countersong, fascinate, inspire courage +1 | Bardic knowledge check implemented; music and other components pending |
| Bard | 3 | Inspire competence | Pending individual code and test audit |
| Bard | 6 | Suggestion | Pending individual code and test audit |
| Bard | 8 | Inspire courage +2 | Pending individual code and test audit |
| Bard | 9 | Inspire greatness | Pending individual code and test audit |
| Bard | 12 | Song of freedom | Pending individual code and test audit |
| Bard | 14 | Inspire courage +3 | Pending individual code and test audit |
| Bard | 15 | Inspire heroics | Pending individual code and test audit |
| Bard | 18 | Mass suggestion | Pending individual code and test audit |
| Bard | 20 | Inspire courage +4 | Pending individual code and test audit |
| Cleric | 1 | Turn or rebuke undead | Turning, destruction and synergy implemented; behavior and composite rules pending |
| Druid | 1 | Animal companion, nature sense, wild empathy | Ordinary Wild Empathy implemented; other components pending |
| Druid | 2 | Woodland stride | Pending individual code and test audit |
| Druid | 3 | Trackless step | Pending individual code and test audit |
| Druid | 4 | Resist nature’s lure | Source-sensitive save bonus integrated; SLA acquisition/UI and ex-class suppression pending |
| Druid | 5 | Wild shape (1/day) | Pending individual code and test audit |
| Druid | 6 | Wild shape (2/day) | Pending individual code and test audit |
| Druid | 7 | Wild shape (3/day) | Pending individual code and test audit |
| Druid | 8 | Wild shape (Large) | Pending individual code and test audit |
| Druid | 9 | Venom immunity | Class immunity checks implemented; full exposure resolution and composite features pending |
| Druid | 10 | Wild shape (4/day) | Pending individual code and test audit |
| Druid | 11 | Wild shape (Tiny) | Pending individual code and test audit |
| Druid | 12 | Wild shape (plant) | Pending individual code and test audit |
| Druid | 13 | A thousand faces | Pending individual code and test audit |
| Druid | 14 | Wild shape (5/day) | Pending individual code and test audit |
| Druid | 15 | Timeless body, wild shape (Huge) | Pending individual code and test audit |
| Druid | 16 | Wild shape (elemental 1/day) | Pending individual code and test audit |
| Druid | 18 | Wild shape (6/day, elemental 2/day) | Pending individual code and test audit |
| Druid | 20 | Wild shape (elemental 3/day, Huge elemental) | Pending individual code and test audit |
| Monk | 1 | Bonus feat, flurry of blows, unarmed strike | Unverified implementation: level-based Small/Medium/Large unarmed dice connected to melee damage and critical dice; full Strength modifier enforced. Mixed melee flurry and form added, with per-attack weapon properties (including distinct quarterstaff ends), extra attacks, iterative penalties, armor/shield/load restrictions and six-second attack penalty persistence. Weapons must already be available; hand occupancy and draws are not resolved. Ranged shuriken, external extra attacks, full action-economy enforcement and other components remain pending. Source: SRD Monk, Flurry of Blows and Unarmed Strike. |
| Monk | 2 | Bonus feat, evasion | Unverified addition: native level-2 bonus slot selects Combat Reflexes or Deflect Arrows without ordinary prerequisites or general feat expenditure. Deflect Arrows now requires a registered, uncancelled, unresolved ranged weapon hit against self from the recorded attacker. Its typed reaction enforces empty-hand/awareness/non-flat-footed facts, massive/spell-generated exclusions, no action expenditure, a six-second reuse interval and duplicate attack-ID rejection. Success cancels the same pending event, so its native damage resolver cannot apply damage. Resolved hits cannot be deflected retroactively. Incoming hit eligibility, hand occupancy and attack origin remain GM facts; automatic ranged hit generation, exact initiative round resets and other damage channels remain pending. Combat Reflexes actions still need completion. Evasion: previously verified self grants and current armor integrated. Source: https://www.d20srd.org/srd/feats.htm#deflectArrows |
| Monk | 3 | Still mind | Self enchantment-spell saves integrated; nonspell enchantments pending |
| Monk | 4 | Ki strike (magic), slow fall 20 ft. | Unverified addition: unarmed attacks gain magic DR bypass at Monk 4. Ordinary hard-surface falls implemented; special falls remain pending. |
| Monk | 5 | Purity of body | Class immunity checks implemented; full exposure resolution and composite features pending |
| Monk | 6 | Bonus feat, slow fall 30 ft. | Unverified addition: native level-6 bonus slot selects Improved Disarm or Improved Trip without ordinary prerequisites or general feat expenditure; selected entity effects join ability execution. The same native model supports Improved Grapple or Stunning Fist at level 1. Individual feat combat actions still need completion. Source: SRD Monk, Bonus Feat. Ordinary hard-surface falls implemented; special falls remain pending. |
| Monk | 8 | Slow fall 40 ft. | Ordinary hard-surface falls implemented; special falls and composite features pending |
| Monk | 9 | Improved evasion | Partial execution verified; self grants and current armor integrated |
| Monk | 10 | Ki strike (lawful), slow fall 50 ft. | Unverified addition: unarmed attacks gain lawful DR bypass at Monk 10. Ordinary hard-surface falls implemented; special falls remain pending. |
| Monk | 11 | Diamond body, greater flurry | Unverified addition: Greater Flurry adds a second highest-bonus attack to the native melee flurry routine. Same limitations as level 1 flurry. Class immunity checks implemented; full exposure resolution remains pending. Source: SRD Monk, Greater Flurry. |
| Monk | 12 | Abundant step, slow fall 60 ft. | Ordinary hard-surface falls implemented; special falls and composite features pending |
| Monk | 13 | Diamond soul | Values and boundaries verified; execution gaps remain |
| Monk | 14 | Slow fall 70 ft. | Ordinary hard-surface falls implemented; special falls and composite features pending |
| Monk | 15 | Quivering palm | Unverified native declaration spends the weekly use before attack; the next native weapon attack consumes it, including a miss, no-damage hit or attack against a different target. Eligible damaging blows establish a level-days vibration; later free-action triggering uses Fortitude DC 10 + half Monk level + Wisdom, ending that vibration on either result. Construct/ooze/plant/undead/incorporeal/critical-immunity exclusions are recorded. The SRD text does not explicitly restrict the blow to an unarmed attack. Manual external blow resolution remains factual input; other attack channels, antimagic/death-protection interactions and generic free-action scheduling remain pending. Source: https://www.d20srd.org/srd/classes/monk.htm#quiveringPalm |
| Monk | 16 | Ki strike (adamantine), slow fall 80 ft. | Unverified addition: unarmed attacks gain adamantine DR bypass at Monk 16. Object-hardness bypass remains pending. Ordinary hard-surface falls implemented; special falls remain pending. |
| Monk | 17 | Timeless body, tongue of the sun and moon | Pending individual code and test audit |
| Monk | 18 | Slow fall 90 ft. | Ordinary hard-surface falls implemented; special falls and composite features pending |
| Monk | 19 | Empty body | Pending individual code and test audit |
| Monk | 20 | Perfect self, slow fall any distance | DR formulas and weapon damage integration verified; other components pending |
| Paladin | 1 | Aura of good, detect evil, smite evil 1/day | Pending individual code and test audit |
| Paladin | 3 | Aura of courage, divine health | Class immunity checks implemented; full exposure resolution and composite features pending |
| Paladin | 4 | Turn undead | Turning, destruction and synergy implemented; behavior and composite rules pending |
| Paladin | 5 | Smite evil 2/day, special mount | Pending individual code and test audit |
| Paladin | 6 | Remove disease 1/week | Pending individual code and test audit |
| Paladin | 9 | Remove disease 2/week | Pending individual code and test audit |
| Paladin | 10 | Smite evil 3/day | Pending individual code and test audit |
| Paladin | 12 | Remove disease 3/week | Pending individual code and test audit |
| Paladin | 15 | Remove disease 4/week, smite evil 4/day | Pending individual code and test audit |
| Paladin | 18 | Remove disease 5/week | Pending individual code and test audit |
| Paladin | 20 | Smite evil 5/day | Pending individual code and test audit |
| Ranger | 1 | 1st favored enemy, Track, wild empathy | Ordinary Wild Empathy implemented; other components pending |
| Ranger | 2 | Combat style | Virtual feat grants, tiers, armor and melee planner integration verified; other actions pending |
| Ranger | 3 | Endurance | Bonus grant, armor-sleep fatigue/recovery and conditional checks implemented; hazard consequences pending |
| Ranger | 4 | Animal companion | Pending individual code and test audit |
| Ranger | 5 | 2nd favored enemy | Pending individual code and test audit |
| Ranger | 6 | Improved combat style | Virtual feat grants, tiers, armor and melee planner integration verified; other actions pending |
| Ranger | 7 | Woodland stride | Pending individual code and test audit |
| Ranger | 8 | Swift tracker | Pending individual code and test audit |
| Ranger | 9 | Evasion | Partial execution verified; self grants and current armor integrated |
| Ranger | 10 | 3rd favored enemy | Pending individual code and test audit |
| Ranger | 11 | Combat style mastery | Virtual feat grants, tiers, armor and melee planner integration verified; other actions pending |
| Ranger | 13 | Camouflage | Pending individual code and test audit |
| Ranger | 15 | 4th favored enemy | Pending individual code and test audit |
| Ranger | 17 | Hide in plain sight | Pending individual code and test audit |
| Ranger | 20 | 5th favored enemy | Pending individual code and test audit |
| Rogue | 1 | Sneak attack +1d6, trapfinding | Melee sneak-attack progression verified; general resolution and composite features pending |
| Rogue | 2 | Evasion | Partial execution verified; self grants and current armor integrated |
| Rogue | 3 | Sneak attack +2d6, trap sense +1 | Melee sneak-attack progression verified; general resolution and composite features pending |
| Rogue | 5 | Sneak attack +3d6 | Melee sneak-attack progression verified; general resolution and composite features pending |
| Rogue | 6 | Trap sense +2 | Values and boundaries verified; execution gaps remain |
| Rogue | 7 | Sneak attack +4d6 | Melee sneak-attack progression verified; general resolution and composite features pending |
| Rogue | 9 | Sneak attack +5d6, trap sense +3 | Melee sneak-attack progression verified; general resolution and composite features pending |
| Rogue | 10 | Special ability | Selection pool and Improved Evasion integration verified; other options pending |
| Rogue | 11 | Sneak attack +6d6 | Melee sneak-attack progression verified; general resolution and composite features pending |
| Rogue | 12 | Trap sense +4 | Values and boundaries verified; execution gaps remain |
| Rogue | 13 | Sneak attack +7d6, special ability | Melee sneak-attack progression verified; general resolution and composite features pending |
| Rogue | 15 | Sneak attack +8d6, trap sense +5 | Melee sneak-attack progression verified; general resolution and composite features pending |
| Rogue | 16 | Special ability | Selection pool and Improved Evasion integration verified; other options pending |
| Rogue | 17 | Sneak attack +9d6 | Melee sneak-attack progression verified; general resolution and composite features pending |
| Rogue | 18 | Trap sense +6 | Values and boundaries verified; execution gaps remain |
| Rogue | 19 | Sneak attack +10d6, special ability | Melee sneak-attack progression verified; general resolution and composite features pending |

## Evidence and remaining work

### Evasion

`encounter_health.rs::evasion_applies` now checks active paralysis as well as armor, helplessness, bound/squeezing state, unconsciousness and death. Paralysis disables Evasion; it does not automatically fail a Reflex save. `encounter_protections` merges imported Monk, Rogue, Ranger and selected Rogue Improved Evasion grants for self and checks current medium/heavy armor. Spell Reflex-half and breath resolution consume these protections. External actors still need explicit facts; other Reflex-half event paths remain unverified. Monk level 2 bonus feats are a separate component.

Evidence: `core_evasion_paralysis_breath_damage`, `core_evasion_uses_imported_grants_and_current_armor`, and `paralysis_disables_evasion_until_expiry_without_manual_flags`. Source: [SRD paralysis](https://www.d20srd.org/srd/conditionSummary.htm#paralyzed) and the class sources in the data file.

### Conditional enchantment saves

`class_spell_save_bonus` adds Still Mind's +2 against enchantment spells and Indomitable Will's +4 only to Will saves during active rage. Checks use actual active grants and the spell school, and apply only to self. Nonspell enchantment effects and automatic class reconstruction for external actors remain pending.

Evidence: `core_enchantment_save_bonuses_are_conditional` and `core_still_mind_changes_spell_save_outcome` verify level thresholds, wrong schools, other targets, expired rage, and a changed Hold Person outcome.

### Damage reduction and prerequisites

`merge_creature_traits` evaluates imported DR formulas before creating numeric reductions. Invalid or negative amounts are diagnosed. `encounter_physical_reductions` merges self's evaluated DR into weapon resolution, preserves external explicit defenses, parses supported bypass materials/alignment/damage types, and applies the greatest eligible reduction rather than adding them. Unknown bypass syntax is rejected. Barbarian milestones and Monk 20 magic bypass are tested. Other attack paths remain unverified; Monk 20 type changes and other components are separate.

The PREDR fixed-point path now evaluates formula amounts using prior state and includes active granted abilities. Tests cover thresholds, formula division, unresolved variables, inactive grants, automatic grants, and removal. This repair did not add audited rows.

Evidence: `core_class_dr_formulas_reach_encounter_rules`, DR parser unit tests, and `predicates/predr_forms.rs`. The full predicate suite previously passed 127 tests.

### Spell resistance and trap sense

`encounter_spell_defenses` merges self's evaluated spell resistance with explicit defenses using the larger value. Monk 12/13/20 and explicit higher SR are tested. Ordinary self-casting still bypasses own SR; a general incoming-caster model remains pending.

Imported TrapSenseBonus scales every three Barbarian/Rogue levels and stacks across the two classes. `DefenseRequest.trap` is a native boolean, exposed in the web defense form. It enables the bonus for self's Reflex trap saves and prevents environmental trap spells from incorrectly bypassing self SR. Mechanical trap attack dodge AC remains pending.

Evidence: `core_diamond_soul_uses_current_class_level_and_highest_sr`, `core_trap_sense_milestones_and_multiclass_stacking`, and `core_trap_reflex_bonus_and_trap_spell_resistance`. Missing required SR dice fail atomically.

### Slow fall

`environment.rs` implements wall-dependent Monk distance reduction, including unlimited reduction at level 20. Ordinary accidental hard-surface falls validate the exact number of d6 rolls, cap at 20d6, apply damage atomically, validate massive-damage dice, and disable wall assistance when unconscious, paralyzed or helpless. Weapon DR does not reduce falling damage. The web defense page exposes `hard_ground_fall`.

Evidence: `core_slow_fall_progression_and_atomic_damage` covers every milestone, wall/no-wall cases, non-Monks, invalid dice, and incapacitation. Deliberate jumps, skill checks, soft surfaces, water and nonlethal falling rules remain pending. Browser interaction has not been verified. Other abilities sharing a milestone row are not certified by this test.

### Poison and disease immunity

`class_affliction_immunity` checks actual self grants. Divine Health covers all disease origins; Purity of Body covers ordinary disease only. Venom Immunity and Diamond Body supply poison immunity. The supernatural disease touch path now consults the helper before explicit defenses.

Evidence: `core_class_affliction_immunity_respects_disease_origin` verifies class thresholds, origin distinctions and target isolation. A complete poison exposure pipeline remains absent; the helper alone is not full poison execution. Other composite-row abilities remain pending.

### Ranger combat style

Virtual grants now retain their prerequisite exemption while preserving the grant's own level/armor conditions. Ranger 2/6/11 tests use Dexterity 10 and verify both styles, correct tiers, and loss in medium armor. This repairs compatibility lowering, not the new native data format.

The incarnum planner no longer grants Two-Weapon Fighting solely from Ranger levels. Incarnum and martial planners read active grants plus independent feat selections. Gloves upgrade only an existing base feat. The Warforged Umbral fixture explicitly records `ranger_combat_style`; its previous prose-only assumption was insufficient.

Evidence: `core_ranger_styles_respect_choice_tier_and_armor`, `core_ranger_style_changes_actual_offhand_routine`, virtual-grant tests, and incarnum/martial fixture regressions. Specific archery actions and historical style-choice legality remain pending.

### Cleric and Paladin turning

`turn_undead` and `rebuke_undead` share nearest-target ordering, 60-foot range/line-of-effect checks, effective HD including turn resistance, and daily resources. Knowledge (Religion) 5 ranks grants +2 to the turning check only. Positive turning destroys targets at the required double-level threshold; otherwise it creates a 60-second turned condition. Negative turning preserves the existing command pool. The web exposes both modes.

`save_scene_actor` cancels turning when self approaches to within 10 feet. Standing still or an undead moving closer does not cancel it. Only movement endpoints are modeled, not intermediate path crossings or external turning casters.

Evidence: `core_positive_turning_and_religion_synergy`, `core_turning_ends_only_when_caster_approaches`, and 10 existing turning tests. Source: [SRD turning](https://www.d20srd.org/srd/combat/specialAttacks.htm#turnOrRebukeUndead).

Remaining: symbol possession/presentation, action budgets, forced flight/cowering, neutral Cleric permanent mode selection, dispelling/bolstering turning, and separate spell/domain components. Current turning tests do not certify these.

### Rogue sneak attack

The incarnum melee planner and milestone report previously omitted Rogue sneak dice, counting only Sneak Attack Fighter and Umbral Disciple. Both now include the Rogue progression. `core_rogue_sneak_attack_progression_and_eligibility` verifies levels 1–20 and explicit denied-Dex, flanking, precision immunity and concealment flags.

These are attack opportunities, not resolved HP damage. Automatic anatomy/vital reach, uncanny-dodge interaction, ranged distance and nonlethal restrictions remain pending. Trapfinding and special abilities in composite rows remain separate. Source: [SRD Rogue](https://www.d20srd.org/srd/classes/rogue.htm#sneakAttack).

### Rogue special abilities and Skill Mastery

The imported special-ability pool supplies 1/2/3/4 slots at levels 10/13/16/19. Explicit early selections previously escaped validation because no pool existed; a zero-capacity entry now reports overspending. `core_rogue_special_ability_pool_and_improved_evasion` verifies thresholds and selected Improved Evasion reaching encounter protections.

Skill Mastery repetition is an explicit native core rule; imported MULT metadata is not rewritten. Every acquisition still spends a slot, and Improved Evasion remains nonrepeatable. Evidence: `core_rogue_skill_mastery_is_repeatable_but_spends_each_slot`.

`CharacterDraft.skill_mastery` stores a skill array and Intelligence modifier at acquisition for each numbered slot. The selection API validates acquired slots, skill count, known skills and duplicates. Existing choices survive later Intelligence changes. Missing fields default to an empty map for older saves. Malformed records do not grant the stress exception.

Craft (Weaving) in `class_actions.rs` now permits taking 10 while threatened or distracted only when that skill is mastered. This exception does not override trained-only requirements or skill-specific prohibitions. `core_skill_mastery_choices_and_stressed_weaving` verifies selection, persistence, attribute changes, removal and the actual weaving check.

Remaining: a dedicated editing form, independent acquisition-history audit, bonus-feat replacement and execution of the other special-ability options. Legacy identities remain in the compatibility integration; new records are independently structured.

### Bardic knowledge

`bard.rs` defines native `BardicKnowledgeRequest/Result` and an execution method. An actual d20 roll is required. The check adds Bard level, current Intelligence modifier and +2 for at least 5 Knowledge (History) ranks. Natural 1/20 do not automatically determine the result. The web exposes the check; the GM supplies difficulty and lore, and success does not identify magic-item powers.

Evidence: `core_bardic_knowledge_uses_ranks_and_has_no_automatic_success` covers synergy thresholds, outcomes, invalid dice, missing Bard levels and unchanged input state. Source: [SRD Bard](https://www.d20srd.org/srd/classes/bard.htm#bardicKnowledge).

Remaining: prestige lore stacking, extra bonus sources, browser interaction verification, and music/countersong/fascination/inspire courage in the same row.

## Validation and completion policy

The latest full affected `class_registry` run before Bardic Knowledge passed 29 tests, skipping the unchanged numerical matrix. The subsequent Bardic Knowledge test passed separately, as did `cargo check -p pcgen-web`, formatting and diff checks. Do not interpret targeted passes as repository-wide certification.

Original-row counts progressed from 0 to 4 (Evasion), 6 (conditional saves), 11 (DR), 23 (SR/traps), 31 (slow fall), 35 (immunity), 38 (styles), 40 (turning), 47 (sneak attack), 49 (special-ability pools), and 50 (Bardic Knowledge). Remaining gaps in partially audited rows still belong to the objective.

## Wild Empathy

Sources: [Druid](https://www.d20srd.org/srd/classes/druid.htm#wildEmpathy), [Ranger](https://www.d20srd.org/srd/classes/ranger.htm#wildEmpathy), [Diplomacy attitude table](https://www.d20srd.org/srd/skills/diplomacy.htm#influencingNpcAttitudes), and [Handle Animal synergy](https://www.d20srd.org/srd/skills/handleAnimal.htm#synergy).

Native `WildEmpathyClass`, `WildEmpathyRequest` and `Attitude` types describe the interaction; `ClassPlay.social_attitudes` persists the result separately from allegiance and control. The selected class contributes its own level, not an automatic sum of Druid and Ranger levels. Charisma and the 5-rank Handle Animal synergy apply. Magical beasts require Intelligence 1 or 2 and impose -4. Participants must be conscious, within 30 feet, and mutually observable. The request confirms at least 60 seconds of completed interaction; it does not advance the encounter clock a second time. Existing saved attitudes cannot be silently overwritten by stale initial inputs.

`core_wild_empathy_updates_attitudes_atomically` covers class separation, synergy, eligibility, range/time/observation rejection, saved-attitude consistency and unchanged input state. `social::tests::attitude_table_boundaries` checks every listed attitude threshold, including deterioration on low checks. Both tests passed; web compilation also passed.

Remaining: live browser verification, rushed or specially timed attempts, retry adjudication, ex-Druid loss of abilities, extra bonus sources and other components of Druid/Ranger level 1. These two rows now have partial evidence, bringing the original inventory to 52 with evidence and 48 pending; all-summary totals are 83 partial and 48 not assessed.

### Skill synergy compatibility dependency

The 5-rank Handle Animal test exposed an unresolved shared synergy variable in the legacy import path. Activating entire attribute records would also activate unrelated unresolved formulas, so that approach was removed. Instead, the compiler translates the legacy variable reference into the native `SkillSynergyBonus` vocabulary and the core 3.5 ruleset publishes its value of 2. The new social resolver still models the synergy explicitly; it does not interpret legacy tags. The vocabulary test verifies complete identifiers without rewriting substrings. Epic scaling and other rulesets are outside this core-rule correction.

Latest verification after Wild Empathy and the synergy dependency correction: 31 affected class tests passed (the unchanged numerical matrix was skipped), the attitude-table unit test and formula-vocabulary unit test passed, and web compilation passed.

## Wild Empathy web integration

`social_forms.rs` renders one form per animal or magical beast, lists only acquired Druid/Ranger classes, defaults to the saved attitude, and requires explicit mutual-observation confirmation. Target identifiers are escaped. The ordinary interaction requires completed time to have been accounted for; retries remain GM adjudications.

The existing class-play POST route validates revisions and persists returned state even when the check does not improve attitude; a low check can therefore correctly persist a worse attitude. Engine errors return before repository replacement. Form tests verify typed request parsing, unknown class/attitude rejection, missing confirmation, acquired-class display, saved attitude and escaping. Browser interaction has not been exercised. Original-row counts remain 52 with partial evidence and 48 pending.

## Ranger Endurance and armor sleep

Source: [SRD Endurance](https://www.d20srd.org/srd/feats.htm#endurance). The Ranger grant is present from level 3 and does not spend a general feat slot. `core_ranger_endurance_is_a_level_three_bonus_grant` verifies levels 1/2/3/4/20.

`resolve_sleep_in_current_armor` and the web `sleep_armor` form now resolve the armor consequence of completed sleep. Light armor adds no fatigue; medium armor does unless Endurance is active; heavy armor does even with Endurance. Existing fatigue is preserved. Sleep fatigue is a source-tracked persistent condition, not encounter-only rage fatigue, so ending an encounter cannot remove it. The generic fatigue query also controls the displayed Fatigued state and prevents entering rage.

`core_endurance_armor_sleep_preserves_existing_fatigue` checks armor categories, Endurance, existing fatigue and encounter cleanup. The subsequent sections record conditional checks and explicit rest recovery. Automatic time progression and live browser verification remain pending. This is partial evidence for one newly audited row: 53 original rows with evidence, 47 pending; all-summary totals 84 partial and 47 not assessed.

## Armor fatigue recovery and exhaustion

The armor-sleep resolver now escalates a new fatigue event to exhaustion when the actor is already fatigued. Shared combat Strength/Dexterity modifiers use the exhaustion penalty of -6 instead of adding it to fatigue's -2, and exhaustion prevents entering rage. The source-tracked condition remains distinct from encounter-only fatigue.

`recover_armor_sleep_fatigue` and the `rest_armor_fatigue` form settle a completed continuous rest period for this source only. Fatigue requires eight hours; exhaustion first requires one hour to become fatigue, then eight hours of fatigue recovery. The sequential model therefore clears initial exhaustion after nine hours in one request. Source: [SRD fatigue/exhaustion](https://www.d20srd.org/srd/conditionSummary.htm#fatigued). The caller accounts for elapsed time separately; the operation does not restore HP or clear unrelated effects.

Evidence: `core_armor_fatigue_rest_and_exhaustion_are_source_scoped` covers duration boundaries, escalation, preservation of other conditions and invalid input. `exhaustion_replaces_rather_than_stacks_fatigue_score_penalties` covers the shared combat score adjustment and target isolation. Remaining: automatic rest tracking, full movement/run/charge restrictions, recovery of other fatigue sources, and full environmental hazard consequences. No new row count is claimed.

## Endurance environmental checks

Native `EnduranceSituation`, `EnvironmentalCheckRequest` and `EnvironmentalCheckResult` records represent the seven situations listed in [SRD Endurance](https://www.d20srd.org/srd/feats.htm#endurance). `resolve_environmental_check` and the web environmental-check form apply +4 only when Endurance is active. Swimming uses the evaluated Swim bonus; running, forced marching, holding breath, and starvation/thirst use Constitution checks; heat/cold and suffocation use Fortitude saves. Natural 1/20 automatically fail/succeed only for saving throws.

Evidence: `core_endurance_environmental_checks_are_conditional` covers all seven situations, the level-3 grant boundary, natural-roll behavior, invalid dice, and input immutability. Engine and web compilation pass. Boundary: callers supply the hazard DC; damage, escalating DCs, elapsed time, movement restrictions, and additional conditional modifiers are not certified by this check-only API. Row counts remain unchanged.

## Druid Nature Sense

Source: [SRD Druid / Nature Sense](https://www.d20srd.org/srd/classes/druid.htm#natureSense). The imported active grant had descriptive text but did not add the required +2 to evaluated Knowledge (Nature) and Survival totals. The native skill evaluation now applies the bonus once when `druid_~_nature_sense` is active, preserving skill ranks and existing trained-only availability. Survival is available without ranks; the bonus does not independently unlock trained Knowledge tasks.

Evidence: `core_druid_nature_sense_reaches_skill_totals_once` failed before the fix and passes afterward; it compares equal ranks and ability scores against a control class at levels 1/4/20 and checks unrelated skills and zero-rank behavior. Boundary: independent ex-Druid feature suppression and the other components of the level-1 row remain pending. Counts are unchanged because this composite row already had Wild Empathy evidence.

## Resist Nature's Lure and effect provenance

Source: [SRD Druid / Resist Nature's Lure](https://www.d20srd.org/srd/classes/druid.htm#resistNaturesLure). The feature adds +4 against fey spell-like abilities, across all save kinds. It does not cover ordinary spells merely because a fey casts them. Previously, the effect model had no spell/SLA origin distinction and the conditional bonus was absent.

Native `EffectOrigin` distinguishes ordinary spells from spell-like abilities with source actor identity and creature type. `record_spell_like_effect` records the registered actor's type at creation; later actor changes do not rewrite that provenance. Existing effects deserialize as ordinary spells. `resolve_spell_defenses` adds the bonus for self only when the active Druid grant is present and the recorded origin is a fey SLA.

Evidence: `core_resist_natures_lure_uses_frozen_sla_origin` checks levels 3/4, spell versus SLA, fey versus humanoid, all save kinds, other targets, no-save effects, and an actual changed save outcome. Boundary: this API records already-adjudicated catalog-backed SLA use; it does not establish creature ability ownership, daily uses, source-based targeting geometry, full monster action economy, ex-Druid suppression, or a dedicated web creation form. These remain pending. This adds one row with partial evidence: 54 of the original 100; 46 still await individual audit.
