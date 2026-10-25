# Class ability implementation: PHB I / II and Complete sourcebooks

Active implementation scope: all still-unverified class abilities in PHB I,
PHB II, CAd, CAr, CC, CD, CM, CPsi, CS and CW, plus Dragon magazine
supplements, revisions and variants for Spellthief. This supersedes the earlier
Core I / II-only objective. The original 100 Core I rows remain a preserved
sub-inventory, not the limit of the task. Per user instruction, do not run tests,
compilation checks or audits until the entire expanded rule implementation is
complete. Additional sourcebooks are not assumed implemented from catalog
presence, imported grants or completed prose summaries. Source-specific native
logic and execution boundaries must be established before claiming completion.
Implementation notes below may describe unverified additions; prior audit dates
and counts are historical and must not be read as current completion evidence.
The user's explicit 100-rule gate also applies: every original Core I row must
be fully implemented before verification starts. Partial rows and completed
summaries do not count as completed rule implementations. Defer verification
until the implementation batch is complete and omit redundant tests and audits.

Audit date: 2026-10-20. Scope: base classes in the default `rainbow-warweaver.rules.json` database. Recording a summary, calculating values, and executing an entire feature are separate acceptance criteria.

## Unverified continuation: exact writing-material value

Writing-material stock, reservation checks, consumption and abandonment now use
exact copper-equivalent material value. English inputs accept gp values to two
decimal places using integer parsing, without floating-point currency rounding.
Partial actual material consumption returns only the exact unused reservation;
physical spoiled pages remain independently recorded. The original whole-page
supply/cancellation APIs retain their 100-gp-per-page meaning.

Existing page-count stock and historical material events remain readable through
explicit value conversion. The first stock mutation promotes the remaining
balance once and clears its legacy balance field; optional exact-value event
fields take precedence over legacy page fields. Existing inscriptions can still
complete against their original reservations without a second material debit.
New consumption records carry exact value. This material ledger remains distinct
from coin, purchase affordability and inventory item creation.

Source: SRD arcane spellbook writing costs and the separate reduced-cost copying
rule. Exact-value support now permits half-price material amounts, but the
known-book duplication procedure itself remains pending. Actual gold payment,
special cost waivers and source inventory links remain incomplete. No tests,
compilation checks or audits were run.

## Unverified continuation: completed inscription and source scroll spells

Native new-spell inscription completion now requires the actual separate
24-hour writing period, successful prior comprehension, actual source/receiving
book access, matching native spell level, valid capacity and its exact unspent
material reservation. Completion consumes reserved materials once without a
second availability debit, converts reserved book space into the written entry,
and adds the Wu Jen spell with zero prepared copies. Invalid completion returns
without partial knowledge, cost or source changes. Source spellbooks are intact.

For a source scroll, only the corresponding source-document/spell line is
consumed. Aliased writing IDs for that same physical document/spell are marked
together; registration or further work cannot revive the consumed line. Other
spells on the same scroll are independent. Cross-character physical item
inventory identity/charges still require integration.

History-backed completion records a typed copied-spell acquisition at the
actual current character level, preserving earlier prefixes. Engine history
writes bind it to the completed native inscription, comprehension chronology,
entry identity, material reservation/consumption and scroll-consumption time.
Exact events remain permanent under ordinary editing. The web transaction saves
the entire updated character, not only the encounter ledger. English controls
now offer completion and show consumed source lines/completed source books.

Source: [SRD copied spells and writing a spellbook](https://www.d20srd.org/srd/magicOverview/arcaneSpells.htm),
inherited by Complete Arcane p.16. Reduced-cost known-book duplication,
replacement from prepared spells, special material waivers, full source-item
inventory links, physical book loss/repair and native gold payment remain
incomplete. This is not full Wu Jen completion. No tests, compilation checks or
audits were run.

## Unverified continuation: inscription time and actual material reservations

New-spell inscription now begins only after native comprehension, actual source
and receiving-book access, available physical pages and actual standard writing
materials. A separate 86,400-second writing period is recorded. Existing known
spell duplication/replacement rejects this full-cost path rather than charging
the wrong procedure. One actor cannot begin overlapping study/inscription days.

Standard writing materials have an independent persisted page-unit inventory
with unique sourced supply events. Supply records existing/prepaid materials;
it does not create free ink or debit a fictional gold account. Beginning
inscription reserves its page units (ordinary value 100 gp per page), records
the reservation once, and withholds the same physical book space. Free spell
acquisitions and capacity edits respect those outstanding reservations.
Changing book availability retains capacity; a source-identified empty book can
now receive an actual access record. English forms expose stock, reservations,
writing deadlines and cancellation.

Abandonment records actual consumed material units and actual spoiled book
pages separately. Only unused materials return to available stock, only unused
book space is released, and spoiled pages remain occupied. No skill failure,
learned spell or source-scroll consumption is invented. Active and spoiled-page
records persist through ordinary rest/availability changes.

Completion/knowledge acquisition and source-scroll consumption are still pending.
Special book material-cost waivers, fractional interrupted-material accounting,
physical page repair, source item inventory linkage and native gold payment
remain incomplete. Source: [SRD writing a new spell and copying books](https://www.d20srd.org/srd/magicOverview/arcaneSpells.htm),
inherited by Complete Arcane p.16. No tests, compilation checks or audits ran.

## Unverified continuation: Wu Jen writing deciphering and study

A source-bound writing ledger now records the actual book/scroll identity, Wu
Jen spell and level, decipher attempts and study sessions. Spellcraft deciphering
uses DC 20 + spell level; failure blocks another skill attempt on that writing
until the actual next-day daily-resource reset. Actual resolved Read Magic or
creator assistance may instead be recorded as automatic deciphering, with source
evidence, without inventing a casting, slot payment or effect resolution.
A deciphered source needs no repeated decipher check.

After deciphering, one actual study day precedes comprehension at Spellcraft
DC 15 + spell level. Native encounter time and explicit actual study/access
confirmation are both required. A failed learning check blocks that same spell
across all registered source documents until another full actual Spellcraft
rank is gained; temporary bonuses and changing books do not waive the retry
condition. Current Intelligence is required at beginning and completion. Study
results and failed-rank evidence persist. Abandoning unfinished study records
no failed roll and imposes no invented rank penalty; a later study starts anew.
English controls register sources, decipher, begin/complete and abandon study.

Understanding deliberately grants no written spell, preparation or consumed
source scroll. Paid inscription, its separate 24-hour writing period, actual
materials, source-item consumption and book-copying history remain incomplete.
The study day currently uses 86,400 elapsed native seconds plus confirmation;
work-time interruptions, source inventory identity and calendar/day transitions
need further native integration. Automatic deciphering remains an external
resolved-outcome bridge. This is partial Wu Jen Spellbooks implementation.
Source: [SRD arcane magical writings and copied spells](https://www.d20srd.org/srd/magicOverview/arcaneSpells.htm),
inherited by Complete Arcane p.16. No tests, compilation checks or audits ran.

## Unverified continuation: Wu Jen physical spellbook space

A shared native page calculation now counts distinct Wu Jen written spells per
physical book: one page per spell level, minimum one for cantrips. Conflicting
levels on duplicate knowledge entries require reconciliation. Ordinary books
use 100 pages; explicit special capacities retain bounded item/rule evidence.
Changing access preserves capacity, and recording capacity preserves access.
A new capacity-only book record does not establish preparation access or create
an inventory item. Capacity cannot be reduced below existing written content.

Free level acquisitions now reject a receiving book without enough pages before
committing any spell entries. They still charge no writing time/materials.
English scene forms show used/total pages and record sourced capacities. This
is a dependency for copying, not a complete copying implementation: the separate 24-hour inscription period, actual material funds and source-item
consumption remain incomplete. See the later writing/study continuation for
implemented pre-inscription checks. Native historical prefixes currently use ordinary capacity;
special-capacity book history needs source-bound acquisition events rather than
borrowing today's capacity. Split-book grants and physical duplicate copies also
need additional representation.

Source: [SRD arcane spellbooks](https://www.d20srd.org/srd/magicOverview/arcaneSpells.htm),
inherited by Complete Arcane p.16 Wu Jen Spellbooks. No tests, compilation checks
or audits were run.

## Unverified continuation: historical Wu Jen free-book spells

A typed free-book acquisition now binds class level, receiving book, actual
character level, acquisition Intelligence modifier and complete unprepared
native spell entries. History-backed selection projects the actual Wu Jen
acquisition frame, then uses the existing initial cantrip/first-level quota and
later two-new-spell rule. Class-level spell access and acquisition Intelligence
apply; later prestige casting and later knowledge cannot expand that grant.
The initial book must precede later free acquisitions.

Projection rebuilds native-event-owned book records and spell entries at their
actual event, requiring matching book/name records, unique new Wu Jen entries
and no prepared copies. Engine writes reconstruct the entire expected grant
from the historical prefix and compare its payload, including all initial
cantrips and the recorded Intelligence modifier. Exact events are permanent.
English forms now select an unfilled acquired book level. Backfilling a past
book does not set an existing current book-access record to available.

Source: Complete Arcane p.16 Spellbooks. Paid copying, spellbook loss and
replacement, legacy mixed book entries, temporary historical Intelligence
sources and arbitrary within-frame reordering remain incomplete. New history
events cannot silently reconcile existing initial book entries or rewrite later
free grants. No tests, compilation checks or audits were run.

## Unverified continuation: historical Extra Spell Secret

Extra Spell Secret can now record a typed historical event containing its feat
ordinal and permanent spell/modification/taboo record. Selection locates the
currently retained supporting feat acquisition, accounting for explicit feat
retraining events, and constructs that acquisition frame before checking the
native Wu Jen ability, second-level arcane/divine casting, known Wu Jen spell,
allowed modification and distinct additional taboo. Later knowledge and casting
progression do not qualify the selection. Existing same-frame inputs precede
the inserted secret event; arbitrary order within that frame is not invented.

Projection removes native-event-owned final extra-secret fields before replay
and checks the historical level, known spell, unique modification and taboo.
Engine writes additionally preserve the supporting feat source, acquisition
level and event order. Removing or shifting that retained source cannot silently
move an established binding to a later feat. Exact typed events are protected
by the permanent history guard. English editor guidance explains the source
frame qualification. Current-day counters are not used as historical proof.

Source: Complete Arcane p.79 Extra Spell Secret and pp.15-16 Spell Secret/Taboos.
Unsupported boundaries include feat grants without explicit acquisition events,
legacy root-only provenance migration, sourced changes to established bindings,
full book-copying/loss chronology and generic imports bypassing engine writes.
This is not proof of complete Wu Jen implementation. No tests, compilation
checks or audits were run.

## Unverified continuation: native Wu Jen historical prerequisite writes

Native Wu Jen history writes now check each typed acquisition against its
actual pre-event prefix. Bonus metamagic uses the existing metamagic category,
prerequisite and repeatability checks; Spell Secrets use the known-spell,
modification and additional-taboo rules; mastery and initial taboo use their
native selection rules. Each event must belong to the actual required Wu Jen
advancement frame and fall within declared recorded history. Later book and
extra-secret records do not establish earlier qualification. Errors identify
the acquisition character level and event ordinal.

Both ordinary history/editor write guards and native historical selection
transactions use this rule check. It does not call a build audit, compile code,
execute tests or certify the complete character. Core projection still performs
its structural checks independently. Generic imports bypassing these engine
write paths, legacy root-only provenance, full spellbook-copying chronology and
Extra Spell Secret historical acquisition remain incomplete. Sources remain
Complete Arcane pp.15-16 and the selected feat's prerequisite definition.
No tests, compilation checks or audits were run.

## Unverified continuation: historical Wu Jen bonus metamagic

A typed first-level bonus metamagic event now projects the dedicated Wu Jen feat
pool and its actual acquisition character level. Historical selection builds
the first Wu Jen frame, validates metamagic classification, prerequisites and
repeatability there, and inserts the canonical feat after existing same-frame
inputs. It also rejects duplication of an already possessed nonrepeatable feat,
including a later acquisition; no future feat is silently retrained. The bonus
is separate from ordinary feat slots and appears only after its event in replay.
Duplicate bonus events or a different class acquisition frame reject projection.
The permanent-history guard preserves this exact event. English editor controls
now expose an unfilled historical bonus slot.

Source: Complete Arcane p.15 Bonus Feat. Generic raw-import classification,
source corrections, arbitrary within-frame ordering and complete acquisition
validation remain outside this transaction. The existing engine's prerequisite
checks are reused; no build audit is invoked by this operation. No tests,
compilation checks or audits were run.

## Unverified continuation: historical Wu Jen initial taboo

A typed initial-taboo acquisition now records the choice in the actual Wu Jen
class-level-1 frame, including multiclass entry after character level 1. History
must be recorded through that frame. Selection preserves existing events and
rejects an existing initial choice, duplicate taboo text or invalid description.
Projection removes the native-event-owned final initial taboo before replay,
then validates its frame and restores it only when the event is reached.
Ordinary history editing cannot remove, move or replace that exact event.
The English editor exposes a missing initial taboo for history-backed Wu Jen
characters even after their first Wu Jen level.

Source: Complete Arcane p.16, Taboos. Legacy root-only initial taboos are not
automatically migrated; other taboo acquisition paths and complete historical
spellbook transitions remain incomplete. This records the actual choice, not
proof of future observance or forgiveness of any recorded breach. No tests,
compilation checks or audits were run.

## Unverified continuation: historical Wu Jen class Spell Secrets

A native historical Spell Secret event now binds the acquisition class level,
known spell, permanent modification and additional taboo. It belongs to the
actual Wu Jen 3/9/12/15/18 frame, not level 6. The selection transaction builds
the historical prefix, excludes later class/extra secret and book-acquisition
records, and uses native spell-catalog eligibility at that frame. The event is
inserted after existing same-level recorded inputs; thus those spell-learning
events may qualify it, while later-level spell acquisitions may not.

Projection removes native-event-owned final secret/taboo fields before replay,
then requires a prior recorded Wu Jen spell (or inherent Read Magic), valid
modification, unique slot and additional taboo. Native events are preserved by
the permanent write guard, including their acquisition level. The English editor
now exposes missing acquired historical slots and explains historical knowledge
qualification. This preserves legacy root-field behavior for records without
native events; migration and source corrections remain separate.

Source: Complete Arcane pp.15-16 Spell Secret and Taboos. Extra Spell Secret
history, complete historical book-copying/loss transitions, arbitrary same-level
reordering and legacy provenance migration remain incomplete. No tests,
compilation checks or audits were run.

## Unverified continuation: historical Wu Jen Elemental Mastery

A typed native `wu_jen_elemental_mastery` acquisition event now records the chosen
element in the character frame containing actual Wu Jen class level 6. The
selection operation supports history-backed characters whose input completeness
reaches that frame, inserts the event without reordering existing same-level
acquisitions, refreshes projection and spends no feat/spell resource. Duplicate
mastery events and events in a different acquisition frame reject projection.

For histories containing the native event, projection clears the final mastery
field before replay so mastery does not leak into earlier event prefixes. The
existing permanent-choice guard now preserves the exact acquisition event as
well as the projected element, preventing ordinary removal, movement or
replacement. English editor guidance explains the historical frame requirement.
Legacy characters without the new event retain their existing materialized
field behavior; automatic migration/provenance recovery is not invented.

Source: Complete Arcane p.16 Elemental Mastery, replacing the level-6 Spell
Secret. Current element-to-spell matching and casting/save consumers are reused.
Historical Spell Secrets, extra-secret feat acquisitions, original legacy
mastery provenance and explicit correction transactions remain incomplete.
No tests, compilation checks or audits were run.

## Unverified continuation: Wu Jen secret/taboo bindings

Native Wu Jen Spell Secret metamagic now requires a nonempty bounded additional
taboo at each recorded class-secret level. Taboo descriptions cannot duplicate
an existing initial taboo, another class-secret taboo or an Extra Spell Secret
taboo. Extra-secret records receive the same blank/length/duplicate checks.
Consequently an imported secret record alone cannot grant permanent free
metamagic while omitting its additional taboo. This checks recorded bindings,
not real-world observance or equivalence between differently worded taboos.
The existing breach ledger retains its independent daily spellcasting lock.

Acquisition-history saves now also invoke the existing Wu Jen permanent-choice
write guard after projection. Established mastery, secrets, taboos, extra-secret
feat bindings and book acquisition records cannot be silently rewritten through
that ordinary save path. This does not implement historical acquisition or
special corrections; those remain explicit boundaries. Missing initial-taboo
acquisition history is not invented by this addition.

Source: Complete Arcane pp.15-16, Spell Secret and Taboos, and p.79 Extra Spell
Secret; [original reproduction](https://manuals.plus/m/4df1346131751b0af50f2a710941fcba0f88653149308b58b32273bc2d8d0078).
No tests, compilation checks or audits were run.

## Unverified continuation: valid permanent Warmage learning choices

Ordinary editing and acquisition-history saves now validate the resulting
Warmage Advanced Learning choices before persistence. History saves compare the
pre-edit character with the refreshed projection, so deleting or rewriting an
acquisition event cannot silently replace a valid permanent learned spell. Permanent protection applies only to a legal acquired spell,
not any nonempty field. Per-slot qualification uses the existing acquisition-frame
spell-level, wizard-list and evocation checks with other learning slots isolated;
unrelated invalid input therefore cannot unlock a valid permanent acquisition.
A later duplicate is not treated as a second acquisition of a new spell. Invalid
legacy selections remain editable so they can be corrected together, while valid
prior selections remain protected. Leading/trailing whitespace is ignored for
spell lookup, and the English editor's read-only state uses the same native
qualification as its write guard.

Source: Complete Arcane p.14, [original book reproduction](https://manuals.plus/m/4df1346131751b0af50f2a710941fcba0f88653149308b58b32273bc2d8d0078),
Advanced Learning: a new eligible spell becomes permanently part of the list.
The addition does not supply missing source spell definitions, retroactive
retraining, complete historical corrections or every external import/write path.
It preserves the existing native model and acquisition-frame calculation. This
write-path protection does not invoke build audits, tests or compilation checks.
No tests, compilation checks or audits were run.

## Unverified continuation: recurring-ray energy immunity

A successfully delivered recurring HP-energy ray now retains attachment when
its initial outcome is energy-immune but not resisted. The shared resolver's
immune outcome specifically represents current energy immunity; type or spell
blocking still sets resisted and cannot establish attachment. Ordinary energy
resistance reducing a full hit to zero already retained attachment. Subsequent
due ticks continue using the target's current native energy protections, with
the original damage/Edge bounds and duration. This permits expiry or removal of
energy immunity to matter on a later tick without recasting or a new attack.

Source: [SRD Acid Arrow](https://www.d20srd.org/srd/spells/acidArrow.htm), which
continues unless neutralized. Preventing acid damage and neutralizing the acid
are separate events. English history guidance explains this distinction. Misses,
concealment misses, ignored initial contact and genuinely blocked outcomes still
do not establish attachment. Complete neutralization sources, unsupported ray
profiles and exact initiative ordering remain incomplete. No tests, compilation
checks or audits were run.

## Unverified continuation: recurring damage operation lifecycle

Recurring damage advancement and manual ending now use the common operation
completion path, keeping source-effect refresh and pending opportunity lifecycle
consistent with other native operations. Advancement remains no new caster
action, casting or resource payment. The existing later-damage path does not
require original caster consciousness or ability to act; no new requirement was
added. Source disappearance still needs complete attribution behavior.

English effect history now displays the next due encounter second from actual
current-round resolution evidence. After a recurring effect is attached, later
recipient forms submit the original bound target rather than offering unrelated
targets that native resolution would reject. Missing timing evidence is shown
instead of inventing a next tick. These changes do not provide full initiative
scheduling, universal source disappearance handling or automatic neutralization.
Sources remain SRD Acid Arrow and combat-round rules, plus Complete Arcane
Warmage Edge for per-round additional damage. No tests, compilation checks or
audits were run.

## Unverified continuation: attached recurring ray delivery

Acid Arrow's native profile now explicitly requires a ranged touch attack,
standard casting time and verbal components. Successful single-ray delivery no
longer unconditionally ends an attached recurring damage effect. The original
nonresisted full/half outcome and bound victim establish attachment; misses,
concealment misses, ignored initial hits and blocked outcomes retain their end
behavior. A later positive damage round can use shared target defenses only for
the original victim with that initial hit evidence. The initial round still
cannot bypass attack delivery. Existing six-second timing governs progression.

Later ticks use ordinary frozen damage bounds, so the initial critical and
attack-only riders are not repeated. Existing per-round Edge damage remains in
those bounds. The target-plane check already recognizes attached later ticks;
this addition does not grant a new attack, retargeting, resource payment or new
Edge calculation. English effect-history guidance explains advancement.

Sources: [SRD Acid Arrow](https://www.d20srd.org/srd/spells/acidArrow.htm),
Complete Arcane pp.13-14 Warmage Edge. Exact initiative scheduling, all special
neutralization sources, source actor disappearance and unsupported recurring ray
profiles remain incomplete. No tests, compilation checks or audits were run.

## Unverified continuation: Warmage Edge recurring-round timing

Native recurring HP-damage effects now require six actual encounter seconds
since the earliest current-round recipient resolution before their round can
advance. The gate uses the existing casting/round resolution timestamp ledger;
missing legacy timing cannot silently permit another tick. This prevents
same-second successive damage/Edge applications. Manual ending remains available,
and nonrecurring multi-use/touch effects are not assigned this damage clock.
No new casting, slot, damage roll or Edge amount is generated by advancement.

Source: Complete Arcane pp.13-14 Warmage Edge's extra damage in each damaging
round, and [SRD combat rounds](https://www.d20srd.org/srd/combat/actionsInCombat.htm).
This is not full Warmage coverage. Exact initiative-phase scheduling, historical
late-tick reconstruction, all area recipient completion and unsupported spell
profiles remain separate boundaries. Timed rounds currently derive from actual
resolution timestamps rather than a full initiative event scheduler. No tests,
compilation checks or audits were run.

## Unverified continuation: sourced Remove Disease caster-level minima

A disease case can now carry an optional, sourced minimum caster level specific
to Remove Disease. An English form records the actual prerequisite on the
current case. Existing cases default to no newly asserted minimum. Recording
this evidence grants no cure and never clears separate special-cure blocks.

Paladin Remove Disease compares the prerequisite with its actual default SLA CL;
Spelleater's Remove Disease mode compares it with its explicitly designated
Spellthief CL. Cases above the available CL remain while other eligible cases
can be cured; action, weekly use or stolen energy is still spent normally.
Missing/invalid prerequisite evidence rejects without partial commit. The
minimum and original source remain attached to uncured cases. This field does
not automatically constrain Heal or unrelated curing abilities.

Source: [Remove Disease](https://www.d20srd.org/srd/spells/removeDisease.htm)
explicitly allows special diseases to require a minimum caster level. This is
not a substitute for class-level requirements or treatment deadlines. For
example, [lycanthropy](https://www.d20srd.org/srd/monsters/lycanthrope.htm)
names a cleric of level 12 and a three-day window; that full source rule is not
implemented by merely entering CL 12. Such cases retain their independent cure
blocks pending dedicated rules. Complete special-disease catalogs, other
prerequisites and historical case identity remain incomplete. No tests,
compilation checks or audits were run.

## Unverified continuation: Remove Disease source-spell distractions

The shared SLA distraction input now optionally identifies a native casting and
resolution round. Remove Disease accepts current fully effective, nonresisted,
explicitly nondamaging spell outcomes on self and uses their frozen save DC plus
spell level 3 for Concentration. Missing timing/outcome evidence, damaging,
resisted or negated events reject. Duplicate source casting/round entries cannot
force repeated checks even with different narrative source labels. Physical
categories cannot carry a spell source to bypass its DC. No source effect or
resource is replayed. English forms provide two spell-source selections; the
native environment list retains its existing limit. Failure follows the same
committed action/weekly-use path as other distractions.

Source: [SRD Concentration](https://www.d20srd.org/srd/skills/concentration.htm).
This supports actual newly resolved nondamaging spell distractions. Weather from
ongoing spells without a current on-self resolution, hypothetical DCs for spells
whose native event lacks one, and historical activation ordering remain
incomplete. Actual distraction during activation still requires confirmation;
coincident timestamps alone do not establish it. No tests, compilation checks
or audits were run.

## Unverified continuation: Remove Disease physical distractions

Remove Disease now resolves actual physical environmental Concentration checks
through a shared SLA helper. Spell level 3 is added to the SRD base DC for
vigorous/violent/extraordinary motion, entanglement, blinding wind/rain/sleet and
wind-driven debris. Each actual distraction has its own roll and source; any
failure prevents the cure while consuming the standard action and weekly use.
Combat Casting grants no environmental bonus. Current native entanglement
requires its check even through older entry points. Nonexistent entanglement,
invalid dice and duplicate kind/source entries reject without partial commit.
The English interface accepts all six supported categories in one activation.

Source: [SRD Concentration](https://www.d20srd.org/srd/skills/concentration.htm).
Physical environment occurrence remains explicitly sourced rather than inferred
from coordinates. Spell-caused weather and nondamaging spells require the actual
source spell DC and are rejected by this physical helper. Other remaining
boundaries include parasites, special cure prerequisites, hostile touch delivery,
source-specific save rerolls and weekly calendar advancement. No tests,
compilation checks or audits were run.

## Unverified continuation: Remove Disease harmless Fortitude

Remove Disease now separates willingness to receive a touch from voluntary
waiver of its harmless Fortitude save. The English interface requires an
explicit waiver or an actual recipient d20. Simultaneous waiver and roll reject
without committing state. Legacy wrappers do not silently waive the save.
After successful activation and SR penetration, a retained save uses DC 13 +
current caster Charisma modifier, as an SLA duplicating a level-3 spell. It uses
current effective recipient Fortitude, supported natural-1/20 rules and the
Spirit Shaman ward adjustment for the actual native caster's spirit status.
A successful save negates every cure while retaining action/weekly expenditure.
A failed save permits the existing disease removal and special-block filter.

Sources: [Remove Disease](https://www.d20srd.org/srd/spells/removeDisease.htm),
[harmless saves and voluntary waiver](https://www.d20srd.org/srd/magicOverview/spellDescriptions.htm#savingThrow),
and [SLA DC](https://www.d20srd.org/srd/specialAbilities.htm#spellLikeAbilitiesSp).
Unsupported boundaries still include hostile touch delivery, exceptional
recipient immunities, source-specific save rerolls, environmental distractions,
parasites, special disease caster-level prerequisites and weekly calendar
advancement. This replaces the earlier willing-recipient implicit acceptance
assumption; nonwaived ordinary Fortitude resolution is now implemented but
unverified. No tests, compilation checks or audits were run.

## Unverified continuation: Remove Disease retained spell resistance

Paladin Remove Disease now resolves retained SR after successful activation.
The native caster-level d20 includes default SLA caster level and supported
Spell Penetration / Greater Spell Penetration feats. Natural 1/20 do not override
the total. Failed SR and active nonwaived SR-style immunity block every cure
while preserving standard-action and weekly-use expenditure. Self use needs no
SR check; external actual lowered resistance retains its existing evidence path.
Invalid/missing required inputs return without committing partial state.

The no-designated-CL calculation is now shared with Spirit Shaman SLAs: actual
registered HD, including racial HD, excluding level adjustment/effective bonus
HD, reduced by native negative levels and current Hamper Magic. Missing/stale
HD and nonpositive resulting CL reject activation before costs. Paladin's
half-level ordinary spellcasting CL is not substituted for this SLA default.
English forms expose the caster-level roll.

Sources: [SRD SLA rules](https://www.d20srd.org/srd/specialAbilities.htm#spellLikeAbilitiesSp)
and [Remove Disease](https://www.d20srd.org/srd/spells/removeDisease.htm).
Still incomplete: nonwaived recipient Fortitude saves, environmental checks,
other source-specific penetration modifiers, source-bound suppression/waiver
history, parasites, special cure prerequisites and weekly calendar recovery.
The current willing-recipient path assumes acceptance of the harmless effect;
no hostile-target save outcome is invented. No tests, compilation checks or
audits were run.

## Unverified continuation: Remove Disease activation injuries

Remove Disease now accepts actual current activation injuries through a shared
SLA Concentration helper. Each input binds to a positive resolved self damage
event or weapon hit at the actual current second. Weapon/native aliases cannot
repeat the same injury; cancelled, stale, other-recipient or zero-damage events
are rejected. DC is 13 + damage, using half damage for continuous sources.
Combat Casting is not added to injury checks. No damage is replayed. Failure
commits the standard action and weekly use without any cure; a defensive failure
requires no irrelevant injury/grapple reroll. English forms offer four actual
injury selections; the native entry point supports up to 100 distinct events.

Source: [SRD Concentration](https://www.d20srd.org/srd/skills/concentration.htm),
with Remove Disease spell level 3. Event selection asserts the damage actually
occurred during this activation; a shared second alone does not prove causality.
Native activation interval/order capture, environmental distractions, nonwaived
spell defenses, parasites and source-specific disease prerequisites remain
incomplete. Earlier statements that all injury checks are missing are superseded
by this supported path. No tests, compilation checks or audits were run.

## Unverified continuation: Paladin Remove Disease defensive activation

A native activation entry point now requires either an actual defensive
Concentration d20 against DC 18 (15 + Remove Disease spell level 3) or explicit
confirmation that ordinary activation threats were resolved. Eligible Combat
Casting contributes through the existing defensive helper. The queued grapple
casting check uses spell level 3 after defensive success. A failed defensive or
grapple check commits the standard action and weekly use without curing disease;
defensive failure does not require an irrelevant second grapple roll. The old
three-argument entry point supplies no threat confirmation and therefore cannot
silently bypass the new activation gate.

Activation rejects externally recorded suppression, Rage and supported caster
incapacity, and uses the existing confusion restriction. English forms expose
the defensive die, actual threat confirmation and suppression. No recipient
spell slot, material component or XP cost is introduced.

Sources: [Paladin](https://www.d20srd.org/srd/classes/paladin.htm),
[Remove Disease](https://www.d20srd.org/srd/spells/removeDisease.htm) and
[Concentration](https://www.d20srd.org/srd/skills/concentration.htm).
Still incomplete: native injury/environment distraction evidence, source-bound
suppression intervals, nonwaived SR/save outcomes, parasite recovery, caster-level
special-disease prerequisites and weekly calendar advancement. This supersedes
only the defensive/grapple portion of earlier activation boundaries. No tests,
compilation checks or audits were run.

## Unverified continuation: Paladin Remove Disease state completion

Paladin Remove Disease now clears the generic recipient diseased condition after
a successful recorded cure leaves no disease cases. Remaining cure-restricted
cases preserve that marker. A source-less diseased flag alone is not accepted
as proof of a curable structured case. The operation now finishes through the
shared action-completion pipeline rather than incrementing revision directly,
so normal concentration, ongoing-effect and pending-opportunity lifecycle hooks
run with the committed standard action and weekly expenditure.

The English interface no longer describes the ability as restricted to ordinary
diseases: magical origin by itself is not a Remove Disease exception. The native
case filter already used explicit cure blocks, and still preserves them. Existing
HP/ability damage and drain are not restored; no reinfection immunity is granted.

Sources: [Paladin Remove Disease](https://www.d20srd.org/srd/classes/paladin.htm)
and [Remove Disease](https://www.d20srd.org/srd/spells/removeDisease.htm).
This remains a partial component path: complete SLA provocation/defensive and
injury Concentration, nonwaived SR/save resolution, parasites/green slime,
source-specific caster-level cure prerequisites and automatic weekly calendar
recovery remain incomplete. No tests, compilation checks or audits were run.

## Unverified continuation: Touch of Vitality poison removal

Dragon Shaman Touch of Vitality now recognizes exposure-bound temporary poison
conditions as a current poisoned state even after both stage saves are resolved.
Selecting the poisoned cure removes those temporary effects as well as closing
unresolved exposure stages. This includes native Blue Whinnis and Drow Poison
unconsciousness. The normal 10-point cost and standard action remain in the
existing shared pool transaction; no extra condition cure or healing mode is
charged merely because poison produced unconsciousness.

The cure grants no timed poison immunity. Spelleater's spell-equivalent
Neutralize Poison retains its separately implemented duration/protection.
Instantaneous HP/ability damage, drain, independent unconsciousness and unbound
legacy effects remain separate. All-or-nothing resource handling still uses the
existing cloned state. English interface guidance now explains this scope.

Source: Player's Handbook II, printed p.14, Touch of Vitality's poisoned removal
at 10 points; original source locator remains in the PHB II class data. This is
an implementation continuation, not validation. Complete source-specific poison
exceptions and unbound external effects remain incomplete. No tests, compilation
checks or audits were run.

## Unverified continuation: Recall Spirit ordinary-poison conditions

Recall Spirit's successful inherited Raise Dead recovery now ends temporary
conditions explicitly bound to ordinary poison exposures. Magical, supernatural
and unclassified poison effects are not silently removed. Current temporary
effects count as active afflictions for the origin-evidence gate even when both
poison saves are already resolved. Thus a completed Blue Whinnis or Drow Poison
stage cannot bypass classification while its unconsciousness remains. The
English origin interface retains completed exposure records for classification.

The cure only removes exposure-bound temporary conditions. Instantaneous loss
and independent unconsciousness retain their separate rules. Recall Spirit
still revives at -1 HP, stable and unconscious; clearing a poison-induced
condition does not wake the revived creature. Failed activation or SR grants
no poison cure. This addition introduces no future immunity and retains the
existing magical/supernatural affliction boundary.

Source: [SRD Raise Dead](https://www.d20srd.org/srd/spells/raiseDead.htm), ordinary
poison recovery, inherited by Complete Divine p.18 Recall Spirit. Unbound legacy
conditions, special toxins and full historical event reconstruction remain
incomplete. No tests, compilation checks or audits were run.

## Unverified continuation: native Drow Poison and onset-bound durations

Drow Poison / Drow Knockout Poison now uses injury DC 13 with native temporary
unconsciousness at initial failure, through the one-minute secondary save, and
2d4 hours on secondary failure. Both stages are independent Fortitude saves;
initial success does not waive the second. No duration dice are needed for the
initial stage; the secondary stage requires two d4. Elf magical-sleep immunity
is not used for this nonmagical poison. Existing poison immunity and sourced
neutralization still apply. No race-based Poison Use exemption is introduced.

All native temporary poison durations, including Blue Whinnis, now begin at the
exposure or its one-minute secondary onset. Recording a stage late subtracts
elapsed time and does not create an already expired condition. It cannot rebuild
past missed turns, historical concentration loss or earlier interrupted rites;
resolve stages at their actual onset for complete event ordering. Current
remaining incapacity refreshes rites normally. Source-bound conditions expire
and can be neutralized without changing independent actor unconsciousness.

Source: [SRD Drow poison](https://www.d20srd.org/srd/monsters/elf.htm#drow),
read with the SRD poison table. Full poison delivery, other toxin profiles and
historical event replay remain incomplete. English interface instructions were
updated. No tests, compilation checks or audits were run.

## Unverified continuation: native Blue Whinnis

The existing poison-stage resolver now includes Blue Whinnis: injury DC 14,
one Constitution damage on a failed initial save, and unconsciousness for 1d3
hours on a failed secondary save. Duration consumes exactly one supplied d3,
stored as seconds in an exposure-bound temporary encounter condition. It does
not overwrite actor unconsciousness flags. Existing condition consumers and
clock expiration apply; Heal and Spelleater Neutralize Poison remove the linked
condition while leaving independent unconsciousness intact. Incapacity refreshes
Spirit Shaman rites immediately. Existing shared Fortitude, poison immunity,
Guardian Spirit and Lucky paths remain in the resolution flow. The English form
explains the duration die. Initial and secondary progress remain independent,
and initial success still does not waive the secondary save.

Source: [SRD poison table and secondary-effect duration](https://www.d20srd.org/srd/specialAbilities.htm#poison).
Greenblood Oil and Purple Worm Poison already match that table in the current
worktree; no numerical correction was needed for either. Other temporary toxin
profiles, ingestion/inhalation delivery, HP-damage poisons and all exceptional
source interactions remain incomplete. The generic current-outcome bridge is
separate from this native Blue Whinnis execution. No tests, compilation checks
or audits were run; this addition remains unverified.

## Unverified continuation: temporary poison outcome interface

Each recorded poison exposure now has an English form for a source-resolved
remaining temporary condition. The dispatcher calls the native provenance-bound
operation with the exposure index, condition, positive remaining duration, source
and explicit current-outcome confirmation. This remains available after stage
completion because a temporary condition can outlast its final poison save.
It does not reopen either stage. Existing duration advancement expires these
conditions. Recording an incapacitating condition also refreshes Spirit Shaman
meditative rites immediately; a later cure cannot resurrect an interrupted rite.
The Spelleater source definition now distinguishes this supported cleanup from
unbound conditions and still-missing complete toxin execution. No tests,
compilation checks or audits were run; interface behavior remains unverified.

## Unverified continuation: source-bound temporary poison effects

Spelleater's Neutralize Poison mode now removes temporary encounter conditions
explicitly linked to actual recipient poison exposures, in addition to closing
initial/secondary progress and providing its existing timed protection. Heal
uses the same cleanup, including poison-linked paralysis outside Heal's ordinary
named-condition list. Instantaneous HP/ability loss, permanent effects and
unrelated conditions remain intact. Poison exposure indices remain stable.

The engine exposes `record_poison_temporary_condition` for a confirmed, currently
existing source-resolved effect with a positive remaining duration. It records
provenance and duration without inventing saves, poison stages, actions or damage.
This is an external outcome bridge, not native execution of all toxin profiles;
callers must resolve onset, immunity, saves and any earlier cure before recording
an actual remaining effect. Active Neutralize Poison protection and exposures
that occurred during that protection reject registration. Existing unbound
conditions cannot safely be inferred to be poison effects. Actor unconsciousness
flags, independent spell effects and complete toxin-specific resolutions remain
outside this addition. No tests, compilation checks or audits were run.

Source: [SRD Neutralize Poison](https://www.d20srd.org/srd/spells/neutralizePoison.htm),
which ends temporary poison effects but preserves instantaneous loss; Dragon 353,
printed p.85, supplies Spelleater's access to that spell effect. This does not
resolve the magazine's unstated ability classification or historical selection.

## Sources and editions

Spellthief magazine coverage includes supplemental rules, optional substitutions
and attributable published revisions. Dragon 353's five substitutions are in
scope individually; their presence does not establish that all Dragon issues
have been searched or that a published erratum exists. Preserve the Complete
Adventurer baseline unless a character explicitly selects a supported optional
replacement. Record source contradictions and implementation limits separately
from confirmed published corrections. Continue using the project's independent
native data model and English work files. This scope clarification introduces
no testing or audit step.

- Dragon magazine Spellthief extension (requested 2026-10-21): the original
  issue 353 scan is now available at
  [Internet Archive](https://archive.org/details/DragonMagazine260_201801/DragonMagazine353/).
  Printed pp.84-85 correspond to PDF pages 66-67. Both complete pages were
  rendered and read, confirming Owen K. C. Stephens's five options: Cursed Blow,
  Hamper Magic, Spelleater, Spellskill and Trickster. Native independent source
  definitions now retain selection levels, replacements, concise mechanics and
  unresolved points. These definitions do not enable a variant or alter the
  Complete Adventurer baseline by themselves. Current unverified native paths
  include Spelleater selection, stored-energy healing and level-12 poison/disease
  remedies; Spellskill selection, paired skill bonuses and casting replacement;
  and Hamper Magic attack, caster-level reduction and selected supernatural-use
  restrictions. Trickster now has unverified native creation selection, skill
  budget/list projection, initial-only Sneak Attack, Trapfinding loss and casting
  capacities/list learning. Spelleater has supported Restoration recovery
  components. Historical acquisition, experience-level restoration, Cursed Blow
  and remaining source/resource integration still require implementation. See the dated
  continuation notes below for each path's limits; this is not verification.
  Cursed Blow's successful-save text and level-7 duration example conflict with
  their surrounding numerical descriptions. No authoritative correction is
  established. The publisher-hosted discussion title alone remains insufficient
  evidence of official errata. Optional replacement conflicts and interactions
  must still be enforced before any feature is enabled.

  Source handling for this extension:
  - Track Cursed Blow, Hamper Magic, Spelleater, Spellskill and Trickster as
    separate optional replacements; a source entry is not an enabled feature.
  - The [publisher forum archive](https://paizo.com/community/forums/archive%26sort%3D1%26page%3D72)
    indexes the proposed correction discussion under Armitage and Magagumo.
    Its title does not establish author, editor or publisher approval.
  - Secondary transcriptions contain an apparent Cursed Blow save-reduction
    ambiguity. Do not resolve it by inventing a numerical correction or
    silently treating a community proposal as published errata. Compare the
    printed wording, example and any attributable correction first.
  - Replacement conflicts must be determined from the features actually lost,
    including later upgrades, rather than excluding every pair of variants.
    Casting replacements also need explicit native progression and resource
    integration before they can be selected as implemented options.
  - Pending original-text access is a source boundary, not a completed rule.
    These entries remain inside the implementation-before-testing gate.

- Core II: [Player's Handbook II PDF](https://dtdnd.neocities.org/books/player/PlayersHandbookII.pdf). Dragon Shaman: printed pages 12–14 and 18; Knight: pages 25–28 and 30; tables 1–2 and 1–4. SHA-256: `cb1d6bc5560767e35e2768a46d99f58add188f413d20a553422eba5c14b4a40c`. The repository stores paraphrased rule facts, formulas and locators, not the complete PDF.
- Core I: the Revised SRD class tables and named Class Features sections linked below are the audit baseline. Existing runtime grants also use the RSRD compatibility import. This is not a claim that the entire original PHB has been transcribed or individually audited.
- Excluded source: `https://dtdnd.neocities.org/books/player/PlayersHandbookI.pdf` and `gman4161/DnD-3.5e-Books/Indexed Player Handbook v3.5.pdf` had the same SHA-256, `6120cfbe12e61c176e078dd43bfe8819753c66b6c0e7315b0e86e933f4430625`. They are not independent editions. Their tables include nonstandard Bonus Feat entries at Barbarian 6/12/18, Bard 5/10/15/20, Cleric 4/8/12/16/20, and other levels. Those additions were not imported into the standard class data.

## Core II additions

Unverified implementation continuation — post-Favored massive Fortitude:
the shared native HP-damage boundary now receives its actual Engine context.
When Favored's immediate Heal discharges during a massive-damage event, the
subsequent Fortitude check recalculates the native effective save from the
healed state instead of retaining the pre-Heal bonus. This uses the existing
save consumers for Constitution, sickened status, morale, native luck and other
supported adjustments. The damage, source roll, save DC and actual attack are
not repeated. Heal does not waive massive damage: surviving the HP threshold
can still be followed by death from a failed required Fortitude save. Other
native damage entry points preserve their original source/action/dice behavior.

Shared native saving throws also account for active Paladin Divine Grace's
Charisma change relative to the raw registered ability profile, including
ability damage recovery. Baseline saves include the native grace amount for
that raw-profile Charisma; its current contribution changes by a delta rather
than adding another full copy. This does not introduce grace on external actors
or inactive/ex-Paladins, and raw save/source baselines still require actual
updates after standing/class/equipment changes. Complex concurrent source
ordering, unrecognized save modifiers and nonstandard HP-loss paths remain
unfinished. Sources: Complete Divine printed p.18; Heal; Paladin Divine Grace:
https://www.d20srd.org/srd/spells/heal.htm ;
https://www.d20srd.org/srd/classes/paladin.htm#divineGrace .
No tests, compilation checks or audits were run.


Unverified implementation continuation — Favored of the Spirits:
Spirit Shaman 19 now begins an actual eight-hour self rite, spending its explicit
1,000 XP through the native level-floor ledger and initial full-round action.
The payment event is retained and must exist at completion. Existing actions,
casting, incapacity and Rage interrupt this long rite; native HP/nonlethal
injuries queue Concentration (Heal-equivalent level six). Executed initial
failure/interruption refunds neither the XP component nor the action. Completion
requires actual uninterrupted time, resolved injuries, unchanged class level
and supported living-body/ability/HP facts, and creates one undischarged self
protection without a second cost or a daily-use grant.

Native HP damage now invokes its Heal after actual HP subtraction but before
HP-death consequences. Native ability damage/drain invokes it after actual
score/Constitution HP changes but before zero-score/death consequences. The
protection is consumed before healing, exactly once; Heal CL is the explicit
current Spirit Shaman class level, not default SLA Hit Dice. Real damage,
concentration distractions, remaining lethal HP or uncured permanent CON drain
still have their native consequences. The effect is not resurrection and does
not restore already destroyed/dead actors. Actual dismissal/dispel/suppression
status and trigger history have English controls. No auto-return after discharge
or refund is supplied; another protection needs another complete paid rite.

Remaining: exceptional Heal bodies, Feeblemind/Insanity source recovery,
independent nonstandard score/HP-loss routes, source suppression/death timing,
full massive-damage timing/defense refresh (the existing massive-save impact
snapshot is retained), disabled long-rite timing and automatic source-bound
dispelling. These paths do not establish complete class/sourcebook coverage.
Sources: Complete Divine printed p.18, Favored of the Spirits; SRD Heal and
XP components. No tests, compilation checks or audits were run.


Unverified implementation continuation — native XP payment dependency:
actual current XP now has an independent native ledger with source-confirmed
ECL, character-level/HD/race bindings and uniquely identified gains/costs. It is
not initialized by adding advancement-lane XP, which would mishandle starting
XP and gestalt tracks. Initialization is once only; later actual gains/costs
are explicit source events and cannot replay an existing event identity.
Native XP costs cannot reduce the balance below the current effective-level
threshold. Rebinding current level facts preserves the balance and cost history;
changed level/HD/race facts must be rebound before paying another cost. Existing
normal casting/prepaid weaving and original stolen-spell casting now charge
known XP components through this ledger before the actual attempt commits.
Unknown XP costs are not treated as zero. Zero-XP casts need no initialized
balance; failed executed casting retains its paid costs. Releasing prepaid
weaving does not repay them. The former stolen-spell aggregate remains as its
existing descriptive counter, not a second balance deduction. English controls
state actual ECL/XP evidence and distinguish external events from native costs.

Automatic ECL derivation (including adjustment/source changes), XP drain/level
loss and complete accounting for all other native/external XP consumers remain
unfinished. Actual-level input is a sourced fact, not a new class-level grant.
Favored of the Spirits still requires the eight-hour ritual, its explicit
1,000-XP transaction and automatic pre-death/zero-score Heal trigger; none is
granted by this ledger. Source: PHB character advancement / XP components and
SRD XP-cost prohibition on spending into a lower level:
https://www.d20srd.org/srd/magicOverview/spellDescriptions.htm#components .
No tests, compilation checks or audits were run.


Unverified implementation continuation — native Heal dependency:
source inspection found no complete native Heal effect or unified current-XP
balance for Favored of the Spirits. A native SRD Heal spell/profile now supports
actual Cleric 6 / Druid 7 acquisition/casting, touch delivery and ordinary
harmless Will/SR defense before its effect is applied. The shared living-body
Heal effect restores 10 HP per original CL, capped at 150, and corresponding
eligible nonlethal healing. It restores recorded temporary ability damage via
the native Constitution/HP correction path, cures recognized current adverse
conditions, removes current eligible disease cases and closes current poison
progress while preserving exposure indices. Native dazed/stunned timers and
self fatigue are cleared; unrelated effects, permanent drain, negative levels,
spell loss and future poison susceptibility are preserved. Source-specific
disease cure restrictions block a partial commit. Undead Harm inversion,
LivingConstruct and explicit Feeblemind/Insanity score/control restoration are
rejected instead of claiming recovery from a removed flag alone.

Favored of the Spirits itself is still missing: this dependency does not grant
an eight-hour rite, pay its explicit 1,000 XP, enforce an XP level floor, attach
protection or install its lethal-damage/zero-score automatic trigger. Complete
Heal exception/source-condition handling and this high-level class ability
remain inside the implementation-before-verification gate. Source: SRD Heal,
https://www.d20srd.org/srd/spells/heal.htm ; Complete Divine printed p.18,
Favored of the Spirits. No tests, compilation checks or audits were run.


Unverified implementation continuation — Warding new-possession boundary:
the existing actual possession registration path now rejects a new spirit
possession whose host is currently covered by outward Warding, using current
radius, same-plane and source-bound center-to-host line of effect. Spell
resistance does not bypass this control/possession protection. An authoritative
already registered same-host/same-possessor/same-onset event is preserved instead
of being expelled by a later circle or rewritten with duplicate source text.
A pre-circle possession remains eligible for actual recording; protection does
not retroactively expel it. Native Exorcism history also checks the actual new
onset against its printed 24-hour host/possessor ban, so registering after the
ban expires cannot legitimize an onset during that ban.

Historical possession overlapping a potentially active circle interval requires
historical geometry/suppression evidence; current actor positions and path
facts cannot prove old coverage. This path explicitly blocks that unsupported
backfill rather than guessing outside or inside. It does not supply a new
possession ability, expulsion, general charm/domination control system or
summoned-entry/contact resolution. Historical spirit-category changes and
same-second ordering retain their existing boundaries. English controls and
source coverage describe the new live boundary and historical limits. Sources:
Complete Divine printed pp.17–18; Protection from Evil possession exception and
Magic Circle control protection regardless of enemy SR:
https://www.d20srd.org/srd/spells/protectionFromEvil.htm ;
https://www.d20srd.org/srd/spells/magicCircleAgainstEvil.htm .
No tests, compilation checks or audits were run.


Unverified implementation continuation — Warding native targeted dispel:
outward Warding now resolves ordinary/Greater single-effect targeted dispel
against DC 11 + its captured SLA caster level. Source CL caps at +10/+20;
natural 1/20 do not decide the caster-level check automatically. Validation uses
the actual circle center, external caster, medium range, same plane and explicit
source-to-center line of effect. Self's viewpoint or position cannot substitute
for a companion-centered circle. A cross-feature unique source-event gate covers
Detect Spirits, Blessing and Warding. Each Warding attempt retains source,
version, path, d20, total/DC and the original circle snapshot. Success ends only
that circle; failure preserves its center, duration, daily use and other circles.
The commit performs no defender action or external resource replay.

Actual voluntary dismissal now requires a capable original caster in touch
range/plane/line of effect of the circle center before spending its standard
action. This fixes remote dismissal of a touch-range companion-centered circle.
English controls distinguish a native dispel check from an already adjudicated
external status event. Area/whole-creature dispel ordering, own-caster automatic
dispel, exceptional dispel modifiers, suppression interactions, complete native
source casting/resource linkage and the remaining circle protections remain
unfinished. Sources: Complete Divine printed p.17; SRD Dispel Magic/Greater
Dispel Magic and dismissible spell range:
https://www.d20srd.org/srd/spells/dispelMagic.htm ;
https://www.d20srd.org/srd/spells/dispelMagicGreater.htm ;
https://www.d20srd.org/srd/magicOverview/spellDescriptions.htm#duration .
No tests, compilation checks or audits were run.


Unverified implementation continuation — Warding recipient deflection AC:
non-self recipients now bind actual included deflection components to their
registered normal/touch AC pair. Supported native melee weapon, held spell
touch, single ray, Eldritch Blast and Spirit Form special touch add only the
positive difference up to +2 against a classified spirit source while covered
by an active outward circle. Attack and critical confirmation use the same
adjusted AC; multiple circles do not stack another copy. Moving out of range,
blocked center paths, suppression or expiry removes the circle adjustment.
Changed AC totals require fresh component evidence; equal-total component
changes still require explicit source updates. Native spell attack paths retain
the original casting's spirit-source metadata rather than classifying a later
holder. A humanoid Spirit Form alone is not automatically a spirit under the
printed sidebar, but an undead creature made incorporeal by it now correctly
uses the derived incorporeality predicate for spirit classification.

English controls expose recipient AC components without granting a bonus by
registration alone. Self retains its existing derived attacker-specific AC
query, avoiding a duplicate adjustment. Familiar delivery and other external
attack paths, caster-versus-carrier edge cases, mental control, summoned entry,
inward binding and native source dispelling remain unfinished. Source:
Complete Divine printed p.17; Magic Circle against Evil's noncumulative
Protection from Evil deflection bonus:
https://www.d20srd.org/srd/spells/magicCircleAgainstEvil.htm .
No tests, compilation checks or audits were run.


Unverified implementation continuation — outward Warding of the Spirits:
Spirit Shaman 7 now has a native one-minute rite with actual initial full-round
action, one daily use, defensive Concentration and interruption/injury handling.
Failure or interruption grants no protection and refunds no use. Completion
requires the actual uninterrupted minute, resolved injuries, and same-plane
physical touch of the selected surviving willing creature center. The outward
circle lasts ten minutes per captured default SLA caster level and follows its
actual center; its ten-foot emanation considers all creatures, not an invented
ally-only set. Non-self centers use sourced center-to-recipient line of effect
bound to both positions and planes; self's viewpoint cannot substitute for that
path, and movement/plane changes invalidate it.

Native spirit-source spell/SLA saves and existing Chastise/delayed-save paths
now consume the circle's nonstacking +2 resistance protection. Each recipient
needs actual resistance components bound to its registered save totals; self
shares the existing blessing baseline. Overlapping blessing/circles/other
supported resistance use the highest increment rather than summing copies.
The shared self AC query and Ghost Warrior contact also consume covered circle
protection without stacking another deflection +2. Known nonspirit spell
sources do not demand irrelevant circle path/baseline evidence. English controls
cover rite, injuries, completion, recipient baseline/path and actual status
changes. Dismissal spends a standard action; already resolved external
suppression/dispel events do not replay a source casting or reset duration.

Still unfinished: non-self recipients' AC, full mental-control/possession and
summoned entry/contact rules, inward binding/diagrams, unwilling center contact
or harmless saves, automatic geometry, native source-bound dispel execution and
source suppression history. The implementation supports the outward protection
branch only and remains partial in the source catalog. Sources: Complete Divine
printed p.17; Magic Circle against Evil, ten-foot emanation, all recipients and
noncumulative protection:
https://www.d20srd.org/srd/spells/magicCircleAgainstEvil.htm .
No tests, compilation checks or audits were run.


Unverified implementation continuation — Guide Magic / class detections:
Guide Magic now assigns to native class Detect Magic and Paladin Detect Evil
as well as Detect Spirits and Augment Familiar. All four paths share one-guide
exclusivity and source suppression. Original activation costs, class-source
eligibility, maximum durations, aura study stages, school-identification limits
and overwhelming-aura consequences remain unchanged. Guide study consumes no
shaman standard action and does not require shaman grapple/injury checks.
Ordinary actions/casting, nausea and self-injury interruption paths preserve
guided sessions, while actual maximum-duration expiry still ends them.

Native standard-action handover returns class-detection concentration to the
shaman without a new aura report, duration extension or daily refund. Required
grapple checks use DC 20/21 and no defensive-only Combat Casting bonus; failure
ends that detection. Source suppression archives and ends the actual guided
Magic/Evil session, never reconstructing it on restoration. English controls
expose both ownership directions and clarify guide-maintained study. No new
Detect Magic/Evil source or class benefit is granted by assignment itself.

Other concentration spell/SLA paths, direct assignment switching, full source
suppression/death lifecycle and intrinsic spell-maintenance checks remain
unfinished. Incapacitated/raging observers cannot submit new aura reports even
while guide maintenance persists. Sources: Complete Divine printed p.18, Guide
Magic; class Detect Magic/Detect Evil; SRD Concentration and concentration
durations. No tests, compilation checks or audits were run.


Unverified implementation continuation — Guide Magic / Augment Familiar:
Guide Magic now accepts a real self-cast, active, uninterrupted Augment Familiar
concentration session after all existing injuries are resolved. Free-action
assignment no longer incorrectly uses the already-spent-standard-action gate;
a tracked actual own turn and ordinary capability remain required. The same
one-guide gate applies across Detect Spirits and Augment Familiar. The guided
spell has its printed unbounded concentration phase represented by the native
maximum clock value; no finite duration tail is misused as its maximum. Self
standard actions/casting and self injuries no longer end or check this guide's
concentration. Shaman environment/spell distractions do not apply to the
unexposed guide. Spell effect/source loss releases guide occupancy rather than
keeping a nonexistent effect assigned.

Actual ordinary standard-action upkeep returns concentration to the shaman;
grapple failure starts the original tail. Stopping guide concentration or
source-resolved Guide Magic suppression starts Augment Familiar's original
post-concentration tail rather than recreating the spell or ending that tail
prematurely. Suppression history archives interrupted Augment Familiar sessions
as well as detections. Ending suppression restores no old concentration or
spell duration. English controls expose assignment and ownership return, and
hide irrelevant caster-distraction controls while the guide concentrates.

Other maintained spell/SLA paths, direct guide switching, intrinsic spell-
maintenance checks, complete effect-theft/source lifetime and source-specific
death/antimagic geometry remain unfinished. Sources: Complete Divine printed
p.18, Guide Magic; Complete Warrior printed p.116, Augment Familiar. No tests,
compilation checks or audits were run.


Unverified implementation continuation — Guide Magic source suppression:
Guide Magic now has independent, uniquely identified source suppression
intervals. A source-resolved start interrupts and archives its actually ongoing
guide-maintained Detect Spirits session; an expired session is not falsely
reported as newly interrupted. New guide assignment remains unavailable until
all recorded sources end. Ending one source preserves the others, and an ended
source cannot be replayed under the same identity. Restoring the supernatural
ability does not recreate lost concentration, reset a detection duration or
spend/refresh an action. A self-maintained detection is not silently handed to
the guide; the shaman can use the existing native return operation before a
suppression event occurs, not retroactively after concentration was lost.
The shared refresh path also removes an inconsistent guided session while
recorded suppression remains active. English controls and source catalog
retain the partial implementation boundary.

The source event suppresses the shaman's supernatural ability, not a separately
targetable guide creature. Ordinary Dispel Magic and Hamper Magic's new-use
restriction are not treated as ongoing Guide Magic suppression. Automatic
antimagic geometry, other maintained spell/SLA paths, direct switching,
source-specific exceptions, and the remaining sourcebook abilities are still
unfinished. Sources: Complete Divine printed p.18, Guide Magic; SRD supernatural
abilities and concentration duration:
https://www.d20srd.org/srd/specialAbilities.htm ;
https://www.d20srd.org/srd/magicOverview/spellDescriptions.htm#duration .
No tests, compilation checks or audits were run.


Unverified implementation continuation — Spirit Form source suppression:
native source-resolved suppression/restoration now updates the ongoing form
and appends a timed source record. Derived form AC/corporeality, special touch,
movement, grapple and falling consumers follow the suppressed flag. The original
expiry continues to run; duplicate status events are rejected, and restoration
cannot recreate an ended/expired form, extend duration, refund daily use or
refresh an action. Independent incorporeal sources remain independent. Earlier
weapon-impact snapshots are not retroactively changed. A pending spell-damage
percentile binds the unique persisted form sequence as well as time, and also binds the form's suppression-history epoch, so a suppress /
restore cycle cannot reuse a stale pre-transition check in the same second.
Unused pre-impact percentiles invalidated by a native suppression transition
are archived separately, allowing a new actual check without replacing a
committed outcome or discarding the old roll history. Same-second distinct
form activations cannot share a percentile through matching timestamps.
Suppression inside solid terrain retains its pending materialization, and later
restoration cannot erase that unresolved source consequence. English controls
show actual status and its history.

This records a source event, not automatic antimagic geometry or a general
ability to suppress supernatural powers. Hamper Magic's new-use restriction is
not misclassified as suppression of an existing form. Other powers/spells,
Guide Magic suppression, interior cover/perception, source-specific placement
consequences and full automatic materialization remain unfinished. Sources:
Complete Divine printed p.17; SRD supernatural/antimagic distinction,
https://www.d20srd.org/srd/specialAbilities.htm .
No tests, compilation checks or audits were run.


Unverified implementation continuation — incorporeal grapple/fall restrictions:
the shared condition consumer no longer treats an actually incorporeal creature
as grappling, grappled or pinned. Active native Spirit Form releases self's
registered grapple/pin conditions, preserving their original source records on
the form; ending the form does not resurrect an old grapple. Other conditions,
including force binding and unclassified immobilization, are not blanket
removed. Native fall-distance preview returns no damage distance while
incorporeal, and actual accidental hard-surface fall resolution accepts no
damage dice or massive-damage save and causes no HP, injury, action or position
change. Ninja Speed Climb rejects use of its physical free-hand/fall workflow
while incorporeal instead of inventing physical climbing or a fall. English
Spirit Form tracking exposes released grapple records.

No native trip/grapple attack executor was located in these entry paths; this
change does not claim one exists or implement every maneuver/source. Direct
manipulation, disarm, weight-trigger traps, force restrictions, independent
incorporeal-source condition lifecycle and post-materialization altitude remain
unfinished. Source: Complete Divine printed p.17; SRD incorporeal subtype,
no falling, grapple/trip and physical manipulation:
https://www.d20srd.org/srd/typesSubtypes.htm#incorporealSubtype .
No tests, compilation checks or audits were run.


Unverified implementation continuation — Spirit Form horizontal solid movement:
active unweakened Spirit Form can move actual grid coordinates through sourced
solid terrain with one native move action. Path length must cover displacement
and fit the currently derived horizontal walk speed. Force barriers must be
absent throughout; continuous adjacency to the exterior is source-confirmed,
and a fully crossed object's space cannot exceed the creature's space. Native
movement opportunities/interruptions must already be resolved. The operation
records route, source, origin, time and destination-inside status, refreshes
aura locations and does not change plane, duration or daily uses. It does not
confuse incorporeal travel with ethereal travel. Native action accounting still
permits an available move after a spent standard action.

If the form ends/expires inside solid terrain and no independent incorporeal
source remains, further native actions require actual materialization/location
resolution. A source-evidenced open-space result can be recorded without
inventing ejection distance, damage, teleportation or action refresh. Native
special touch requires emerging first until interior total-cover/concealment
and readied-strike cover are integrated. Flight/altitude, complete weightless
movement speed rules, automatic terrain tracing, interior senses, generic
spell line-of-effect from inside and automatic source-specific materialization
consequences remain unfinished. The horizontal path uses current derived walk
speed and does not claim full incorporeal locomotion. Source: Complete Divine
printed p.17; SRD incorporeal subtype, exterior adjacency, object-space and
force barriers: https://www.d20srd.org/srd/typesSubtypes.htm#incorporealSubtype .
No tests, compilation checks or audits were run.


Unverified implementation continuation — stolen SLA original-source snapshot:
Steal Spell-Like Ability now stores original possessor body, creature type,
spirit classification, corporeality and capture time with the transferred use.
Native activation copies these facts into its original-possessor spell/SLA
event, allowing Spirit Form damage and Blessing source consumers to use that
source instead of inheriting the thief's body from the temporary event template.
Existing CL/DC/action/use/one-minute limits are preserved. If a still-registered
original owner's relevant state changed after capture, activation blocks before
spending the use/action and requests source-specific adjudication; it does not
silently choose theft-time or activation-time state. An owner absent from the
scene does not erase its captured snapshot. Legacy records lacking the snapshot
remain unknown and do not infer historical facts from the thief or present
owner. English stored-energy tracking displays these source facts and limits.

This snapshot policy implements provenance preservation, not a claim that the
book resolves every intervening transformation/source-suppression case. Legacy
backfill, changing-owner-state adjudication and the remaining original-source
modifiers are unfinished. Source: Complete Adventurer printed p.17, Steal
Spell-Like Ability, treating the stolen use as used by its original possessor;
primary source: https://dtdnd.neocities.org/books/player/Complete%20Adventurer.pdf .
No tests, compilation checks or audits were run.


Unverified implementation continuation — Spirit Form native spell HP damage:
ordinary native spell/SLA creation now captures original source corporeality;
external spell materialization replaces self's temporary template provenance
with the actual registered caster's corporeality and spirit classification.
Effect transfers retain that original source snapshot. Legacy unknown sources
must not borrow the current holder's form. The shared spell-defense HP path
now applies the separate Spirit Form 50-percent ignore check to positive HP
damage from a corporeal source. Force descriptors, negative energy, actual
incorporeal sources and Weaken Spirits do not require the roll. A source-bound
percentile is frozen once for the actual casting/contact/round, current time
and specific form instance; it cannot be replaced after seeing another result.
Existing SR/save/resistance outcomes yielding zero damage need no percentile.
Ignored damage causes no HP injury or injury Concentration; independent non-HP
effects are not blanket negated. Negative-energy undead healing remains on its
separate path. English controls record the independent percentile without
replaying attacks, saves, source expenditure or damage.

Remaining: positive-energy damage has no native DamageKind and is not invented;
source effects with independent created/summoned damage origins, unstructured
legacy sources, nonspell/nonweapon sources and source suppression still need
native classification. Stolen SLA records whose original possessor provenance
lacks frozen categories now mark those categories unknown instead of inheriting
self's template facts; explicit original-source metadata is still needed.
Special ray/attack delivery remains required and is not bypassed by this entry.
Solid movement and materialization remain unfinished. Sources: Complete Divine
printed p.17; SRD incorporeal subtype damage exceptions,
https://www.d20srd.org/srd/typesSubtypes.htm#incorporealSubtype .
No tests, compilation checks or audits were run.


Unverified implementation continuation — Spirit Form incoming physical weapons:
new incoming weapon hits now capture impact time and active Spirit Form defense,
including source incorporeality and current Weaken Spirits status. One native
source-evidenced resolution applies immunity to corporeal nonmagical physical
attacks, or a separate 50-percent damage-ignore roll to corporeal magic weapons.
Ghost touch, an incorporeal source, or captured weakening bypasses these two
checks. Magic/Epic weapon traits come from the actual recorded hit; no magical
or ghost-touch property is granted by the defense operation. Unnecessary,
duplicate or invalid percentiles are rejected. Concealment and Blind-Fight are
independent and cannot reroll this defense. Frozen defense remains attached to
the actual hit rather than changing when the shaman later ends the form.

Damage application requires this captured defense. Immunity/ignored damage
closes at zero without DR, HP injury, shield interception or another action;
the hit is not falsely converted into a concealment miss. A nonmagical immune
attack supplies no Energy Shield contact retaliation. Frozen incorporeality
also keeps supported precision damage barred if form ends before damage entry.
Native UI supports Spirit Shaman hit entry and zero-damage closure without
invented damage dice. Legacy hits with no captured form time require actual
reconciliation. External critical contributions still require source-correct
pre-adjudication; the existing damage entry does not structure external critical
multipliers. Force, energy and other spell/SLA/Su delivery defenses, on-contact
riders, solid movement, suppression and materialization remain unfinished.
Sources: Complete Divine printed p.17, Spirit Form; SRD incorporeal subtype,
https://www.d20srd.org/srd/typesSubtypes.htm#incorporealSubtype .
No tests, compilation checks or audits were run.


Unverified implementation continuation — Spirit Form special melee touch:
active unsuppressed Spirit Form now provides a native standard-action touch
against a surviving corporeal creature in actual reach/plane/line of effect.
The attack uses BAB + Dexterity + size and supported current melee modifiers,
never a Strength term or ranged-specific attack bonus. Actual d20, natural
1/20, touch AC, native condition/invisibility/flanking adjustments, Lucky,
concealment and Blind-Fight are resolved before damage. A threat requires
ordinary confirmation and critical eligibility; one d6, or two on a confirmed
critical, supplies the printed damage. Native physical DR uses only Magic
bypass, not an invented physical/alignment/material trait. Positive damage
feeds the existing HP, injury-Concentration and death paths and keeps a native
source label. Misses still spend the standard action. The operation records
its request, result and time; it adds no daily form use, spell slot, save, SR or
held-touch-spell delivery. English controls expose the actual rolls/evidence.

Optional weapon-like modifiers, precision/rider combinations, objects, and
incorporeal targets are not silently granted through this corporeal-target
special attack. Source: Complete Divine printed p.17, Spirit Form; SRD touch
attack and weaponlike magical-attack critical rules. Incoming weapon defenses,
solid movement, suppression and materialization remain unfinished. No tests,
compilation checks or audits were run.


Unverified implementation continuation — Spirit Form derived AC:
active Spirit Form now changes the native evaluated AC instead of using a
caller-supplied final total. Ordinary material equipment armor/shield bonuses
are removed, their maximum-Dexterity cap is no longer applied, and positive
AC bonuses typed armor/natural armor/shield are removed unless explicitly typed
as force. Native Shield remains as a force shield. Current Charisma supplies a
Deflection bonus of at least +1 through the normal typed stacking policy, so a
higher existing deflection bonus wins. Normal, touch and flat-footed snapshots
use the resulting components. Non-AC effects and negative modifiers are not
removed by this filtering. Physical Knight Shield Block supplies no bonus in
this form. The shared attacker-specific AC query can now consume this snapshot;
Blessing's sourced included-deflection baseline must match the changed totals,
so its +2 cannot be silently added to stale corporeal evidence. Changing form
state or Charisma reevaluates these AC components without changing equipment.

Ghost-touch armor/shields and force effects lacking explicit source/type
metadata remain unfinished; this implementation does not infer force from an
item name. Special spirit touch, incoming weapon immunity/damage-ignore, solid
movement, suppression and materialization remain incomplete. Source: Complete
Divine printed p.17, Spirit Form; incorporeal subtype and force-effect rules:
https://www.d20srd.org/srd/typesSubtypes.htm#incorporealSubtype .
No tests, compilation checks or audits were run.


Unverified implementation continuation — Spirit Form native lifecycle:
Spirit Shaman 9 now has a standard-action supernatural transformation with a
native one-minute expiry and separate daily resource (1/day at 9, 2/day at 15,
3/day at 20). Activation checks capability, confusion, source, suppression and
Hamper Magic's new-supernatural-use restriction. Repeated activation cannot
stack an ongoing form. Ending or expiring grants no use refund. A separate
form history derives temporary incorporeality without overwriting the actor's
original body/type/subtype evidence or any independent incorporeal source.
Selected native ray/blast, critical and precision predicates use this derived
status. Corporeal-target physical weapon attacks are rejected due to absent
Strength; the special spirit touch is not yet supplied. Incoming weapon damage
and shared self AC explicitly reject unresolved Spirit Form defense rather than
bypassing nonmagical immunity or applying the corporeal AC snapshot. English
controls and the source catalog mark the feature partial.

Remaining: armor/shield/natural-armor loss and typed Charisma deflection,
1d6 Dexterity-based spirit touch, complete incoming magic/ghost-touch/force and
50-percent damage-ignore handling, suppression, all secondary subtype consumers,
solid-object movement and safe materialization. Native time expiry records the
ending but does not invent terrain ejection or placement. This is not complete
Spirit Form execution and does not reduce the full sourcebook goal. Source:
Complete Divine printed p.17, Spirit Form,
https://dtdnd.neocities.org/books/player/CompleteDivine.pdf .
No tests, compilation checks or audits were run.


Unverified implementation continuation — targeted blessing / Greater dispels:
Blessing of the Spirits now resolves an actual externally sourced single-effect
targeted dispel using its captured caster level. Successful dispelling writes
the same native ending/history as an actual dispel event, disables its current
protection and still requires a new ten-minute rite to recreate it. Failure
leaves the blessing, typed defense baselines and status history unchanged.
Each attempt retains its source, d20, CL, total, DC and original blessing state.

Blessing and Detect Spirits share source validation, medium range, same-plane
and line-of-effect checks, plus a cross-target unique source-event gate. Both
support ordinary Dispel Magic (+10 CL cap) and Greater Dispel Magic (+20 cap),
with natural 1/20 never automatically deciding a caster-level check. English
controls explicitly distinguish source spell versions and require successful
external casting/action/resource evidence. The existing ordinary-dispel API
continues to select +10. Native source-casting resource linkage, area/whole-
creature ordering, exceptional modifiers and antimagic interaction remain
unfinished; a suppressed blessing requires the suppressing source to be
resolved before using this active-effect path. Greater Dispel's independent
curse-removal capability is not granted here. Guide Magic remains supernatural
and cannot itself be dispelled by these operations.
Sources: Complete Divine printed p.17; SRD targeted Dispel Magic,
https://www.d20srd.org/srd/spells/dispelMagic.htm ; Greater Dispel Magic,
https://www.d20srd.org/srd/spells/dispelMagicGreater.htm .
No tests, compilation checks or audits were run.


Unverified implementation continuation — Detect Spirits targeted dispel:
ordinary external Dispel Magic can now resolve once against an ongoing native
Detect Spirits SLA, including one maintained by Guide Magic. The operation
checks registered origin/caster, same plane, medium range and source line of
effect. Its dispel check is d20 + min(actual source CL, 10) against 11 + the
SLA's captured CL; natural 1/20 do not decide the outcome automatically. A unique
source event retains the full detection snapshot and result. Success ends only
that detection/guide assignment; failure preserves duration, study stage and
ownership. It does not dispel the supernatural Guide Magic ability. English
controls require explicit evidence of a successful external source casting and
its actual expenditure; this operation does not spend/replay that caster's
resources or refresh the shaman's actions.

This is the single-effect targeted ordinary-dispel path only. Greater Dispel,
area and whole-creature ordering, exceptional dispel modifiers, automatic
source-casting linkage and antimagic suppression remain unfinished. Detect
Spirits activation and Guide Magic are not counterspelled through this path.
Sources: Complete Divine printed pp.17–18; SRD Dispel Magic targeted dispel,
https://www.d20srd.org/srd/spells/dispelMagic.htm ; SRD spell-like/supernatural
ability distinctions, https://www.d20srd.org/srd/specialAbilities.htm .
No tests, compilation checks or audits were run.


Unverified implementation continuation — Spirit Shaman default SLA caster level:
Detect Spirits, Blessing of the Spirits and Recall Spirit now derive unspecified
SLA caster level from registered actual self Hit Dice under the general SLA
rule, instead of substituting Spirit Shaman class level. Actual racial HD and
multiclass levels count; level adjustment and temporary effective-HD additions
do not become base caster level. Missing/zero HD or a registered total below
current character levels blocks activation. Native negative levels and Hamper
Magic reduce the new attempt's caster level; nonpositive results are rejected.
Existing detections/blessings retain their originally captured caster level and
duration, not a retroactive recalculation. Ordinary retrieved spellcasting,
class-level prerequisites, Chastise DC/dice and Exorcism checks are unchanged.
Recall Spirit uses this level for its actual nonwaived SR check. English
Detect Spirits controls state the required HD input. Special source overrides
and old stored records require explicit reconciliation rather than silent edits.

Guide Magic is supernatural and cannot be dispelled by ordinary Dispel Magic;
its maintained SLA can be dispelled independently. Native guide suppression and
complete source-bound dispel execution are still unfinished. Source: Complete
Divine printed pp.17–18; SRD Special Abilities, unspecified SLA caster level =
creature HD and supernatural dispel immunity:
https://www.d20srd.org/srd/specialAbilities.htm .
No tests, compilation checks or audits were run.


Unverified implementation continuation — returning guided detection:
a capable shaman can now resume an unexpired guide-maintained Detect Spirits
session by spending the ordinary standard action for concentration. Actual
grapple/pin maintenance uses the shaman's normal Concentration check against
DC 21 without Combat Casting; failure spends the action and ends the session.
Successful handover retains the original duration, cone and accumulated study
stage. It grants no aura report and schedules further study no earlier than
one round later. Ended/expired sessions cannot be revived through handover.
English controls distinguish guide-maintained observation from standard-action
study and expose the native handover operation.

This applies ordinary concentration maintenance to returning ownership; Guide
Magic's printed free action assigns the guide, not a free standard action to
the shaman. Other concentration spells, direct assignment switching, automatic
source suppression and level-loss handling remain unfinished. Source: Complete
Divine printed p.18, Guide Magic; PHB/SRD Concentration maintenance and grapple
DC 20 + spell level: https://www.d20srd.org/srd/skills/concentration.htm .
No tests, compilation checks or audits were run.


Unverified implementation continuation — Guide Magic / Detect Spirits:
Spirit Shaman 10 can assign the guide to an actual ongoing Detect Spirits SLA
as a free action, after all existing injury checks are resolved. Native session
ownership prevents another assignment on that path. Standard actions and spell
casting no longer drop this guided session; subsequent staged reports do not
spend the shaman's standard action. Native injury, grapple and self-environment
checks do not interrupt the unexposed guide. Maximum SLA duration remains in
force, including expiry while the shaman is incapacitated. Staged aura reports,
cone observations, existing barriers and overwhelming-aura consequences remain
separate; this does not grant immediate round-three knowledge or another actor.
English controls expose assignment and current maintenance ownership.

Guide Magic is not complete: other concentration spell/SLA paths, changing or
returning assignments, source-specific guide suppression and post-level-loss
lifecycle still require integration. Incapacitated observers cannot submit new
observations, even though guide concentration itself is retained. Required
checks intrinsic to another maintained spell must use the shaman's normal
Concentration modifier when that spell is integrated. Source: Complete Divine
printed p.18, Guide Magic, primary source
https://dtdnd.neocities.org/books/player/CompleteDivine.pdf .
No tests, compilation checks or audits were run.


Unverified implementation continuation — possession ending lifecycle:
actual source-resolved possession endings now remove only the matching current
host/possessor record and preserve onset, original source and ending evidence.
This operation grants no action, dispel, expulsion or 24-hour ban. Native
successful Exorcism archives the same record with its unique attempt identity
before creating the printed same-host/same-possessor ban. Later registration
cannot reopen an archived possession or overwrite an overlapping host interval;
historical backfill and same-second ordering remain unsupported. English
controls expose ongoing endings and archived records. Ending registration does
not remove independent spell/control effects or determine body placement.

Source inspection found no native charm/domination execution framework to which
Blessing of the Spirits can yet attach full control suspension/resumption.
Confusion is not a caster-controlled ongoing command effect and is not blanket
suppressed. These protections remain unfinished, alongside summoned contact and
all other outstanding sourcebook abilities. Source: Complete Divine printed
pp.17–18, Blessing of the Spirits and Exorcism; Protection from Evil,
https://www.d20srd.org/srd/spells/protectionFromEvil.htm .
No tests, compilation checks or audits were run.


Unverified implementation continuation — blessing status history:
native Blessing of the Spirits instances now retain sourced creation,
suppression, restoration and ending events. Recreating a dispelled/dismissed
blessing archives the previous instance instead of losing its protection
history. Duplicate suppression/restoration entries are rejected. Possession
registration evaluates the actual onset against every recorded blessing interval,
including an ended prior instance; present suppression no longer decides a
historical onset. Prior possession remains in place when a later blessing starts.
English controls expose the stored status history. Legacy records without an
interval history block overlapping historical adjudication rather than inventing
one; events sharing a historical second need ordered-event support. Historical
spirit classification is still based on currently supplied creature facts, so
past body/category changes remain unsupported. Mental-control suspension,
summoned contact, automatic dispel integration and the remaining class/sourcebook
scope are unfinished. Source: Complete Divine printed p.17; Protection from Evil
possession protection and existing-possession exception,
https://www.d20srd.org/srd/spells/protectionFromEvil.htm .
No tests, compilation checks or audits were run.


Unverified implementation continuation — spirit blessing contact and possession:
the prior deflection addition was a defense query only, not a completed incoming
attack integration. Ghost Warrior's external incorporeal contact resolver now
requires the supplied normal AC to match that native query while a blessing is
active, making its typed adjustment an actual contact gate. Exceptional external
AC components still require integration; confirmed weapon-hit entry and self-cast
rays are not newly resolved attack-roll paths.

Actual possession registration now records immutable sourced onset separately
from entry time. An active unsuppressed self blessing rejects a new possession
from a currently classified spirit; a possession predating the blessing is
retained rather than expelled. The English blessing panel supports actual onset
registration without requiring level 13. This registration does not execute a
possession ability or mental control. Historical suppression intervals, past
creature-category changes, timing within the same encounter second, ongoing
control suppression/resumption and summoned bodily-contact prevention remain
unfinished. Source: Complete Divine printed p.17, Blessing of the Spirits;
Protection from Evil, possession barrier and preexisting-possession exception:
https://www.d20srd.org/srd/spells/protectionFromEvil.htm .
No tests, compilation checks or audits were run.


Unverified implementation continuation — Blessing of the Spirits deflection AC:
the shared `knight_ac_against` incoming-defense query now applies the active,
unsuppressed blessing against a currently classified spirit attacker. A native
sourced baseline binds the deflection bonus already included in derived normal
and touch AC; only the positive difference up to +2 is added. A stale total
blocks the calculation instead of stacking an invented bonus. English controls
record the baseline without granting an effect. Dismissed/dispelled/suppressed
blessings grant no adjustment. This integration does not establish coverage of
all weapon, spell-ray, external touch or contact-only paths. Mental control,
summoned contact, source-aware native dispelling and other conditional deflection
sources remain unfinished. Equal-total component changes require explicit fresh
source registration; totals alone cannot detect them. Source: Complete Divine,
printed p.17, Blessing of the Spirits, inheriting Protection from Evil's +2
deflection bonus. Primary source: https://dtdnd.neocities.org/books/player/CompleteDivine.pdf .
No tests, compilation checks or audits were run.


Unverified implementation continuation — spirit blessing resistance saves:
The completed self blessing now supplies its actual +2 resistance save benefit
against spirit-origin native spell/SLA effects, delayed enchantment retries and
Chastise Spirits. Current already-included resistance components bind to actual
registered self save totals; stale baselines reject use. The benefit adds only
the excess over existing resistance and takes the highest supported resistance
increase with Augment Familiar rather than stacking it.

Original native cast/SLA records freeze the caster's spirit classification;
effect theft or later creature changes do not substitute the recipient's type.
Legacy unknown classification cannot silently decide a protected save.
Additional astral/spell-created/spirit-folk/telthor evidence is now persistent,
source-bearing and bound to the current creature/body profile, with mandatory
actual expiry for temporary categories. The native spirit classifier also
consumes that evidence. English controls expose the rite, injury resolution,
completion/status, save baseline and actual category records.

Sources: CD p.17 Blessing of the Spirits/What Is a Spirit?; inherited SRD
Protection from Evil typed resistance bonus. Typed AC, mental-control and
summoned-contact defenses, legacy/source corrections, complete nonspell saves
and full interruption/suppression sequencing remain unfinished. No tests,
compilation checks or audits were run.

Unverified implementation continuation — Blessing of the Spirits rite:
Spirit Shaman 4 now has a native ten-minute self rite with actual elapsed-time
completion, initial full-round expenditure and defensive activation check.
An ordinary grapple cannot bypass its long activation time. Native damage
records per-injury Concentration checks at spell level one; continuous damage
uses half its basis, and Combat Casting is not added to injury checks. Native
other actions/casting or incapacity interrupt unfinished work. An interrupted
rite grants nothing and cannot complete later merely because time elapsed.

Completion persists the source and frozen caster level on a self-only blessing
with no timed expiry. Explicit sourced dismissal spends a standard action;
external dispel and suppression do not invent defender actions. Suppression
restoration cannot recreate a dismissed/dispelled blessing. Source: CD p.17
Blessing of the Spirits, inheriting Protection from Evil. This continuation
implements the rite/lifecycle only. Typed AC/save defenses, spirit-origin
qualification, mental-control/summoned-contact protection, full interruption
sequencing and English scene controls remain unfinished. No tests, compilation
checks or audits were run.

Unverified implementation continuation — lingering spirit auras:
Detect Spirits now includes sourced destroyed-spirit residuals with immutable
identity, fixed location/plane, original power, actual destruction time and one
frozen d6. Original faint/moderate/strong/overwhelming strength determines a
1d6-round/minute/ten-minute/day lifetime. Observations report only dim residual
power, count the aura in staged detection and honor the same cone/material/
plane/sight limits. Residuals cannot stun a good observer, regain original power
or follow a moved corpse. Expired records cease detection without being erased
or allowing the same identity to be rerolled.

English controls separate residual locations from creature actors and require
actual destruction evidence; ordinary movement does not create an aura. Sources:
CD p.17 Detect Spirits; SRD Detect Undead lingering-aura table. Automatic
residual creation, full cone geometry/discovery, fractional creature HD, actual
activation injury sequencing and Guide Magic remain unfinished. No tests,
compilation checks or audits were run.

Unverified implementation continuation — Detect Spirits controls/distractions:
English scene controls now activate, study, resolve actual injury checks and
end Detect Spirits. Actor-specific cone, barrier, line-of-sight and additional
spirit-category evidence reaches the same native classifier and staged report;
viewing an aura does not grant ordinary vision. Existing revision checks bind
the indexed observations to the displayed scene. Study consumes its own actual
standard action and requires pending injury checks first.

The shared environmental and resolved-source nondamaging spell distraction
paths now include Detect Spirits at spell level one. Failed checks terminate
that detection rather than accidentally clearing Detect Evil. Existing native
DC, unique-event, no-Combat-Casting maintenance and no-effect-replay rules are
preserved. Sources: CD p.17 Detect Spirits; SRD Detect Undead/Concentration.
Lingering auras, actual activation injury sequencing, automatic cone discovery,
fractional HD and Guide Magic remain unfinished. No tests, compilation checks
or audits were run.

Unverified implementation continuation — native Detect Spirits:
Spirit Shaman 3 now has native at-will SLA activation, concentration and staged
observation based on Detect Undead and the CD spirit classifier. The 60-foot
cone honors sourced stone/metal/lead/wood barriers and same-plane access.
Actual current HD determines faint/moderate/strong/overwhelming aura strength.
Rounds reveal presence, then count/strongest, then strength and location or
direction outside sight. Only a good observer is stunned for one round by an
overwhelming aura at least twice character level; detection then ends. Changing
the cone-area identity restarts the study sequence rather than retaining round
three. Detection does not grant ordinary sight or target/attack permission.

Standard-action/defensive/grapple activation, one-minute-per-class-caster-level
maximum duration including Hamper Magic, actual concentration rounds, grapple
maintenance and native HP/nonlethal injury checks are connected. Other actions,
casting, incapacity or missed maintenance end concentration. Sources: CD p.17
Detect Spirits; [SRD Detect Undead](https://www.d20srd.org/srd/spells/detectUndead.htm).
Lingering auras, activation injuries, noninjury distractions, complete cone
geometry/discovery, fractional HD, Guide Magic and scene controls remain
unfinished. No tests, compilation checks or audits were run.

Unverified implementation continuation — native damage event concentration:
The common HP/nonlethal damage boundary now records actual positive damage,
target, encounter time and continuous-damage status. Incoming weapon damage
binds its resulting events to the original hit; no later operation can invent
an injury by entering a damage total. Recall Spirit activation reads current
native events as well as legacy confirmed weapon hits. Continuous damage uses
half the recorded amount in DC 10 + damage basis + spell level five. Actual
source damage is not applied again.

Weapon/native-event aliases share a duplicate guard, and English controls show
one native event rather than offering both copies of an incoming hit. Legacy
weapon events remain usable when no native event exists. Every selected
check persists the actual damage basis and continuous flag. This includes
native nonweapon, nonlethal and intercepted Shield Ally damage that reaches the
common damage boundary. Source: SRD Concentration; CD p.18 Recall Spirit.
Incapacitation during a pending activation, ongoing damage whose last tick was
earlier than the current event, exact multi-source timing, special bodies and
companion lifecycle remain unfinished. No tests, compilation checks or audits
were run.

Unverified implementation continuation — Recall Spirit activation injuries:
Recall Spirit now accepts distinct current resolved damaging weapon hits that
actually interrupted its activation. Each receives its own actual Concentration
d20 against 10 + damage + spell level five. Combat Casting is excluded from
injury checks, while defensive activation still uses the proper defensive
bonus/DC 20. The source hit's existing HP damage is never applied again.
Duplicate, cancelled, stale or other-target injury evidence is rejected.

Any failed activation check consumes the committed standard action and weekly
use without executing SR, revival or inherited cures. Each injury's hit identity,
damage, die, total, DC and outcome persists on the attempt. English controls
select actual eligible hits with their separate dice. Source: CD p.18 Recall
Spirit; SRD Concentration spell-like activation/injury rules. Nonweapon and
continuous damage, incapacitation during an already-started activation, full
threat sequencing, special bodies and companion lifecycle remain unfinished.
No tests, compilation checks or audits were run.

Unverified implementation continuation — inherited ordinary-affliction cures:
Disease cases and poison exposures now persist an independent ordinary,
magical, supernatural or unknown origin and source evidence. Legacy records
are unknown, not silently ordinary. The native supernatural disease touch
rider records its actual origin; generic externally sourced weapon poison
requires explicit origin evidence. The existing DiseaseOrigin API remains an
alias of the shared native vocabulary. English controls classify a current
case/exposure without curing it or altering its damage.

Successful Recall Spirit removes only ordinary disease cases and closes only
ordinary poison stages, preserving stable poison history indices. Magical and
supernatural cases/exposures, curses and existing nonzero damage/drain remain.
Unknown active origins block recovery before spending the ability. A disease
classified ordinary but carrying a specific cure restriction also requires
source adjudication; its exception is not erased. Failed activation or SR
cures nothing. Source: CD p.18 Recall Spirit; SRD Raise Dead ordinary poison/
disease recovery. Complete affliction-source automation, unstructured status
cleanup, special bodies and activation/companion lifecycle remain unfinished.
No tests, compilation checks or audits were run.

Unverified implementation continuation — Recall Spirit zero-score recovery:
Successful revival now restores only the actual temporary ability damage needed
to raise each damaged zero score to one. It uses native score evaluation to
preserve enhancement components, existing drain and independent penalties,
then applies the shared damage-recovery path for HP/status cleanup. Positive
scores are not fully healed. Intelligence encounter facts update when native
Intelligence damage is restored. Constitution that remains zero after removing
all temporary damage still blocks revival rather than curing permanent drain
or an independent lethal penalty. Failed activation/SR restores no damage;
successful use history persists the exact recovery amounts.

Native ability-damage/drain alive-to-dead transitions now also record the actual
death time without refreshing an already dead target's deadline. Source: CD
p.18 Recall Spirit; SRD Raise Dead's damaged-zero-score clause. Poison/disease
origin and inherited cures, special bodies, full activation injury checks and
companion service/loss reconciliation remain unfinished. No tests, compilation
checks or audits were run.

Unverified implementation continuation — Recall Spirit harmless resistance:
Recall Spirit now resolves nonwaived target SR using an actual caster-level
d20, Spirit Shaman class caster level, native Hamper Magic and acquired Spell
Penetration/Greater Spell Penetration bonuses. The check has no automatic
natural-1/20 result and is distinct from a saving throw. Failed activation
Concentration spends the action/use without executing SR; failed penetration
also spends both, preserves the corpse and leaves the death deadline unchanged.
Actual SR check terms and outcome persist on the attempt. English controls
expose the separate roll alongside explicit harmless-SR waiver.

Sources: CD p.18 Recall Spirit; SRD Raise Dead's harmless SR and spell-like
ability/penetration rules. Exceptional SLA caster-level advancement/penetration
policies, full activation injuries, poison/disease and zero-score recovery,
special bodies and companion lifecycle remain unfinished. No tests, compilation
checks or audits were run.

Unverified implementation continuation — Recall Spirit revival transaction:
Spirit Shaman 11 can now activate native Recall Spirit within six encounter
seconds of the actual recorded death. Free/willing soul, eligible intact body
and death cause, touch/plane access, HP profile and appropriate creature/body
type are required. One standard action and the weekly use are committed before
defensive/grapple Concentration outcomes; failure consumes both without revival.
Success marks the actual death revived and restores -1 HP, stable/unconscious,
without level/HD, Constitution, spell, XP or possession loss. Each attempted
activation persists its source evidence and outcome. English controls expose
the qualification and activation inputs. The SLA charges no material component.

Sources: CD p.18 Recall Spirit; [SRD Raise Dead](https://www.d20srd.org/srd/spells/raiseDead.htm).
Existing poison/disease requires inherited ordinary/magical cure classification,
and zero ability scores require damage/drain recovery, so those combinations
remain explicitly blocked. Nonwaived SR penetration, special bodies, complete
activation injuries and native familiar/mount resurrection/loss reconciliation
remain unfinished; no silent cure or service restoration is claimed. No tests,
compilation checks or audits were run.

Unverified implementation continuation — authoritative death-time records:
Actual native HP/massive-damage alive-to-dead transitions now persist the
encounter second and source. Observing or refreshing an already dead imported
actor does not invent a current death. Sourced external death registration
requires an actually dead creature and actual past/current time; it cannot
replace an unresolved authoritative death to reopen a revival deadline. English
controls expose the external-event boundary without killing or reviving actors.

Source: CD p.18 Recall Spirit's one-round deadline; SRD Raise Dead restrictions.
This is revival-timing groundwork, not completed Recall Spirit. Automatic
capture for every direct death/ability-score/poison source, full Raise Dead
eligibility and recovery, weekly activation, source defenses and scene revival
controls remain unfinished. No tests, compilation checks or audits were run.

Unverified implementation continuation — Spirit Shaman Exorcism:
Native sourced possession records bind a surviving possessor to a particular
host; recording one does not grant possession or invent mind-control effects.
Spirit Shaman 13 can spend a real full-round action for a class-level plus
current Charisma check against 10 + actual possessor HD + current possessor
Charisma modifier. Negative levels reduce the shaman's level-based contribution;
natural 1/20 do not automatically decide the class-level check. Unique attempt
records retain the original possession evidence. Either outcome spends the
action. Success removes that registered relationship and stores an absolute
24-hour same-possessor/same-host ban; re-registering possession checks the ban.
Other hosts and possessors are unaffected, and the creature need not satisfy
the narrower spirit-target classification.

English controls expose existing possession evidence and the full-round
attempt. Source: CD p.18, Exorcism. The native record does not replace the
possession method's emergence, return to body, location or source-effect rules;
those remain unfinished, as do exceptional access and source suppression.
No radius, source dispel or universal enchantment removal is invented. No tests,
compilation checks or audits were run.

Unverified implementation continuation — Ghost Warrior held-weapon delivery:
A sourced currently held selected manufactured melee weapon now receives the
conditional Ghost Warrior ghost-touch benefit at Spirit Shaman 6 while its
supernatural use is available and unsuppressed. It bypasses ordinary
incorporeal weapon immunity/damage-ignore without granting enhancement, magic
DR bypass, critical/precision immunity removal or cross-plane permission.
Selected-weapon changes invalidate the prior holding evidence. English controls
record holding/suppression; full draw/drop/disarm instance tracking is unfinished.

The native melee path now separately handles ordinary nonmagical weapon
immunity and the 50% magical corporeal-source damage-ignore defense. A queued
percentile binds target and encounter time, is consumed by the next melee
attempt, and cannot be rerolled by Blind-Fight. Ghost Strike, Ghost Warrior
and Weaken Spirits apply their distinct exceptions; independent creature
immunities remain. Native Ki Strike magic traits qualify the relevant unarmed
attacks. Failed contact consumes existing next-attack declarations without
spell delivery or damage-dependent riders. Incorporeal critical immunity stays
unless the attack specifically treats the target as corporeal.

Sources: CD p.17 Ghost Warrior; CAd p.8 Ghost Strike; SRD incorporeal subtype.
Exceptional item ghost touch, incorporeal-source attack profiles, nonmagical
weapon/spell-channel combinations, source suppression, automatic hand lifecycle
and unusual defenses remain unfinished. No tests, compilation checks or audits
were run.

Unverified implementation continuation — Ghost Warrior touch defense:
Spirit Shaman 6 now has a native once-only incoming incorporeal touch-contact
resolver and English controls. It uses sourced complete normal AC instead of
touch AC, validates an actual separate incorporeal attacker, physical reach,
path/plane and surviving defender, then records natural-1/20 contact policy
and the actual attack/defense evidence. The defender spends no action, and the
external attack evidence grants no additional attacker action. Confusion
retaliation bookkeeping observes the attempted attack.

This is contact execution only: incorporeal touch ability damage, energy drain,
spell delivery and physical-weapon damage are not interchangeable. The record
does not apply those effects or grant a critical. Full held-weapon ghost touch,
automatic current typed AC/attack aggregation, exceptional senses/defenses,
ongoing supernatural suppression and source-bound effect delivery remain
unfinished. Source: CD p.17, Ghost Warrior. No tests, compilation checks or
audits were run.

Unverified implementation continuation — Spirit Who Walks:
Spirit Shaman 20 now contributes DR 5/cold iron to actual native physical
mitigation. It remains an independent candidate, using the highest applicable
DR rather than adding separate reductions. Its extraordinary nature does not
use supernatural activation or daily resources. Current Weaken Spirits DR
suppression still applies when the affected shaman is an eligible spirit.

The existing magical-type query treats a humanoid Spirit Shaman 20 as Fey for
spells and magical effects. Shared spell eligibility, tapestry eligibility,
effect-theft targeting and spirit classification consume that query without
permanently rewriting the physical actor or changing ordinary Favored Enemy
identity. A nonhumanoid is not automatically changed by wording that replaces
humanoid treatment. Concurrent Perfect Self/Spirit Who Walks humanoid
replacement lacks acquisition precedence and now rejects that type-sensitive
query rather than inventing an ordering.

Source: CD p.18, Spirit Who Walks. Complete type-sensitive consumers, alternate
class replacements and acquisition precedence remain unfinished. No tests,
compilation checks or audits were run.

Unverified implementation continuation — Spirit Shaman Wild Empathy:
The existing native animal-attitude workflow now accepts Spirit Shaman as an
independent acquired class source. It uses that class's effective level and
current Charisma, shared Handle Animal synergy/companion Link when applicable,
actual observation, 30-foot range, same-plane and uninterrupted interaction
rules, then saves the resulting attitude. It does not import Druid standing
restrictions or Ranger Devoted Tracker advancement into the Spirit Shaman
source. Magical beasts are explicitly rejected regardless of low Intelligence.
Creature-type spelling/case normalization is shared with the English controls.

Source: CD pp.16–17, Wild Empathy. Attitude remains distinct from control or
allegiance. Exceptional shortened interactions, repeated-attempt adjudication,
complete cross-class stacking and externally changing circumstances remain
unfinished. No tests, compilation checks or audits were run.

Unverified implementation continuation — Follow the Guide enchantment retry:
A Spirit Shaman 5 failing an actual native save against an ongoing Enchantment
spell now receives an independent Follow the Guide record, due one round later
at the original DC. Waived saves, immunity/negation and ended effects do not
create it. Slippery Mind records remain separate, so acquiring one ability does
not overwrite the other. English controls resolve the guide retry once at its
actual due event. Current native save modifiers and eligible Countersong apply;
a success ends the original source's self effects without replaying its damage,
resources or action. An already ended effect closes the unused record.

The shared delayed-save implementation retains Slippery Mind's existing
Lucky/Guardian handling, but does not silently reuse its queued reroll identities
for Follow the Guide. Source: CD p.17, Follow the Guide. Nonspell enchantment
sources, complete supernatural suppression provenance, guide-specific
Lucky/Guardian interaction, historical timing and exceptional source effects
remain unfinished. No tests, compilation checks or audits were run.

Unverified implementation continuation — weakened incorporeal ray defenses:
The native single-ray and Eldritch Blast delivery paths now consult a shared
current incorporeal damage-ignore predicate. An active Weaken Spirits record
removes the separate corporeal-source 50% damage-ignore roll. Expiration
restores that defense from the original subtype without permanently editing
the actor. Ordinary concealment, attack rolls, saves, energy defenses and
source/target plane checks continue to resolve independently.

The target remains incorporeal: its normal touch-AC treatment and inherent
critical/precision restrictions are not removed by this feature. Ghost Strike
is a distinct attack-as-corporeal rule and is not automatically granted.
Source: CD p.18, Weaken Spirits. Complete nonmagical physical contact,
incorporeal terrain movement/materialization, area-spell damage and ongoing
supernatural suppression remain unfinished. No tests, compilation checks or
audits were run.

Unverified implementation continuation — Weaken Spirits exchange and defenses:
Spirit Shaman 16 can exchange three Chastise damage dice for each weakening
round, within the actual class-level pool. Will DC remains based on full class
level. Every affected spirit uses the same exchange; successful saves halve
remaining damage and prevent weakening. Failed saves create source-bound timed
records even if no damage dice remain. The existing Chastise API delegates with
zero exchange, preserving its ordinary behavior. English controls expose the
exchange and remaining individual dice.

Native spell defenses return SR zero while weakened, after other SR sources.
Native physical mitigation suppresses DR bypassed by magic, silver, cold iron
or alignment while preserving adamantine-containing, epic-only and unbypassable
entries. Expiry restores derived defenses without rewriting their originals;
multiple timed records do not multiply a numeric penalty. Mixed OR/AND bypass
clauses involving adamantine remain conservatively preserved pending exact
source adjudication. Full incorporeal immunity/miss chance/movement changes and
ongoing supernatural suppression remain unfinished; this is not full completion.
Source: Complete Divine p.18, Weaken Spirits. No tests, compilation checks or
audits were run.

Unverified implementation continuation — Chastise Spirits scene execution:
English controls now submit individual damage d6, actual per-actor Will dice,
conditional massive-damage saves and sourced additional spirit categories to
the native area resolver. The engine discovers affected recipients from the
registered scene; a blank die cannot selectively exclude an eligible ally.
Creature types/subtypes remain the default category evidence. Additional astral
form/body, spirit folk, telthor and spell-created spirit evidence is explicit,
not inferred from mere incorporeality or Astral Plane location. Form submission
uses existing revision protection and does not directly edit HP or resources.

Source: CD p.17, Chastise Spirits and What Is a Spirit?. Weaken Spirits,
exceptional recipient defenses, unregistered scene discovery and durable
source-ledger binding for additional categories remain unfinished. No tests,
compilation checks or audits were run.

Unverified implementation continuation — Spirit Shaman daily spell controls:
English scene controls now expose native meditation start, completion and
interruption, whole daily retrieval with individual supported metamagic and
Heighten choices, and one-time class-specific recovery. Status comes from the
persisted native record. Retrieval changes the actual draft spell selections;
recovery uses actual paid-level history and retains recent expenditure rather
than clearing every class. Thirty selectable variant rows cover the printed
1–20 retrieval table; each row is a distinct variant, not a casting count.
Prior-history input is a human-readable casting timeline, not a reference
project data structure. Forms do not advance time or grant actions implicitly.

The source catalogue's casting boundary now reflects these unverified paths
instead of the obsolete blanket casting prohibition. Timed negative-level
recovery, dynamic metamagic context/payment, exceptional source/cost rules,
complete long-cast accounting and other Spirit Shaman features remain unfinished.
Source: CD pp.15–18; SRD divine recent-casting limit. No tests, compilation
checks or audits were run.

Unverified implementation continuation — Spirit Shaman spell recovery:
A completed, committed meditation now supports one class-specific recovery
transaction at the actual completion time. It restores only Spirit Shaman
slots and retains actual expenditures during the preceding eight hours by
paid slot level. Native casting costs record timestamps/levels/counts before
success/failure resolution, so a failed spell still counts. Initial pre-tracking
history requires explicit complete-source evidence (including empty history)
and bounded actual events; native events cannot be submitted again as external
history. Imported history is retained and cannot be resubmitted at later
recoveries. Recovery provenance is persisted on the meditation.

Generic spell-resource refresh preserves Spirit Shaman expenditure instead of
bypassing its dedicated recovery. Other classes, daily powers, ongoing effects
and retrieved selections are preserved by this recovery. Recovery opens the
native retrieved-variant cast gate; ordinary base-spell entries alone still
cannot authorize a cast or alter the retrieved metamagic. Active timed negative
levels remain explicitly unsupported until their recovery track-choice rule
is integrated; no loss is silently erased.

Sources: CD p.16 daily divine spell recovery; PHB/SRD divine recent-casting
restriction. Complete scene controls, history before encounter clock zero,
unmodeled external casts, exceptional recovery/cost policies and full long-cast
integration remain unfinished. No tests, compilation checks or audits were run.

Unverified implementation continuation — retrieved-variant cast binding:
Spirit Shaman cast preview now uses the latest committed native retrieval
record instead of accepting generic spell knowledge. It requires the exact
retrieved ordered metamagic combination and Heighten choice, and checks that
the source level and adjusted payment still match the stored variant. The
retrieval calculation now shares the existing Improved Metamagic cost policy
with casting. A changed cost cannot silently rewrite the earlier retrieval.
The source's exception to spontaneous metamagic casting delay and Quicken
restriction is represented specifically for retrieval-bound Spirit Shaman casts.

The record also has an explicit recovery-applied gate. It remains false until
the native recovery/recent-cast transaction is implemented, so this continuation
does not yet permit actual casts. Dynamic payment/context features (Sudden,
Instant, Divine Metamagic, Earth, Versatile and Sanctum) need source-specific
integration rather than silently changing a retrieved variant at cast time.
Sources: Complete Divine p.16, Spells; existing native metamagic cost rules.
Spell recovery/recent-cast accounting, scene controls and exceptional modifier
interactions remain unfinished. No tests, compilation checks or audits were run.

Unverified implementation continuation — retrieval-time metamagic variants:
Spirit Shaman retrieval accepts native spell/feat/Heighten selections and stores
each variant separately on its completed meditation. Actually held metamagic
feats and current prerequisites are checked. The shared transformation path
checks supported spell eligibility; ordinary slot adjustments and explicit
Heighten choices consume the adjusted retrieval-level limit and require a
corresponding daily casting capacity. Identical variants cannot be duplicated,
while a spell's base and modified variants can coexist. The ordinary spell
collection retains one canonical base identity; it is not the authority for
which modified variants were retrieved. Unmodified retrieval delegates to this
same transaction and cannot gain a second commit.

Source: Complete Divine p.16, Spells and Table 1–6. Shared-transform unsupported
or parameter-dependent feats remain rejected; Sanctum/dynamic context,
source-specific cost reductions and exceptional retrieval qualifications are
unfinished. Variant-bound casting, no spontaneous casting-time increase,
recent-cast recovery and scene controls remain unfinished, so ordinary Spirit
Shaman casting remains blocked. No tests, compilation checks or audits were run.

Unverified implementation continuation — one-time base spell retrieval:
A completed Spirit Shaman meditation now accepts one atomic whole-selection
commit at its actual completion time. Native list/prohibition, Wisdom access,
daily casting capacity and per-level printed retrieval limits are checked.
Duplicate identical base spells are rejected: retrieving a spell once permits
repeated casts from daily slots, rather than requiring repeated retrieval slots.
Successful commit records canonical selected identities on that meditation,
replaces only the Spirit Shaman spell selections and preserves other classes.
An empty selection is explicit; a second commit cannot fill/change it later.
Changed class level or elapsed time requires an ordered acquisition path rather
than silently using later facts for an earlier meditation.

Source: Complete Divine pp.15–16, Tables 1–5/1–6 and Spells. This continuation
supports unmodified selections only. It does not recover spent slots or daily
powers, and the shared Spirit Shaman casting guard remains closed pending
retrieval-time metamagic, recent-cast recovery restrictions and source-bound
cast validation. Scene controls, later filling of deliberately empty retrieval
slots and prestige/exceptional retrieval progression remain unfinished.
No tests, compilation checks or audits were run.

Unverified implementation continuation — meditation interruption consumers:
Spirit Shaman meditation now records a permanent interruption on successful
native standard/full-round, move, swift or immediate action expenditure, spell
casting and native positive damage to self. It cannot become valid again merely
because conditions later end or an hour passes. Current incapacity, unconscious
or sleeping states, fascination, panic/cowering, stun/daze and Rage also end an
unfinished meditation during shared scene refresh. Completed records remain
unchanged; an interrupted attempt grants neither recovery nor retrieval.

Source: Complete Divine p.16 requires one hour of quiet meditation. These are
native execution consumers of that requirement; they do not replace the final
source evidence for unmodeled interruptions. Actions bypassing shared native
expenditure, external travel/environment events, exact world-calendar timing,
retrieval commitment, recent-cast restrictions and scene controls remain
unfinished. No tests, compilation checks or audits were run.

Unverified implementation continuation — Spirit Shaman meditation lifecycle:
Native persisted records now hold the chosen daily meditation time, class level,
start/completion/interruption times, source evidence and a one-time retrieval
commit flag. Begin requires the fixed chosen time or sourced first opportunity
after missing it, and does not refresh resources. Complete requires at least
3600 elapsed encounter seconds, an unchanged class level, a capable shaman and
explicit evidence of uninterrupted quiet meditation. A completed event cannot
be completed again or replaced by another successful meditation on its recorded
day. Interrupted attempts grant nothing and require a fresh uninterrupted hour.
Starting meditation ends native detection, concentrating music and Augment
Familiar concentration; it creates no new action, familiar or guide actor.

Source: Complete Divine printed p.16, daily meditation and spell retrieval.
The recorded schedule uses encounter-clock daily boundaries. Exact world-time
calendar conversion, automatic interruption on every action/damage source,
one-time retrieved-selection commit/recovery, eight-hour recent-casting rules
and scene controls remain unfinished. Completion alone deliberately does not
reset slots or Chastise Spirits; ordinary Spirit Shaman casting remains blocked
until retrieval is integrated. No tests, compilation checks or audits were run.

Unverified implementation continuation — Spirit Shaman casting capacities:
Tables 1–5 and 1–6 are now recorded as separate native daily-slot and retrieval
capacity rows for levels 1–20. The class casting ability is Wisdom; the existing
separate save-DC policy uses Charisma. Its source spell access is the Druid list,
as divine magic. Ordinary shield proficiency includes bucklers, light and heavy
shields. Retrieved limits describe that day's available selections, not
permanent spell knowledge and not the number of casts per selected spell.

Actual Spirit Shaman casts remain explicitly blocked in the shared cast-preview
path until native daily retrieval and retrieval-time metamagic bindings exist.
Adding a generic known-spell entry cannot bypass this missing rule. This makes
capacity/list/DC data available for the coming retrieval implementation without
silently granting ordinary spontaneous metamagic or increased casting times.
Sources: Complete Divine printed pp.15–16, Tables 1–5/1–6 and Spells.
The one-hour daily meditation, acquisition/expiry of retrieved variants, spending
and recovery integration and scene controls remain unfinished. No tests,
compilation checks or audits were run.

Unverified implementation continuation — native Spirit Shaman class:
A new independent Complete Divine module is included in the default database.
Spirit Shaman now has its printed d8, three-quarter BAB, good Fortitude/Will,
poor Reflex, four skill points, class skills, specific tribal weapons and
light armor/shields. Its internal Spirit Guide grants Alertness through the
native bonus-feat path without creating an encounter creature or familiar.
The full named ability progression is recorded with explicit missing/partial
execution boundaries. Native Chastise Spirits now has an actual class-level
identity rather than relying on an absent class definition.

Source: Complete Divine printed pp.15–18. The class's spellcasting is not
misrepresented as ordinary spontaneous casting: daily retrieval, Wisdom access
and slots, Charisma DCs and retrieval-time metamagic are not yet integrated.
No casting track is enabled until those rules exist. Source-specific shield
scope, Alertness choice/history handling, other abilities and scene controls
remain unfinished. No tests, compilation checks or audits were run.

Unverified implementation continuation — Chastise Spirits area execution:
The Spirit Shaman engine now has an atomic standard-action area pulse using
the native spirit classifier, 30-foot same-plane range and line of effect.
Every eligible registered spirit needs a Will die; a caller cannot select only
enemies. One class-level d6 pool uses DC 10 + full class level + current Charisma
modifier for half damage, with native Mettle when applicable. Daily capacity is
3 + Charisma modifier, floored at zero rather than inventing a minimum use.
One use/action is spent even with no recipients. Actual HP, temporary HP,
injury concentration and massive-damage rules use the native damage path.
There is no attack roll, incorporeal miss chance, SR or weapon DR. Hamper Magic
supernatural-use restrictions apply before expenditure. All mutation is on the
returned state; rejected requests do not commit partial damage/resources.

Source: Complete Divine printed p.17, Chastise Spirits and What Is a Spirit?.
This API remains unverified and is not full class integration: Spirit Shaman
class/casting data, scene controls, Weaken Spirits exchange, automatic extra
spirit-category provenance and exceptional defenses remain unfinished. Unknown
or omitted unregistered scene creatures cannot be discovered by this operation.
No tests, compilation checks or audits were run.

Unverified implementation continuation — CD spirit classification foundation:
The native Spirit Shaman module now exposes the printed shared spirit-target
classification: Fey, Elementals, incorporeal Undead and the spirit subtype.
Astral form/body, spirit folk, telthor and spell-created spirit categories use
explicit typed additional evidence with a bounded source for the actual actor.
An ordinary incorporeal creature is not automatically a spirit, nor is mere
physical presence on the Astral Plane. Dead bodies and objects cannot stand in
for a separately surviving spirit actor. Classification grants no subtype,
visibility, range, attack, save outcome, class level or spellcasting ability.

Source: Complete Divine, printed p.17, What Is a Spirit? sidebar:
https://dtdnd.neocities.org/books/player/CompleteDivine.pdf.
This is shared native eligibility logic only. Chastise Spirits area damage,
Detect Spirits, Spirit Shaman class/casting integration and the remaining
class abilities are still missing; no class completion is claimed. Additional
category evidence is not yet bound to a native astral/spell/race source ledger.
No tests, compilation checks or audits were run.

Unverified implementation continuation — sensory condition consumers:
Dazzled now imposes its actual -1 on native attack-condition consumers and on
self Spot/Search skill snapshots. It does not penalize every skill or saves.
Auditory Listen execution automatically fails while deaf/deafened instead of
allowing a die or take-10 to overcome absent hearing; independent nonauditory
senses require separate resolution. External opposed Hide/Spot also includes
the fascinated observer's -4 reaction penalty, with the English baseline input
explicitly excluding that native adjustment. Self fascinated Listen/Spot retains
its existing one-time reaction penalty, without adding it to snapshots twice.

Source: PHB/SRD [Condition Summary](https://www.d20srd.org/srd/conditionSummary.htm),
Dazzled, Deafened and Fascinated. These shared consumers support Scout/Ranger
stealth and Bard fascination interactions. Long-term sensory adaptation,
source-specific sensory exceptions and complete external skill provenance
remain unfinished. No tests, compilation checks or audits were run.

Unverified implementation continuation — camouflage opposed observation:
The actual Hide/Spot operation used after Scout/Ranger camouflage and Hide in
Plain Sight eligibility now applies the external observer's native Wisdom
modifier change, negative levels, fear, sickness and dazzled penalty alongside
Cursed Blow and Hexblade curse. Cumulative fear contributes one severity-family
skill penalty; the Hexblade curse is included once through the shared condition
helper. The supplied Spot baseline excludes these native adjustments while
retaining sourced ranks, distance, senses and other nonnative components.
English controls now state that baseline contract. Stale external actors that
need a permanent-level-loss rebuild cannot supply a Spot check.

The adjusted modifier also decides opposed-check ties. No natural-1/20
shortcut, free movement, invisibility, observer-wide concealment or automatic
attack permission is introduced. Source: PHB Hide/Spot opposed checks and
[SRD conditions](https://www.d20srd.org/srd/conditionSummary.htm); CAd Scout
Camouflage/Hide in Plain Sight. Persistent observer-specific hiding state,
complete external skill/item bonus provenance and automatic sensory discovery
remain unfinished. No tests, compilation checks or audits were run.

Unverified implementation continuation — independent precision protection:
The native immunity vocabulary and encounter controls now distinguish
precision-damage immunity from critical-hit immunity. A confirmed manually
registered precision protection prevents Sudden Strike, Sneak Attack, Skirmish
and Insightful Strike through their shared eligibility predicate without
blocking ordinary weapon criticals, Weakening Critical or Wounding Critical.
Ghost Strike does not bypass this independent protection. Existing serialized
immunity records retain their meaning; the new protection is opt-in.

The external incoming-hit precision-component resolver also reads this
protection and the shared critical-immunity predicate. Its redundant blanket
Construct-type exclusion is removed, retaining the LivingConstruct exception.
It does not borrow the player character's pending Ghost Strike for another
attacker. Favored Enemy remains a separate flat-bonus rule.

Sources: PHB Sneak Attack; CAd Sudden Strike and Skirmish; CW p.11 Insightful
Strike's separate immunity wording. This is a registration/execution boundary,
not automatic acquisition of a particular spell, item or monster ability.
Timed source ownership/expiry, immunity restricted only to a subset of precision
features and probabilistic fortification remain unfinished. No tests,
compilation checks or audits were run.

Unverified implementation continuation — shared precision immunity:
Ninja Sudden Strike, Rogue/Spellthief Sneak Attack, Scout Skirmish and
Swashbuckler Insightful Strike now use one native precision-immunity predicate.
It retains living-target/body eligibility, inherent or explicitly recorded
critical-hit immunity and ordinary incorporeal immunity. An active Ghost Strike
removes only the incorporeal gate for its attack. Insightful Strike now receives
that same attack-as-corporeal treatment. Its weapon, armor/load and Intelligence
requirements remain separate, as do each other feature's trigger and perception
conditions. No pending Ghost Strike means no corporeal-treatment benefit.

Removing duplicate blanket Construct-type exclusions preserves the native
LivingConstruct body's ordinary susceptibility consistently across all four
paths; a separately registered critical-hit immunity still prevents the extra
damage. This does not implement probabilistic fortification or erase any
recorded protection. Complete fortification resolution, source-specific
precision-only immunities and ranged/spell Ghost Strike remain unfinished.
Sources: PHB Sneak Attack; CAd Sudden Strike, Skirmish and p.8 Ghost Strike;
[CW p.11 Insightful Strike](https://trowa.big-metto.net/CORE_-_Complete_Warrior.pdf).
No tests, compilation checks or audits were run.

Unverified implementation continuation — inherent anti-flanking traits:
The native melee-flank queue rejects Elemental and Ooze targets, and rechecks
their current types when consuming the queued attack adjustment. A previously
recorded flank cannot survive a change to either type merely because positions
and encounter time stayed the same. This covers ordinary flanking,
Swashbuckler Improved Flanking and Phantom Threat's delegated flank path.
Neither a supplied qualifying-flank flag nor the illusion removes a printed
anti-flanking type trait. Other anti-flanking defenses and source-specific
exceptions still require implementation/evidence as previously documented.

The preceding critical-hit type derivation also preserves the existing
LivingConstruct body-profile exception: Construct creature type alone does
not grant that profile ordinary construct critical immunity. Independently
registered immunity still applies. Complete subtype-specific exception
provenance remains unfinished.

Sources: Revised SRD
[Types and Subtypes](https://www.d20srd.org/srd/typesSubtypes.htm), Elemental
and Ooze traits; CW Improved Flanking and Phantom Threat; the existing native
LivingConstruct profile. No tests, compilation checks or audits were run.

Unverified implementation continuation — inherent critical-hit immunity:
Shared native critical-hit immunity now recognizes registered Construct,
Elemental, Ooze, Plant and Undead creature types in addition to body profiles
and separately recorded immunities. This closes the missing Elemental gate in
Ninja Sudden Strike and Scout Skirmish and applies the same inherent protection
to weapon critical confirmation and other consumers of the shared predicate.
Ghost Strike's attack-as-corporeal treatment does not bypass this independent
type immunity. Registering only a creature type no longer requires duplicating
its critical-hit immunity manually. The change derives only critical-hit
immunity, not every trait of these types.

Source: Revised SRD
[Types and Subtypes](https://www.d20srd.org/srd/typesSubtypes.htm), the five
named type trait sections; CAd Sudden Strike/Skirmish and Ghost Strike.
Specific creatures or effects that expressly remove a default type immunity
need source-bound override provenance; that override model remains unfinished.
The shared predicate does not infer such an exception from an anatomy checkbox.
No tests, compilation checks or audits were run.

Unverified implementation continuation — Ghost Strike precision damage:
Native Ninja Sudden Strike, Rogue/Spellthief Sneak Attack and Scout Skirmish
now treat the target's incorporeal subtype as corporeal for an attack covered
by a currently active Ninja Ghost Strike. This applies the printed attack-as-
corporeal rule to the precision-damage eligibility gates; it does not erase
an independent creature-type or registered critical-hit immunity. Actual
anatomy, reachable vitals, perception/concealment and each feature's ordinary
trigger still apply. Merely possessing Ghost Strike does not qualify: the
pending use must remain active and unsuppressed when damage is evaluated.
The existing next-attack consumption and no-critical-multiplication rules
remain in force. No target subtype is permanently rewritten.

Source: Complete Adventurer p.8, Ghost Strike, with the printed Sudden Strike,
Skirmish and PHB Sneak Attack restrictions. This is an implementation of the
attack-as-corporeal wording, not a claim of a separately published erratum.
Native ranged/spell Ghost Strike delivery and complete independent immunity
provenance remain unfinished. No tests, compilation checks or audits were run.

Unverified implementation continuation — detection concentration ownership:
The shared standard-action expenditure now ends Detect Magic and Detect Evil
concentration when another standard action is performed. A dedicated native
maintenance expenditure preserves only the selected existing detection, while
still enforcing the same own-turn/action limits and ending competing
concentrating performances, communes and Augment Familiar concentration.
Spellthief/Warlock Detect Magic and Paladin Detect Evil study operations use
this path. Failed grapple maintenance uses ordinary expenditure and ends the
session; it cannot revive either detection. Activation still creates a new
session only after spending its action. Passive Arcane Sight is unaffected,
but its standard-action creature focus interrupts a concurrent detection.

Sources: PHB/SRD concentration-duration spells require a standard action to
maintain, Detect Magic and Detect Evil; existing native ordinary-action model.
Exceptional abilities that explicitly permit simultaneous concentration or
extra-action maintenance require their own source-specific implementation.
This does not introduce interruption on ordinary movement or passive reports.
No tests, compilation checks or audits were run.

Unverified implementation continuation — Paladin grappled Detect Evil:
The ordinary study API now delegates to a maintenance path requiring an actual
Concentration d20 while grappling, grappled or pinned. DC 21 includes Detect
Evil's first spell level. A failed check spends the attempted standard action
and ends detection before reporting new aura information or triggering an
aura-based stun. Successful maintenance continues the existing staged report
and overwhelming-evil rules. Combat Casting is excluded because this is
maintenance, not casting or activating an SLA. The native ordinary-action gate
also applies; the original API cannot bypass the grapple check. English scene
controls expose the conditional die. An unrelated grapple die is rejected.

Sources: PHB/SRD Paladin Detect Evil;
[Concentration](https://www.d20srd.org/srd/skills/concentration.htm), grapple DC
and spell-level footnote. Complete grapple action adjudication, exceptional
ability replacements and historical modifier replay remain unfinished.
No tests, compilation checks or audits were run.

Unverified implementation continuation — grappled Detect Magic maintenance:
Spellthief and Warlock share a native study-round path that now requires a
Concentration check while the observer is grappling, grappled or pinned. DC 20
includes the zero-level Detect Magic spell. Maintaining an existing effect does
not receive Combat Casting's casting/activation bonus. A failed check spends
the attempted standard action, ends the session and grants no new aura report;
the original daily expenditure is retained. A successful check continues the
existing area/study-round and duration rules. The old API cannot bypass the
check, and an irrelevant grapple die is rejected. English controls expose the
maintenance die without granting a new action or casting a new ability.

Source: Revised SRD [Concentration](https://www.d20srd.org/srd/skills/concentration.htm),
grappling/pinned DC and spell-level footnote; CAd Detect Magic and CAr Detect
Magic. Full grapple action adjudication, historical modifier replay and
corresponding integration for other detection abilities remain unfinished.
No tests, compilation checks or audits were run.

Unverified implementation continuation — Spellthief Arcane Sight creature focus:
The standard-action creature-focus operation now uses the shared ordinary-action
eligibility gate before spending its action. It rejects focus during Rage,
because this particular observation requires concentration even though the
ongoing Arcane Sight effect does not. Registered observer and subject must also
occupy the same encounter plane; a caller-supplied visibility flag does not
grant cross-planar perception. Rejected attempts do not spend an action or
alter the existing sight duration or daily-use ledger.

Sources: Complete Adventurer p.17, Arcane Sight; Revised SRD
[Arcane Sight](https://www.d20srd.org/srd/spells/arcaneSight.htm), creature-focus
paragraph; PHB/SRD Rage concentration restriction. Special senses that explicitly
permit cross-planar observation, automatic creature-resource discovery and a
fully native external-actor sensory model remain unfinished. Passive aura
observation is not converted into a concentration action by this change.
No tests, compilation checks or audits were run.

Unverified implementation continuation — familiar Intelligence/natural armor:
The ordinary familiar's printed effective-level 1–20 Intelligence base and
natural-armor adjustment now have an actual encounter synchronization path.
The operation replaces only the previously included Intelligence base and
familiar armor adjustment, preserving species armor, other registered score/AC
components and ability damage/drain. It changes normal AC, not touch AC. A
current binding can be reused without stacking growth twice; changed raw INT,
normal AC or master identity requires fresh component evidence. The current
encounter Intelligence fact must agree with native score evaluation and is
updated consistently when present. No skill ranks, status recovery or healing
are inferred from the base Intelligence change.

English controls expose the actual included components and their source.
Epic/unusual progression, active-player familiar character-sheet integration,
automatic synchronization after every progression/effect change and automatic
typed component extraction remain unfinished. This is an explicit sourced
transaction rather than proof of those pending systems. Source:
[SRD Familiar progression table](https://www.d20srd.org/srd/classes/sorcererWizard.htm#familiars),
Natural Armor Adj. and Int. No tests, compilation checks or audits were run.

Unverified implementation continuation — familiar unwilling touch attack:
The designated familiar now has an ordinary corporeal melee-touch attack path
alongside willing contact. It uses the familiar's separate spell-touch base
terms, actual sourced Weapon Finesse choice and shield check penalty, and
native attacker fear/sickness/curse/prone/negative-level adjustments. The
target uses registered touch AC plus existing ability/stun/helpless/blind/prone
and Heroics adjustments. Other attack/AC circumstances require bounded sourced
components explicitly excluding those native adjustments. The master's attack
feats, Kiai, root flanking queue and natural-weapon physical damage are not
copied to the familiar.

Natural 1 misses and natural 20 hits before a required miss-chance check.
The effective non-incorporeal miss chance is sourced, with native blindness
and self-target Aura of Unluck floors retained. An actual contact on natural
20 confirms a damaging-spell critical unless native/type critical immunity
applies; the shared spell resolver handles the confirmed spell damage. A miss
records the actual external action/attack but preserves the charge and causes
no target save, SR check or effect. Contact spends one touch even if saved or
resisted. Structured outcomes retain only percentile/confirmation rolls used.

Incorporeal delivery, exceptional perception/fortification/reroll/expanded
critical rules, forced fear/confusion and grapple actions, full familiar turn
tracking and complete automatic modifier derivation remain unfinished. The
form requires an ordinary resolved context and external standard-action
evidence; it does not prove a native external-actor action ledger exists.
Sources: [SRD Touch Attacks/Holding the Charge](https://www.d20srd.org/srd/combat/actionsInCombat.htm#touchAttacks)
and [Complete Arcane](https://www.rpg.korliane.org/DnD/Supplements/d20/Complete%20Series/Complete%20Arcane.pdf),
printed pp.72–73, weaponlike spells. No tests, compilation checks or audits
were run.

Unverified implementation continuation — familiar spell touch ability choice:
A separate typed spell-touch calculation now uses master BAB, the familiar's
own Strength modifier by default, and actual size. Choosing Dexterity requires
the familiar's own sourced Weapon Finesse possession, not the master's feat.
The ordinary familiar natural-weapon rule choosing the higher STR/DEX modifier
is not silently applied to a spell melee touch attack. Explicit possession
facts do not purchase/grant a feat or infer acquisition prerequisites; an
animal's legitimate bonus feat may supply the source. Current physical ability
changes continue through the existing native score path.

English controls distinguish natural attack terms from spell-touch terms and
record the ability choice. These remain base terms, not completed unwilling
attack execution. Shield armor-check penalties with finesse, automatic animal
feat/profile derivation, concealment, criticals, situational modifiers and
full familiar action tracking remain unfinished. Sources:
[SRD Familiar Attacks](https://www.d20srd.org/srd/classes/sorcererWizard.htm#familiars)
and [Complete Arcane](https://www.rpg.korliane.org/DnD/Supplements/d20/Complete%20Series/Complete%20Arcane.pdf),
printed p.73, Weapon Finesse under weaponlike spell feats. No tests,
compilation checks or audits were run.

Unverified implementation continuation — familiar held-touch status/contact:
Native refresh now removes an orphaned designation only when it no longer
matches a live held charge. A missing/dead familiar or unavailable ordinary
identity instead marks delivery unavailable while retaining the original
charge data; absence of evidence is not treated as a new dismissal, charge
transfer to the master, or automatic spell destruction. Native familiar
lifecycle edits and explicit HP death recording refresh this diagnostic.
Current qualification is still checked at actual delivery.

A separate sourced incidental-contact operation now consumes one familiar-held
touch for actual contact with a registered object only when the original
native spell profile explicitly excludes objects. It checks familiar identity,
level, Su eligibility, physical contact/path/reach and plane, rejects reused
event IDs, and clears the designation through the shared discharge path on
exhaustion. It grants no action/movement and infers no object damage or effect.
Potentially eligible or unclassified object spells require source-specific
resolution rather than being silently discarded. English controls expose the
unavailable reason and contact record. Unwilling attacks, complete external
action tracking, ambiguous suppression/qualification-loss outcomes and valid
object effects remain unfinished. Sources:
[SRD Deliver Touch Spells](https://www.d20srd.org/srd/classes/sorcererWizard.htm#familiars)
and [SRD Holding the Charge](https://www.d20srd.org/srd/combat/actionsInCombat.htm#holdingTheCharge).
No tests, compilation checks or audits were run.

Unverified implementation continuation — familiar willing touch delivery:
The designated familiar can now deliver the one held charge to a willing
recipient through the native spell-defense/impact resolver. It validates the
current familiar qualification, supernatural-use gate, ability to act, actual
familiar reach, local plane and an explicit familiar-to-recipient physical
path. Original caster identity, CL, DC, class source and SR ownership remain
unchanged; the initial delivery's plane origin uses the familiar's current
plane rather than the original caster's casting plane. No continuing
master/familiar range leash is introduced.

An actual external familiar standard-action event and source are required and
recorded once. The path grants no master/familiar action or extra spell slot.
Contact advances the existing touch sequence and spends one touch even if a
save or SR prevents the effect. Exhaustion clears the designation through the
existing discharge path. Master incidental object contact cannot discharge a
charge held by the familiar. English held-touch controls expose the willing
delivery and retain target saves/SR rather than automatically waiving them.

Unwilling attack/critical resolution, complete familiar action-turn tracking,
grappled delivery, familiar incidental object contact, source/ability loss
cleanup, stolen casting and simultaneous-sharing combinations remain
unfinished. External action evidence is not an implemented familiar turn
ledger. This supersedes the earlier designation-only boundary. Source:
[SRD Deliver Touch Spells](https://www.d20srd.org/srd/classes/sorcererWizard.htm#familiars).
No tests, compilation checks or audits were run.

Unverified implementation continuation — familiar touch designation:
A native ordinary-touch casting wrapper now validates a current self-owned
ordinary familiar, effective familiar progression level 3, actual contact at
casting, scene reach/path/plane and the supernatural-use gate before paying
for the master's spell. It records the familiar as toucher on the one existing
held charge; it neither duplicates charges nor allows a later after-the-fact
handoff. Master ordinary touch delivery refuses a charge assigned to the
familiar. The shared discharge path clears the designation, including when
the master casts another spell. Failed casting preserves the committed failed
result and creates no designation. The effective-level helper is shared with
familiar SR rather than substituting Hexblade spell caster level.

This is designation/lifecycle groundwork, not completed touch delivery.
Familiar attack resolution and action economy, original-caster versus delivery
actor plane handling, accidental contact, death/suppression, stolen touch
casting, range-changing overrides and simultaneous Share Spells combinations
remain unfinished. The English form explicitly states that actual familiar
delivery is unavailable. No permanent five-foot or empathic-link-distance
limit is invented after the casting-time contact requirement. Source:
[SRD Deliver Touch Spells](https://www.d20srd.org/srd/classes/sorcererWizard.htm#familiars),
and Complete Warrior printed p.7. No tests, compilation checks or audits were run.

Unverified implementation continuation — ordinary familiar Share Spells:
The ordinary familiar now enters the existing native one-casting sharing path
through a sourced current self-owned familiar identity. Share Self requires
five-foot initial distance and records a familiar-specific continuing link;
native movement/refresh ends that link irreversibly after leaving five feet
or losing the ordinary familiar relationship. Personal Instead uses a Personal
spell delivered by touch and does not acquire a continuing five-foot leash.
Creature-type exclusion is waived through the existing shared-delivery model;
recipient defenses remain independent. Ordinary casting is used, not an SLA.

The English casting form permits one spell to share with distinct familiar,
animal companion and/or called special mount recipients simultaneously, paying
one set of costs/actions. Personal Instead remains a single-recipient mode.
Failed native casting now returns its committed failed result before attempting
to clone an effect, preserving spent slots/components/actions instead of
discarding the failed transaction. Area-damage spells merely including the
master are rejected as evidence of a spell cast on self.

Full non-damage area/target classification, every shared spell impact, unusual
familiar profiles, external master sharing, concentration-effect transfer and
alternate movement/lifecycle entry points remain unfinished. This is native
delivery integration, not proof that every spell's effect executes. Source:
[SRD Familiar Share Spells](https://www.d20srd.org/srd/classes/sorcererWizard.htm#familiars)
and Complete Warrior printed p.7, Familiar. No tests, compilation checks or
audits were run.

Unverified implementation continuation — familiar proximity Alertness:
The native feat-membership path now grants self the existing Alertness feat
while a consistent sourced ordinary familiar is within the master's recorded
physical touch/arm reach on the same plane, with no blocking physical path.
Unknown scene positions do not imply proximity. Moving away, losing the
relationship/profile or the familiar's death removes this source on the next
evaluation; it is not persisted as a purchased feat or spent feat slot. The
existing single Alertness entity supplies its Listen/Spot benefits, so another
copy already held does not add a second bonus. No consciousness requirement
unsupported by the familiar's passive text is imposed on a sleeping familiar.

External masters' precomputed skill totals, unusual familiars, other Alertness
sources such as psicrystals, imported legacy proximity grants, and physical
reach distinctions not represented by the current scene model remain separate
work. Source:
[SRD Alertness](https://www.d20srd.org/srd/feats.htm#alertness) and
[SRD Familiar Alertness](https://www.d20srd.org/srd/classes/sorcererWizard.htm#familiars).
No tests, compilation checks or audits were run.

Unverified implementation continuation — ordinary familiar spell resistance:
Current spell-defense derivation now adds the ordinary familiar's extraordinary
SR source at effective familiar progression level 11: level + 5, taking the
greater value alongside other SR sources rather than stacking. For a self
master the existing single derived familiar progression supplies the level,
including supported Sorcerer/Wizard stacking and Hexblade's level-minus-three
contribution. It does not use total character level or half-level Hexblade
casting. Another master requires a separately sourced effective familiar level;
missing facts do not silently disable a potentially applicable SR source.
Current ordinary identity and relationship gate the benefit; retirement or
conversion removes this derived source, and dead actors receive none from it.

The shared spell/SLA SR check, lower-resistance facts and restoration paths
consume the resulting value. A master's spell is not exempt merely because
the target is its familiar. External actor action/turn evidence for lowering
SR still follows the existing explicit-fact boundary. Unusual familiars,
unsupported master progression sources, manually entered legacy SR attribution
and complete alternate actor lifecycle integration remain unfinished. Sources:
[SRD Familiar Spell Resistance](https://www.d20srd.org/srd/classes/sorcererWizard.htm#familiars)
and Complete Warrior printed p.7, Familiar. No tests, compilation checks or
audits were run.

Unverified implementation continuation — ordinary familiar Improved Evasion:
Current encounter protection derivation now grants Improved Evasion from a
consistent sourced ordinary-familiar profile, current master relationship and
living-body magical-beast type. It is derived at use time rather than written
as a permanent manual protection flag. Thus native death/dismissal retirement
or ex-Hexblade conversion that clears the familiar relationship stops this
source from granting the ability. The familiar's extraordinary version has
no Monk/Rogue armor limitation; the existing helplessness, unconsciousness,
paralysis and bound/squeezing restrictions still apply in the shared resolver.
Successful Reflex-half attacks deal no damage and failed saves deal half;
waiving the save does not produce a free failed-save benefit. No Hamper Magic
supernatural-use gate is added to this extraordinary ability.

The source depends on the explicit ordinary-familiar profile; guardian/improved
exceptions and other unmodeled sources require their own rules. Exceptional
forms, all nonspell attack entry points and previously manual protection flags
are not proven integrated by this change. Sources:
[SRD Familiar Improved Evasion](https://www.d20srd.org/srd/classes/sorcererWizard.htm#familiars)
and [SRD Evasion](https://www.d20srd.org/srd/specialAbilities.htm#evasionAndImprovedEvasion).
No tests, compilation checks or audits were run.

Unverified implementation continuation — familiar registered save synchronization:
A sourced native transaction now replaces only the base-save components in
the ordinary familiar's registered Fortitude/Reflex/Will totals with the better
of master and familiar base saves. The initial transaction requires the three
actually included base components; later synchronization can reuse a binding
only while the registered totals and master identity still match it. Changed
totals require fresh component evidence. The operation preserves all other
registered modifiers and spell resistance. It does not add current ability
adjustments or Augment Familiar bonuses again: those remain in their existing
native resolver paths. A current resistance-component baseline follows this
known base-only total change without changing its resistance values; an
already stale baseline is not silently legitimized. Repeating with the current
stored binding applies no extra base increase.

English controls expose initial components, source and repeat synchronization.
Automatic synchronization after every master progression/effect change,
unusual familiar and racial-HD profiles, and automatic derivation of imported
registered components remain unfinished. This extends the earlier explanatory
terms into actual defense recording without claiming those pending paths.
Source: [SRD Familiar Basics](https://www.d20srd.org/srd/classes/sorcererWizard.htm#familiars),
Saving Throws. No tests, compilation checks or audits were run.

Unverified implementation continuation — ordinary familiar save terms:
Native typed save terms now compare each ordinary familiar base save (2/2/0)
with its master's base save and add the familiar's own current CON/DEX/WIS
modifier. A self master uses the existing class/gestalt base-save derivation,
without copying ability, item, feat or other save bonuses. An external master
requires separately sourced base-save facts; recorded final defense totals
cannot substitute for those bases. Current familiar ability modifiers include
supported native enhancement differences, damage and penalties. A sourced
ordinary-familiar profile is required so improved/guardian or unusual profiles
do not silently inherit the ordinary animal bases.

English controls expose input provenance and the compared terms. This is a
derived-term calculation, not yet an automatic replacement of registered save
totals or a complete saving throw. Integration of changing master bases with
registered defense components, unusual/racial-HD progression, negative levels,
and the familiar's separate typed bonuses remains unfinished; existing native
save/ability modifiers must not be counted twice. Source:
[SRD Familiar Basics](https://www.d20srd.org/srd/classes/sorcererWizard.htm#familiars),
Saving Throws. No tests, compilation checks or audits were run.

Unverified implementation continuation — familiar natural melee attack terms:
A native typed calculation now uses the familiar's sourced master relationship,
the master's total base attack bonus, the higher of the familiar's current
Strength/Dexterity modifiers, and the familiar's actual size modifier. Self
master BAB comes from the current native character snapshot; another master's
BAB must be explicitly present as base BAB in encounter facts. Current familiar
scores include supported Augment Familiar enhancement differences and native
ability damage/penalties. Grid space is not substituted for a missing size
category, and a current attack total is not substituted for master BAB.
English controls explain the individual terms.

This calculation neither executes an attack nor spends/grants a familiar
action. Ordinary animal damage, natural attack count, secondary penalties,
feats, situational attack modifiers and complete familiar attack resolution
remain unfinished. Manufactured/ranged attack rules and exceptional familiar
forms are not inferred from the natural melee formula. Source:
[SRD Familiar Basics](https://www.d20srd.org/srd/classes/sorcererWizard.htm#familiars),
Attacks. No tests, compilation checks or audits were run.

Unverified implementation continuation — native familiar actor/death binding:
A completed native Hexblade ritual can now bind its selected familiar to one
actual living magical-beast encounter actor with sourced identity evidence.
Existing live bindings cannot be replaced through rebinding or ordinary
editing. Native damage refresh and explicit HP death recording capture a
pending death with encounter time and tracked Hexblade level. The Fortitude/XP
loss transaction verifies that death/dismissal matches the bound actor,
retires its service and clears its relationship/derived HP binding. Captured
death must resolve before time or class-level advancement because historical
save-modifier replay remains unimplemented. A later good-alignment edit cannot
erase a previously captured death by treating it as normal-animal departure.

Returning a bound familiar requires completed external resurrection on the
same actor with positive recorded HP before restoring service; selecting a
companion does not resurrect the actor. The relationship is restored without
refund of master XP. Recording that completed external event no longer
requires the master to spend an action or be conscious. English controls
display the binding and pending loss. Imported familiar ownership, alternate
advancement synchronization, familiar death before binding, automatic
resurrection spell/body changes and general familiar attack routines remain
unfinished. Source: Complete Warrior printed pp.7–8, Familiar/Ex-Hexblades,
and SRD familiar relationship/HP rules. No tests, compilation checks or audits
were run.

Unverified implementation continuation — ordinary familiar encounter HP:
A sourced ordinary-familiar HP binding now derives maximum HP from the
registered master's non-temporary maximum, halved and rounded down. Explicit
synchronization preserves the familiar's missing HP, temporary HP and existing
protections instead of initializing an injured creature at full health. It
does not add a second Constitution/HD HP adjustment for Augment Familiar.
The operation requires an existing sourced familiar relationship and living
magical-beast actor, actual master/familiar HP and ordinary-familiar status
without a guardian/improved-familiar exception. Dead actors cannot be restored
through this path. Native HP recording rejects contradictory maxima once
bound; native lethal and nonlethal damage refuse a stale maximum after the
master's HP changes. Ex-Hexblade conversion clears the corresponding derived
HP binding when removing the familiar relationship.

This is an explicit synchronization path, not automatic synchronization across
all master effects, healing and lifecycle changes. Special familiar HP rules,
derived zero-maximum cases unsupported by the current HP model, actor/lifecycle
death coupling and familiar attack routines remain unfinished. Damage-preserving
maximum synchronization is the native bookkeeping policy; no free healing or
resurrection is inferred. Source:
[SRD Familiar Basics](https://www.d20srd.org/srd/classes/sorcererWizard.htm#familiars),
Hit Points. No tests, compilation checks or audits were run.

Unverified implementation continuation — concentration duration metamagic:
The generic Extend transformation no longer treats a plus sign in duration
text as sufficient evidence that a concentration spell is eligible. The SRD
Extend exclusion supplies no explicit composite-duration exception; applying
that exclusion to concentration-plus-tail wording is the current literal
implementation, not a claimed Augment Familiar erratum. The native spell's
close range also fails Persistent Spell's personal/fixed-range requirement.
Source identity guards cover ordinary frozen effect registration and stolen
prepared metamagic before expenditure. Impact resolution rejects contradictory
legacy duration multipliers instead of silently doubling the tail. Generic
range-changing metamagic not modeled by these paths remains separate work.
Any later source-backed exception must be represented explicitly rather than
inferred from punctuation. Sources:
[SRD Extend Spell](https://www.d20srd.org/srd/feats.htm#extendSpell),
[SRD Persistent Spell](https://www.d20srd.org/srd/divine/divineAbilitiesFeats.htm#persistentSpell),
and [Complete Warrior](https://trowa.big-metto.net/CORE_-_Complete_Warrior.pdf),
printed p.116. No tests, compilation checks or audits were run.

Unverified implementation continuation — grappled Augment Familiar upkeep:
Maintaining the existing spell while self is actually grappling, grappled or
pinned now requires a Concentration d20 against 20 + the frozen effective
spell level. The operation spends the actual own-turn standard action on
either result and records turn, time, pinned state, die, total, DC and outcome.
Failure leaves the session in its original duration tail; a later attempt
cannot restart it. Ordinary maintenance refuses to bypass the check in a
grapple state, and the special operation refuses a nonexistent grapple.
Pending injury checks still resolve first. Existing turn expenditure prevents
a free reroll after success; failure cannot be retried because concentration
has ended. No new spell components or slot expenditure are imposed merely for
maintaining the already-cast spell. Combat Casting's cast/SLA-only bonus is
not applied to this maintenance check. English controls and records expose
the transition. Native grapple condition creation/escape, other actors'
upkeep, magical weather and partial-only distractions remain separate work.
Sources: [SRD Concentration](https://www.d20srd.org/srd/skills/concentration.htm)
and [Complete Warrior](https://trowa.big-metto.net/CORE_-_Complete_Warrior.pdf),
printed p.116. No tests, compilation checks or audits were run.

Unverified implementation continuation — Augment Familiar distractions:
Ongoing self concentration now has sourced one-time checks for vigorous,
violent and extraordinarily violent motion, entanglement, blinding wind with
rain/sleet, and wind-driven debris. Their base DCs are 10/15/20/15/5/10 plus
the frozen effective spell level. Pending native injury checks must resolve
first. Each outcome records its event ID, source, time, die, total, DC and
success; resolving a known event again is rejected. Failure starts the
original duration tail and cannot restart concentration.

A separate operation binds a current nondamaging spell that actually affected
self through a resolved full, nonresisted outcome. It uses that event's save
DC plus the maintained spell level and derives a unique source-casting/round
key instead of trusting a caller-supplied DC. English controls expose both
paths. Partial-only outcomes, unmodeled magical weather, grappling/pinned
maintenance, external caster upkeep and automatic detection of environmental
events remain unfinished. Multiple actual distractions require separate
checks; none grants a resource refund or a defensive Combat Casting bonus.
Sources: [SRD Concentration](https://www.d20srd.org/srd/skills/concentration.htm)
and [Complete Warrior](https://trowa.big-metto.net/CORE_-_Complete_Warrior.pdf),
printed p.116. No tests, compilation checks or audits were run.

Unverified implementation continuation — Augment Familiar enhancement bonuses:
Native familiar score evaluation now applies the difference between the spell's
+4 enhancement bonus and the enhancement component already included in each
registered STR/DEX/CON score. A sourced baseline binds all three raw scores;
damage/drain remain independent. Larger existing enhancement bonuses are
retained and overlapping copies do not stack. Missing or changed baselines
return explicit errors. Ability/save-delta consumers now propagate those
errors instead of assuming a registered score can never fail evaluation.
This connects current score changes to existing Dexterity AC and
Constitution/Dexterity save adjustment paths. The ordinary frozen spell-defense
resolver now also includes the native resistance difference, in addition to
the shared feature-save resolver connected previously.

English controls record included enhancement components without changing raw
scores. Familiar attack routines, familiar-specific HP derivation, automatic
typed baseline extraction and external source expiry remain unfinished; a
score change alone does not prove those derived behaviors implemented. Other
distractions and concentration transfer limitations remain as recorded below.
Source: [Complete Warrior](https://trowa.big-metto.net/CORE_-_Complete_Warrior.pdf),
printed p.116, Augment Familiar. No tests, compilation checks or audits were run.

Unverified implementation continuation — Augment Familiar resistance stacking:
The shared native save resolver now applies the spell's +2 resistance bonus
only above the resistance component already included in each recorded save.
Multiple copies therefore do not stack, and a larger existing resistance bonus
is retained. A sourced native baseline stores the three included components
and the corresponding recorded Fortitude/Reflex/Will totals. Missing or changed
totals produce an explicit unresolved-baseline error while the spell is active;
absence is not silently interpreted as zero resistance. English controls
require confirmation that the recorded totals exclude the native spell's
contribution. Ending, dispelling or suppressing the effect removes only its
computed difference and does not rewrite the underlying totals.

Automatic baseline derivation from familiar statistics/items, synchronization
when an external resistance source expires without a total change, and the
spell's ability enhancement bonuses remain unfinished. Source:
[Complete Warrior](https://trowa.big-metto.net/CORE_-_Complete_Warrior.pdf),
printed p.116, Augment Familiar; ordinary same-type bonus stacking. No tests,
compilation checks or audits were run.

Unverified implementation continuation — effective concentration spell level:
Native ordinary casting now freezes its resolved effective spell level in the
cast event independently of the base/list level and paid/resource slot level.
Augment Familiar injury DCs use this value, including Heighten. Legacy events
without Heighten may use a recorded original base level; heightened legacy,
stolen or external events without sufficient original level evidence remain
explicitly unsupported. No effective level is reconstructed from a resource
slot, save DC, or the current caster's ability score. This supersedes the
initial all-Heighten rejection described below. No tests, compilation checks
or audits were run.

Unverified implementation continuation — Augment Familiar injury checks:
The shared native HP damage transition now appends injuries to the caster's
ongoing Augment Familiar concentration session. Maintaining concentration is
blocked while injuries are unresolved. A native injury resolves once, in order
and at its recorded encounter time, using the actual Concentration skill total
against 10 + damage + original spell level; continuous damage contributes half
its recorded amount. Natural 1/20 does not automatically fail/succeed and the
defensive-casting Combat Casting bonus is not added. Failure starts the frozen
duration tail at the injury time. Stopping instead of resolving pending
injuries also uses the earliest pending injury time, preventing a delayed stop
from extending the tail. English controls expose each real damage event.

The initial path rejects Heighten when an effective original spell level is
not frozen rather than substituting base level or slot cost. This limitation,
historical modifier replay after time advancement, other distractions,
external caster upkeep, typed bonuses and effect-theft timing remain pending.
Continuous-source classification is inherited from the actual damage caller,
not inferred from amount. Sources:
[SRD Concentration](https://www.d20srd.org/srd/skills/concentration.htm) and
[Complete Warrior](https://trowa.big-metto.net/CORE_-_Complete_Warrior.pdf),
printed p.116. No tests, compilation checks or audits were run.

Unverified implementation continuation — Augment Familiar DR and concentration:
The spell now has its primary harmless Fortitude/SR defense and a native effect
session after successful delivery to the caster's own familiar. Its DR 5/magic
feeds the shared physical reduction resolver; it remains a separate reduction
candidate and does not add to another DR amount. A self-caster session requires
a standard action on a tracked actual own turn to maintain concentration.
Stopping, missing the maintenance deadline, incapacitation or another tracked
standard action starts the frozen original caster-level-round tail; later
maintenance cannot restart a tail. Native ordinary spell casting also ends
self concentration, including swift/immediate spells. Active effect identity,
expiry and existing delivery suppression gate the DR benefit. English controls
expose maintenance and voluntary stopping for all caster classes, including
Sorcerer/Wizard, not only Hexblade.

This remains a partial spell implementation. The +4 enhancement bonuses,
+2 resistance save bonus, distraction/concentration checks, external caster
upkeep, effect-theft concentration transfer and concentration-duration
metamagic exceptions remain unfinished. Encounter turn/timing facts must be
tracked; the session is not proof of those pending rules. Source:
[Complete Warrior](https://trowa.big-metto.net/CORE_-_Complete_Warrior.pdf),
printed p.116, Augment Familiar. No tests, compilation checks or audits were run.

Unverified implementation continuation — Augment Familiar recipient boundary:
The native spell identity now records primary-book range, components, casting
time and concentration-plus-rounds duration text. A shared eligibility guard
requires the actual caster's sourced encounter familiar relationship. It is
used by native casting previews with a selected target and by frozen spell
target resolution, including external or stolen cast origins. A willing ally,
ordinary animal, the caster itself, or another master's familiar does not
qualify merely through type or willingness. Steal Spell Effect recipient
eligibility now evaluates this ownership restriction against the original
caster rather than trusting the caller's transfer flag. The relationship is
source-backed encounter evidence; automatic acquisition-to-actor binding is
still unfinished. Stat enhancement, resistance-save stacking, DR 5/magic and
concentration/tail execution remain unfinished; no structured defense/impact
profile is added to claim those effects already execute. Source:
[Complete Warrior](https://trowa.big-metto.net/CORE_-_Complete_Warrior.pdf),
printed p.116, Augment Familiar. No tests, compilation checks or audits were run.

Unverified implementation continuation — Phantom Threat execution:
The native Complete Warrior spell now has close range, verbal/somatic
components, Will negates, spell resistance and a caster-level-round duration.
A failed defense creates a distinct timed Phantom Threat effect; the existing
mind-affecting/mindless checks also cover this impact. It creates neither a
creature nor an extra attack. A dedicated one-attack flank operation binds
an actual active effect, replaces partner/opposite-side geometry, and retains
explicit resolution of Improved Uncanny Dodge and other anti-flanking rules.
Existing native melee and melee-touch attack/confirmation adjustments consume
the bound queue; expiration, dispel or delivery suppression invalidates it.
The Rogue/Spellthief Sneak Attack gate accepts this bound qualifying flank
while retaining anatomy, vitals, immunity and concealment restrictions. No
convincing-allies dismissal or repeated disbelief save is introduced.

Automatic external anti-flanking defense derivation, attacks by other encounter
actors and generalized effect-based flanking beyond these native paths remain
unfinished. Source:
[Complete Warrior](https://trowa.big-metto.net/CORE_-_Complete_Warrior.pdf),
printed p.118, Phantom Threat. No tests, compilation checks or audits were run.

Unverified implementation continuation — Ex-Hexblade familiar conversion:
A recorded good-alignment transition now closes any unfinished native familiar
ritual. Where a completed native Hexblade ritual proves the familiar's identity
and neither the old nor new character has Sorcerer/Wizard levels, the edit
removes the familiar selection and self-master encounter familiar relationships
and records conversion to an ordinary animal. A separate sourced operation
records the animal's actual departure when possible. This is neither death nor
voluntary dismissal, so it does not roll Fortitude, charge their XP penalty or
start their replacement waiting period. Ordinary editing preserves conversion
and departure history. Class removal alone no longer creates a false
good-alignment fall. Multiclass/imported acquisition ownership, other familiar
granting options, encounter-body statistics conversion and physical departure
automation remain unfinished. Source:
[Complete Warrior](https://trowa.big-metto.net/CORE_-_Complete_Warrior.pdf),
printed p.8, Ex-Hexblades. No tests, compilation checks or audits were run.

Unverified implementation continuation — Hexblade familiar loss and return:
Native ritual-owned familiars now have a sourced death/dismissal operation.
It uses the master's effective current Fortitude save against DC 15, without
spell-only Arcane Resistance or attack-only Mettle. Loss is 200 XP per current
Hexblade level on failure or 100 on success, capped at actual total XP. The
deduction is written to the native advancement XP ledger; historical-build
replay is explicitly unsupported. The familiar selection is removed and a
year-and-day replacement deadline is recorded from sourced campaign-calendar
days per year. A replacement ritual cannot begin before that deadline. Loss
event references cannot be replayed. Ordinary editing cannot change acquired
familiar selection or erase lifecycle records.

An externally completed resurrection may return the same most recently
acquired slain familiar, without a new summoning ritual, familiar level or
Constitution loss, or refund of the master's lost XP. Dismissal is excluded,
and an active replacement ritual must first be interrupted. Resurrection
casting/payment/eligibility, resulting master character-level loss, generic
imported familiar ownership, automatic actor death/body synchronization,
ex-Hexblade normal-animal departure and historical advancement integration
remain unfinished. A calendar entry is not evidence that those paths exist.
Source: [Complete Warrior](https://trowa.big-metto.net/CORE_-_Complete_Warrior.pdf),
printed p.7 Familiar and p.8 Ex-Hexblades. No tests, compilation checks or audits
were run.

Unverified implementation continuation — Hexblade familiar acquisition ritual:
Native persisted ritual records and English controls now support beginning,
interrupting and completing an ordinary familiar acquisition. Beginning requires
active Hexblade 4, a capable registered master, no existing familiar, a supported
ordinary species, and a sourced actual external 100 gp material expenditure.
The same transaction reference cannot be reused. Completion requires 86400
elapsed encounter seconds and confirmation of uninterrupted work; it atomically
adds the one familiar and closes the ritual. Interruption grants no familiar
or automatic refund. Ordinary editing cannot erase ritual history. A prior
completed ritual blocks a fresh acquisition until the pending loss/replacement
lifecycle exists. Historical acquisition, inventory/purse reconciliation,
automatic interruption detection, familiar death/dismissal XP and waiting
period, resurrection and improved-familiar acquisition remain unfinished.
The growth projection now also supplies the combined familiar level to named
master-variable formulas, rather than changing row thresholds alone. Source:
[Complete Warrior](https://trowa.big-metto.net/CORE_-_Complete_Warrior.pdf),
printed p.7, Familiar, and PHB familiar species. No tests, compilation checks
or audits were run.

Unverified implementation continuation — Hexblade familiar growth:
The shared companion projection now adds an active Hexblade's class levels
minus three to the existing familiar master-level contribution. This drives
growth thresholds and master-level formulas rather than using the half-level
spell caster level. An active sole-class Hexblade may start from zero when the
legacy Sorcerer/Wizard master variable is absent; unresolved multiclass base
variables remain diagnostic failures. Multiple familiar selections no longer
produce multiple empowered companions. A sole-class ex-Hexblade receives no
familiar-power projection. Multiclass acquisition ownership is not represented
by the legacy companion record, so full normal-animal conversion/departure is
not claimed. The 24-hour ritual, 100 gp payment, DC 15 Fortitude death/dismissal
save, XP loss, year-and-day replacement restriction and resurrection still
require lifecycle integration. Source: Complete Warrior printed p.7, Familiar
and p.8, Ex-Hexblades; existing SRD Sorcerer/Wizard familiar stacking rules.
[Primary book](https://trowa.big-metto.net/CORE_-_Complete_Warrior.pdf).
No tests, compilation checks or audits were run.

Unverified implementation continuation — Complete Warrior Hexblade spell list:
The native Complete Warrior module now assigns the printed pp.115–116 spell
levels directly through the project's existing independent `spell_lists` model.
The four new book spells have native identities and school/list-level metadata:
Augment Familiar, Phantom Threat, Hound of Doom and Cursed Blade. Their runtime
effects are not implemented by these identities. SRD canonical names map the
printed Nystul's Magic Aura and Tasha's Hideous Laughter to Magic Aura and
Hideous Laughter, and the printed greater variants to existing parenthesized
names. This is list membership, not proof of full spell execution. Source:
[Complete Warrior](https://trowa.big-metto.net/CORE_-_Complete_Warrior.pdf),
printed pp.115–118. No tests, compilation checks or audits were run.

Unverified implementation continuation — Hexblade spells known:
Complete Warrior pp.7–8, Tables 1–1/1–2 now have a native acquisition operation
and English form. The operation requires an active Hexblade, an actual
class-level acquisition declaration, current list eligibility, Charisma and
daily capacity, and space in the printed known-spell limit. Zero-base-slot
entry levels require a bonus slot. One same-level exchange at class levels
12, 15 or 18 is persisted independently of Spellthief records; the exchanged
spell must be at least two levels below the highest currently castable level.
Ordinary editing preserves spent exchange records. Full spell-effect execution,
ordered historical acquisition and advancement-event binding remain
unfinished; this operation does not prove those paths implemented. Source:
[Complete Warrior original book](https://trowa.big-metto.net/CORE_-_Complete_Warrior.pdf),
printed pp.7–8 and 115–116. No tests, compilation checks or audits were run.

Unverified implementation continuation — Hexblade school-focused bonus feats:
class feat acquisitions now support a typed School choice. Hexblade Spell
Focus and Greater Spell Focus are restricted to Enchantment, Necromancy or
Transmutation, reject repeated acquisition for the same school and allow
separate native acquisitions for different schools. Greater Spell Focus
requires actual prior Spell Focus in that school in addition to ordinary
resolved prerequisites. Native school bindings feed the existing feat effect
and school-DC pipeline, preserving its typed stacking rather than adding an
unconditional DC bonus. English controls expose the selected school and all
five printed feat families. Mixed legacy/general repeat acquisitions and
historical/retraining paths remain unfinished. Source: Complete Warrior p.7,
Bonus Feat; PHB Spell Focus and Greater Spell Focus.
No tests, compilation checks or audits were run.

Unverified implementation continuation — Hexblade untargeted bonus feats:
dedicated class slots at levels 5/10/15/20 now acquire Combat Casting, Spell
Penetration or Greater Spell Penetration from the active native catalogue.
Selection enforces normal resolved prerequisites, rejects duplicate grants and
captures the acquisition stats/BAB/skills/held abilities. Grants join ordinary
native feat activation and remain after ex-Hexblade loss of supernatural powers;
they do not consume general feat slots. The editor preserves acquired choices
pending an explicit retraining path. English controls expose each acquired
unspent slot. School-specific Spell Focus/Greater Spell Focus choices and
historical acquisition remain unfinished; no school prerequisite is waived.
Source: Complete Warrior p.7, Bonus Feat. No tests, compilation checks or
audits were run.

Unverified implementation continuation — Hexblade Aura of Unluck:
native free-action activation now enforces Hexblade 12, active supernatural
eligibility, actual own turn and 1/2/3 daily uses at levels 12/16/20. Duration
is three rounds plus positive Charisma bonus. Incoming melee/ranged weapon
events freeze the active 20% miss chance before damage; the shared percentile
resolver takes the highest remaining chance once alongside existing defenses.
True Seeing does not remove unluck, and unluck alone does not grant a melee
Blind-Fight concealment reroll or precision-immunity qualification. A cancelled
attack does not trigger contact Energy Shield damage. External native ranged
spell delivery also captures the 20% ward/unluck defense using its once-only
miss check. Area effects and effects without attack rolls receive no protection.
Forms expose activation and incoming miss checks. Other incoming spell/melee
touch ingestion and complete suppression lifecycle remain unfinished. Source:
Complete Warrior p.8, Aura of Unluck. No tests, compilation checks or audits ran.

Unverified implementation continuation — Hexblade ability-check consumers:
Lucky's ordinary ability reroll and self/external underwater Constitution checks
now use a dedicated ability-check penalty helper. It includes Hexblade curse,
fear and sickness, and excludes Cursed Blow, whose printed penalty covers
attacks, saves and skills rather than ability checks. Skill/save calculations
retain their own existing paths and avoid duplicate curse subtraction.
English Hexblade controls now expose actual free-action curse use, daily
expenditure, active curses and successful-save immunity with current boundaries.
Other ability-check tasks, ranged weapon damage and remaining class features
are unfinished. Sources: Complete Warrior Hexblade curse; Dragon 353 Cursed
Blow. No tests, compilation checks or audits were run.

Unverified implementation continuation — Hexblade curse core execution:
native free-action curse use now requires an active nongood Hexblade, actual
own turn and visible accessible foe within 60 feet. It spends the original
daily use on either save outcome, uses current native Will defenses against
DC 10 + half class level + Charisma, and records source-specific 24-hour
successful-save immunity. Failed saves create one-hour penalties of 2/4/6 at
class levels 1/7/19. Same-family copies contribute only the highest penalty.
Shared attacks, saves, self skills, external Spot/inspired skills and physical
weapon damage consume the penalty. Remove Curse removes all native Hexblade
curse copies without refunding uses or altering save immunity; expired copies
are pruned. Ability-check consumers, full physical-ranged damage, general
curse-dispelling effects and operation forms remain unfinished. Source:
Complete Warrior pp.5–8, Hexblade's Curse and upgrades. No tests, compilation
checks or audits were run.

Unverified implementation continuation — Hexblade Mettle:
native spell/SLA defense resolution now applies Hexblade 3 Mettle to an actual
successful Fortitude or Will save whose ordinary result is half or partial.
It completely negates that delivery, including its non-damage impact, and does
not operate on Reflex, failed saves, waived saves, sleeping or unconscious
recipients. As extraordinary, Mettle remains after good-aligned loss of spells
and supernatural powers and is not suppressed by the Hexblade Su flag.
Structured save results now distinguish `partial` from `half`; without Mettle,
a partial success requires its own lesser-effect transition rather than being
silently treated as half damage. Specific partial spell profiles and nonspell
unusual attack entry points remain unfinished. Source: Complete Warrior p.6,
Mettle. No tests, compilation checks or audits were run.

Unverified implementation continuation — Complete Warrior Hexblade foundation:
the native database now includes previously absent Hexblade statistics,
proficiencies, source-located features and original daily/known casting tables.
Native Arcane Resistance contributes Charisma bonus (minimum +1) only in actual
spell/SLA save resolution, including Slippery Mind's spell retry. It is omitted
from unconditional saves, good-aligned/ex-Hexblade state and explicit native
supernatural suppression. Incremental editor transitions to good retain a fall
record; ex-Hexblade spellcasting and later advancement are rejected. Nonmagical
class benefits remain. Spell-list acquisition, Mettle, curse, familiar, bonus
feats, Aura of Unluck, recovery and full suppression controls remain unfinished.
Hamper Magic's interaction with this passive supernatural benefit is not
silently treated as antimagic and still requires a specific rule resolution.
Source: Complete Warrior pp.5–8, Tables 1–1/1–2, Arcane Resistance and
Ex-Hexblades, original-book excerpts. No tests, compilation checks or audits
were run.

Unverified implementation continuation — original presence save provenance:
failed native/external Frightful Presence delivery now preserves target,
exact encounter source, originating event, original Will DC and expiry.
Knight controls can bind this record directly without re-entering DC or save
type. Manual binding and actual retry both reject contradictions with known
original metadata before challenge expenditure. Same-source overlapping
events with different DCs are marked ambiguous rather than silently selecting
one; those require a dedicated overlap resolution. Repeated matching DCs
retain the longer source expiry. Legacy external fear still needs sourced
facts; this is not automatic coverage of every fear ability. No tests,
compilation checks or audits were run.

Unverified implementation continuation — Knight Call to Battle encounter fear:
the existing source-bound Call to Battle ability path now also binds one exact
encounter fear source, allowing native Frightful Presence conditions to be
removed on a successful original-save retry. Registration requires an active
recipient/source and cannot extend past its recorded remaining duration;
duplicate active bindings are rejected. An ended source cannot spend another
challenge. Successful retries remove only bound fear conditions and shared
finalization updates cumulative fear participation. Staredown is explicitly
ineligible because its opposed level check is not an original saving throw;
Frightful Presence retains Will. Spell bindings and encounter bindings cannot
be mixed into one retry. Original external DC evidence remains required;
complete automatic event-to-retry metadata binding remains unfinished.
Source: PHB II p.27, Call to Battle; Complete Warrior Staredown/Presence.
No tests, compilation checks or audits were run.

Unverified implementation continuation — Frightful Blast ordering and spell fear:
the original Frightful Blast entry confirms that an already shaken recipient
is unaffected by its shaken aspect. Its existing native guard therefore
continues to avoid refreshing or escalating existing fear. A different fear
effect applied after the blast can now escalate the blast's existing shaken
state through the shared cumulative resolver; the former blanket overlap
rejection was removed. Spell-impact Shaken/Panicked creation also registers
source participation before delivery, so subsequent source expiry/removal is
tracked consistently with encounter fear. Identical caster/spell copies do not
manufacture distinct stages. Other fear ingress points, frightened flight,
panicked item dropping and automatic suppression remain unfinished.
Sources: [Complete Arcane p.134, original Frightful Blast
entry](https://anyflip.com/ypmux/rkgb/basic/101-150); Rules Compendium p.53.
No tests, compilation checks or audits were run.

Unverified implementation continuation — cumulative fear provenance:
Staredown and source-specific Frightful Presence now escalate different active
fear sources through shaken/frightened/panicked, while repeat exposure to the
same active source does not add a stage. A separate source-participant record
retains the worst combined stage while any participating effect remains,
without rewriting each effect's own duration. Shared condition queries expose
the effective stage; expiry, removal and shared-link loss stop contributing
when the corresponding source no longer exists. Encounter source identities
and original caster/spell identities prevent duplicate recipient copies from
manufacturing additional stages. Shared finalization prunes exhausted groups.
This does not yet cover every new fear ingress, special fear suppression or
source-specific ceilings such as Frightful Blast; those overlaps remain
explicitly rejected. Unrecorded/orphaned spell-source identity is a boundary.
Sources: SRD Fear; Rules Compendium p.53, Escalating Fear (same-effect exception
and worst-stage duration). No tests, compilation checks or audits were run.

Unverified implementation continuation — same-effect fear reapplication:
Samurai Staredown and source-specific Frightful Presence can now reapply their
own existing encounter condition without inventing escalation. Repeated copies
merge to one source-bound condition retaining the strongest state and longest
remaining duration; a shorter repeat cannot downgrade or shorten it. Separate
source identities remain independent, and different existing fear still requires
unfinished cumulative-fear handling. Original spell fear sources are detected
as separate effects, respecting continuing shared-delivery links. Source: [Rules
Compendium p.53](https://anyflip.com/myubd/wpvi/basic/51-100), original book
Escalating Fear; [SRD Fear](https://www.d20srd.org/srd/specialAbilities.htm#fear).
No tests, compilation checks or audits were run.

Unverified implementation continuation — Samurai blade controls:
scene forms now initialize source-backed readiness, show tracked blades and
invoke native drawing/sheathing. Free draw requires Iaijutsu Master and actual
daisho confirmation; ordinary draw and every sheath spend move actions. Native
sheathing also requires a conscious registered actor, usable current equipment
and an actual open own turn, preventing fallback action accounting or absent
equipment from creating a redraw opportunity. Samurai 20 native draw retains
automatic presence-event creation. Complete automatic hand occupancy, disarm/
drop synchronization, movement-combined drawing and general Quick Draw remain
unfinished. No tests, compilation checks or audits were run.

Unverified implementation continuation — Iaijutsu Master native drawing:
Samurai blades now have source-bound initial drawn/sheathed state and explicit
confirmation of actual daisho identity. Initialization is one-time and does not
create a new fear trigger. Native drawing requires a free hand, actual own turn,
usable equipment and physical capability; ordinary drawing spends a move.
Iaijutsu Master at Samurai 5 permits free drawing only for a confirmed daisho
katana/wakizashi, not every renamed sword. Sheathing still spends a move.
Redrawing an already drawn blade is rejected. Native Samurai 20 drawing feeds
the existing frozen Frightful Presence event directly without charging another
action. Tracked sheathed blades cannot pass the daisho full-attack path through
an external hands checkbox. Drawing as part of movement, general Quick Draw,
complete hand occupancy and dedicated forms remain unfinished. Source: Complete
Warrior p.10, Iaijutsu Master; PHB draw/sheathe actions.
No tests, compilation checks or audits were run.

Unverified implementation continuation — daisho full-attack scene form:
English Samurai controls now accept both actual weapon setups and up to seven
ordered main/off-hand strikes, with independent attack, dice, confirmation,
critical dice and massive-damage-save inputs. Only trailing attacks can be
omitted; the engine still enforces each hand's count and shared full-round
budget. Equipment properties and completed drawing/hand availability remain
scene facts. The source catalogue now records partial execution of all three
Two Swords as One tiers, rather than listing them as entirely unimplemented.
Additional attacks and independent precision/feat declarations for later
strikes remain unfinished. No tests, compilation checks or audits were run.

Unverified implementation continuation — native daisho full attack:
Samurai 2 now has a full-round native two-blade routine restricted to current
masterwork katana/bastard-sword and wakizashi/short-sword identities, one in each
hand. Conditional off-hand counts are one/two/three at Samurai 2/11/16 without
Dexterity or feat prerequisites; main-hand iteratives use actual BAB. Both hands
take -2 for the light off-hand weapon, with -5 per later attack in that hand.
The physical resolver now distinguishes manufactured off-hand Strength damage:
positive Strength is halved, negative Strength is unchanged. Ordinary melee,
natural attacks and Monk routines retain their existing handling. All attacks
use shared damage, critical, precision and first-attack Kiai logic. Omitted
attacks are forfeited; extra attacks from Haste/other sources, full per-strike
declarations, automatic draw/hand state and a dedicated form remain unfinished.
Source: Complete Warrior p.10, Two Swords as One and upgrades; PHB two-weapon
fighting. No tests, compilation checks or audits were run.

Unverified implementation continuation — Daisho bastard-sword proficiency:
Samurai 1 now grants the canonical bastard-sword weapon proficiency through
native class data. Shared melee setup validation recognizes this Daisho
training and allows the actual one-handed choice instead of forcibly changing
every bastard sword to two-handed use. A supported katana uses its canonical
proficiency identity; changing an item's display name does not grant the rule.
The explicit two-handed choice remains available and normal damage handling
uses the chosen grip. These non-Charisma abilities remain after dishonor.
Full Exotic Weapon Proficiency feat identity for other prerequisites, weapon
draw handling and conditional daisho dual-wield routines remain unfinished.
Source: Complete Warrior p.10, Daisho Proficiency; PHB bastard sword handling.
No tests, compilation checks or audits were run.

Unverified implementation continuation — DM-approved Samurai prestige exceptions:
additional compatible prestige classes can now be recorded by canonical native
class identity with an explicit actual DM approval and source. Only prestige
classes qualify. Incremental editor advancement uses approvals already present
before that edit, preventing a same-edit invented exception. Printed Kensai,
Knight Protector and Dwarven Defender exemptions remain inherent. New approval
does not waive prestige prerequisites or clear a permanent lock acquired from
an earlier nonexempt advancement. Dedicated forms expose the source record.
Historical reconstruction, retroactive rulings, revocation and Ronin recovery
remain unfinished. Source: Complete Warrior p.10, Ex-Samurai allowance for
other prestige classes designated by the DM. No tests, compilation checks or
audits were run.

Unverified implementation continuation — Samurai standing and advancement:
completed appropriate atonement can now restore recorded grave dishonor only
with lawful alignment and the feudal lord's offered chance of redemption.
The native record preserves the prior breach and resolution source; daily uses
and permanent multiclass restrictions do not reset. Editor transitions from
lawful to nonlawful retain a dishonor record and cancel pending Kiai, so merely
changing alignment back does not restore powers. Incremental editor advancement
after Samurai into a nonexempt class records a permanent Samurai advancement
lock. Kensai, Knight Protector and Dwarven Defender are the printed exceptions.
Further Samurai advancement is rejected while locked/disgraced/nonlawful.
Historical acquisition reconstruction, DM-authorized additional prestige
exceptions, Ronin recovery and alternative editing/import paths remain
unfinished. Simultaneous nonexempt advancement requires an ordered path.
Source: Complete Warrior p.10, Ex-Samurai. No tests, compilation checks or
audits were run.

Unverified implementation continuation — Samurai presence event sequencing:
blade-draw records now bind the next valid revision. Each consecutive recipient
resolution advances that binding; any unrelated committed transition or change
of encounter second makes the remaining trigger unusable. Legacy records
without the binding cannot activate. Dedicated forms record the source-bound
completed draw and expose unresolved frozen recipients with Will and four d6
facts. They do not grant a draw action, alter equipment hands or bypass fear
overlap rules. Source catalogue completeness remains partial. No tests,
compilation checks or audits were run.

Unverified implementation continuation — Samurai Frightful Presence trigger:
Samurai 20 now records a unique completed blade-draw event from a current
native weapon, freezing Charisma-based DC 20 + modifier, the original 30-foot
opponent set and their HD. The ability is gated by current lawful honorable
standing. Actual draw timing, available hands and blade classification remain
sourced external facts; this operation grants no free draw. Recipient
resolution uses frozen HD: 20+ are immune, up to 4 panic, and 5–19 become
shaken, with four actual d6 duration rolls. Shared fear defenses and source-
specific 24-hour successful-save immunity apply, and each recipient resolves
once per event in the draw's encounter second. Existing fear overlap, full
equipment draw/sheath state and a dedicated form remain unfinished. This is
extraordinary and does not use Hamper Magic's supernatural lockout.
Source: Complete Warrior p.10, Frightful Presence and Ex-Samurai. No tests,
compilation checks or audits were run.

Unverified implementation continuation — Samurai scene controls:
dedicated English forms now expose Kiai activation, native single/mass/move
Staredown and source-bound grave dishonor. Opponents are drawn from the current
scene; per-opponent fields identify the actor, actual visibility/threat facts,
opposed d20 and sourced fear-specific modifiers. The engine enforces complete
mass coverage and all action/eligibility rules rather than trusting the form's
checkboxes as outcomes. Kiai shows its pending bonus and physical-ranged
boundary. Source catalogue notes now describe these partial execution paths
instead of claiming the actions are entirely absent. No tests, compilation
checks or audits were run.

Unverified implementation continuation — Samurai demoralization actions:
native Staredown now resolves an Intimidate check against each target's
modified level check, with actual HD, positive Wisdom bonus, sourced
fear-specific modifiers and four points per size-category difference. Ties use
higher modifier and exact ties require rerolls; natural 1/20 are not saves.
Ordinary use requires melee threat and sight. Samurai 10 Mass Staredown uses
one shared Intimidate roll for all scene opponents within 30 feet, with
per-opponent checks and explicit visibility facts. Fear immunity, mind-affecting
immunity and nonintelligence prevent demoralization. Successful opponents
receive one-round shaken; a standard action is spent even if none are affected,
or a move action at Samurai 14. Existing fear overlaps remain unfinished and
must be resolved separately. Fear-specific external modifiers exclude ordinary
Will base bonuses; automatic decomposition of every source remains pending.
The engine path is implemented but unverified; a full scene form is pending.
Sources: Complete Warrior p.10, Staredown/Mass/Improved Staredown; [SRD
Intimidate](https://www.d20srd.org/srd/skills/intimidate.htm).
No tests, compilation checks or audits were run.

Unverified implementation continuation — Kiai touch/ray delivery:
unwilling melee touch attacks, native single rays and Eldritch Blast now apply
and consume the Samurai's pending next-attack bonus on the actual attack,
including a miss, concealment miss or incorporeal damage-ignore result.
Successful attacks attach a one-delivery HP-damage rider. Shared spell defense
resolution validates the original dice range first, adds the flat rider with
normal critical multiplication, then applies save reduction and resistance.
The committed event clears the rider, so later held-charge contacts do not
repeat it. Willing touch without an attack roll does not consume Kiai.
Non-HP rays do not convert the bonus into ability damage or negative levels.
Physical ranged weapons and other unsupported attack delivery remain a
boundary; class completion is still unverified. Source: Complete Warrior p.10,
Kiai Smite; PHB critical damage and touch attack rules. No tests, compilation
checks or audits were run.

Unverified implementation continuation — Samurai Kiai Smite activation and melee:
native activation now requires Samurai 3, lawful honorable standing, an actual
open own turn, consciousness and the ability to shout. It spends one daily use
at activation (1/2/3/4 uses at levels 3/7/12/17), freezes Charisma bonus minimum
+1 and prevents repeated activation while a next-attack benefit is pending.
The shared physical melee resolver applies that bonus to attack/confirmation
and damage, with normal flat-damage critical multiplication, and consumes it
on a hit or miss. Losing standing removes the usable bonus. This is an
extraordinary ability and is not gated by Hamper Magic's supernatural lockout.
Touch/ray/ranged attack consumption and damage integration remain unfinished;
no general activation form is exposed until those next-attack paths are wired.
Source: Complete Warrior p.10, Kiai Smite. No tests, compilation checks or
audits were run.

Unverified implementation continuation — Complete Warrior Samurai:
the independent native database now includes the previously missing Samurai
class: d10, full BAB, good Fortitude, poor Reflex/Will, two base skill points,
original class skills, lawful entry and source-located class-feature progression.
Simple/martial weapon and all armor proficiency plus Improved Initiative at 8
are represented natively. Staredown's +4 Intimidate bonus is connected to typed
skill derivation at level 6, gated by lawful alignment and recorded grave
dishonor. A source-bound dishonor operation removes Charisma-dependent feature
eligibility without stripping unrelated Samurai features. This is not full
class execution: daisho-specific grants, Kiai Smite, demoralization actions,
Frightful Presence, atonement and the permanent multiclass advancement lock
remain unfinished. Source: [Complete
Warrior](https://trowa.big-metto.net/CORE_-_Complete_Warrior.pdf), printed pp.8–10,
Table 1–3 and Ex-Samurai, original-book excerpts.
No tests, compilation checks or audits were run.

Unverified implementation continuation — Hamper Magic current Will save:
declaration now requires registered native Will defenses; successful-hit
resolution derives the actual save bonus from the current post-substitution
state through the shared save resolver. Cursed Blow, fear, sickness, negative
levels and supported save adjustments therefore participate instead of being
replaced by a caller-entered Will total. The shared natural-roll policy is
used. Legacy declaration `will_bonus` data remains loadable but is ignored,
and the form no longer asks for that duplicate value. Spell/SLA caster-level
reduction remains independent of the Will result; article-silent ability-type,
SR and overlap behavior still requires recorded adjudication. Source: Dragon
353 p.85, Hamper Magic. No tests, compilation checks or audits were run.

Unverified implementation continuation — native Remove Curse delivery:
Remove Curse now has a source-backed casting profile and a dedicated native
impact. It uses ordinary spell acquisition, costs, touch delivery, harmless
Will/SR resolution and once-per-target event handling before removing all
native Cursed Blow copies on the recipient. Removing only the strongest copy
would incorrectly reveal a weaker curse, so all copies are removed together;
source spell-slot payments are never refunded. The effect is instantaneous.
This does not implement cursed equipment release or every special curse family,
and its delivery facts explicitly state the remaining source-specific work.
Break Enchantment and other removal routes remain unfinished. Source: [SRD
Remove Curse](https://www.d20srd.org/srd/spells/removeCurse.htm).
No tests, compilation checks or audits were run.

Unverified implementation continuation — Cursed Blow prepared payment:
the same immediate completion path now accepts a named ordinary prepared spell
from a native prepared casting track. It resolves the catalogue identity,
requires the selected level to match that class's spell-list level, and checks
the shared explicit preparation count against already-spent copies. Success
atomically spends both one prepared copy and one slot on the selected class's
existing ledgers. It does not cast the sacrificed spell, supply its components
or deliver its effect. Spontaneous payment rejects a named prepared copy.
Domain-only spells, prepared metamagic identities and special list-level
substitutions remain explicitly unsupported; curse DC still uses Spellthief
caster level and Charisma. Source: Dragon 353 pp.84–85, spell-slot expenditure;
PHB prepared spell resources. No tests, compilation checks or audits were run.

Unverified implementation continuation — Cursed Blow multiclass spontaneous payment:
the curse can now name a native spontaneous casting track with recorded known
capacities and daily slots. It uses that track's casting ability for bonus
slots and its independent spent-slot ledger. Spellskill only blocks payment
from the removed Spellthief track, leaving other genuine tracks available.
The curse DC retains Spellthief caster level and Charisma; paying from another
class does not substitute that class's DC or caster level. Prepared copies,
fixed-list tracks without known-capacity tables and power points remain outside
this payment path. Source: Dragon 353 pp.84–85, unspecified spell-slot source;
PHB multiclass casting resources. No tests, compilation checks or audits were run.

Unverified implementation continuation — Cursed Blow acquired slot levels:
the native Spellthief payment path now requires a positive spells-known
capacity at the selected level before counting base or Charisma bonus slots.
This distinguishes a genuine zero-per-day-but-bonus-eligible acquired level
from an unacquired level represented by a padded zero slot table. High Charisma
cannot manufacture access to a later spell level. Shared spent-slot accounting
still prevents the curse and normal casting from spending the same daily
capacity. Source: CAd Tables 1–3/1–4 and Spellthief spellcasting; Dragon 353
Cursed Blow slot expenditure. No tests, compilation checks or audits were run.

Unverified implementation continuation — curse transient lifecycle:
shared action finalization now discards Cursed Blow opportunities whose
immediate revision or encounter second no longer matches, and prunes expired
curse records. A stale event cannot linger as an apparent usable resource;
the completion entry point retains the same independent validation. External
Spot and Inspire Competence form labels explicitly exclude the native curse
from entered bonuses to prevent applying it twice. No tests, compilation
checks or audits were run.

Unverified implementation continuation — external skill curse consumers:
Cursed Blow now modifies an external observer's Spot check in opposed Hide
resolution and the recipient's skill check under Inspire Competence. Hide/Spot
tie comparisons use the modified bonus consistently, including exact-modifier
reroll ties. These external base modifiers must exclude the native Cursed Blow
penalty, which is applied once by the engine. Self skill checks already inherit
the penalty from the snapshot. Other externally adjudicated attacks/skills
remain outside these entry points and must not be described as fully covered.
Source: Dragon 353 pp.84–85, attack/save/skill curse penalty; PHB opposed-check
tie rules. No tests, compilation checks or audits were run.

Unverified implementation continuation — Cursed Blow literal execution:
an immediate native damaging-hit opportunity can now spend one unspent native
Spellthief slot of level 1–4, record the target's actual Will save and apply a
source-bound curse. Payment uses shared spent-slot accounting and base plus
Charisma bonus capacity. The opportunity is consumed once; no ordinary spell
is cast and no extra standard action or SR roll is charged. Explicit external
adjudication must accept the printed equal penalty on success/failure,
Spellthief-level rounds, ability classification and free-action timing.
Unexpired curses contribute only their highest penalty; earlier weaker effects
retain their own expiry and may become relevant after a stronger effect ends.
Shared weapon attack modifiers, native save resolution and self snapshot
saves/skills consume this penalty. Other-class/prepared slot payment, zero-level
slot use, full external skill/attack consumers, curse removal and automatic
ability-type suppression/immunity handling remain incomplete. The form and
source catalogue expose these limits. Source: Dragon 353 pp.84–85 original
text; no unofficial numerical erratum is assumed. No tests, compilation
checks or audits were run.

Unverified implementation continuation — Cursed Blow damaging-hit trigger:
native melee resolution now records a bounded follow-up opportunity only for
a selected Cursed Blow character after positive remaining Sneak Attack damage
and positive post-reduction physical damage. Other dice substitutions cannot
leave zero Sneak Attack damage and still satisfy this trigger. Each new weapon
attempt clears the previous opportunity, including a miss or different target.
The record binds target, second, actual damage and resulting revision; it is
not a manually asserted successful hit. This is trigger groundwork only: no
slot is spent, no curse is applied, and no activation entry point is exposed
yet. Free-action completion, slot payment, curse modifiers and the printed
save/duration ambiguities remain unfinished. Source: Dragon 353 pp.84–85,
"Whenever you successfully deal sneak attack damage" trigger.
No tests, compilation checks or audits were run.

Unverified implementation continuation — Cursed Blow configuration:
Dragon 353's level-5 replacement now has a native configuration selector and
scene form. It requires explicit surrender of the Sneak Attack increase,
rejects Trickster conflicts, duplicate selection, historical builds and an
already queued Sneak Attack whose available dice would otherwise change.
The existing shared dice derivation applies the one-die reduction thereafter.
This is configuration acquisition, not a historical advancement/retraining
path. The form and source catalogue explicitly retain unfinished curse
execution and the printed save/duration contradictions; no community erratum
is silently adopted. Source: Dragon 353, printed pp.84–85, original OCR.
No tests, compilation checks or audits were run.

Unverified implementation continuation — spell recipient size ceiling:
structured targeting now supports an optional native maximum creature size.
Animal Growth records Gargantuan. Spell defenses, tapestry recipient selection
and Steal Spell Effect apply the same size guard. Self uses the evaluated
character/form size; external recipients require the existing explicit actual
size-category record, never an inference from occupied squares. Unknown
external size blocks resolution instead of granting eligibility. Dynamic size
effects not yet reflected in the snapshot/actor facts remain a boundary.
Animal Growth's recipient count and complete growth effects remain unfinished.
Source: SRD Animal Growth, Targets entry. No tests, compilation checks or
audits were run.

Unverified implementation continuation — source-backed targeting overlays:
independent native modules now accept source-bound `spell_targeting` overlays
without replacing a spell's damage or component profile. Animal Growth now
supplies its animal-only requirement and 30-foot pair-distance rule. Native
spell defenses, tapestry targeting and effect theft can consume these facts;
an ordinary humanoid thief cannot gain its borrowed benefit. Wild Shape retains
the original creature type and does not by itself qualify a humanoid as animal.
The spell's Gargantuan ceiling, per-two-level recipient count, size changes,
equipment growth and complete buff execution remain unfinished. Source: [SRD
Animal Growth](https://www.d20srd.org/srd/spells/animalGrowth.htm).
No tests, compilation checks or audits were run.

Unverified implementation continuation — spell-effect recipient eligibility:
Steal Spell Effect now applies native living-recipient and creature-type
requirements before granting the borrowed effect to self. Creature type uses
the shared magical-type resolver, including Monk's Perfect Self. An
external `can_affect_self` confirmation cannot override these recorded facts
or the existing personal-range exclusion. Incompatibility still suppresses the
original recipient for the theft interval, without granting self the benefit,
as required by the class feature. Restrictions not modeled by the spell's
structured targeting profile remain external; original casting choices,
alignment/size-specific spell restrictions and complete effect coverage still
need implementation. Source: CAd p.16, Steal Spell Effect, Animal Growth and
Shield examples. No tests, compilation checks or audits were run.

Unverified implementation continuation — absorption resource level:
casting events now separately freeze the original resource spell level.
Ordinary casting uses its computed required slot level, preserving native
metamagic adjustments without confusing Versatile Spellcaster's payment slots
with the generated spell resource. External/stolen events preserve the source
resource level. Absorb Spell requires an exact match when this fact exists,
before applying its maximum and storage limits. The CAd p.16 example requires
Spellthief 6 to steal prepared Empowered Magic Missile, establishing that its
modified resource level matters. Unknown legacy levels still require external
facts. Unknown/psionic power classifications are no longer recorded as divine.
Special sources that bypass ordinary slot calculation remain unfinished.
Source: [Complete Adventurer](https://dtdnd.neocities.org/books/player/Complete%20Adventurer.pdf),
pp.16–17. No tests, compilation checks or audits were run.

Unverified implementation continuation — absorption source facts:
ordinary native casting freezes its original arcane/divine classification and
base spell level in the effect event. External materialization and stolen
casting retain the source resource's declared classification and level.
Absorb Spell rejects a conflicting classification or a declared level below
the recorded minimum before its class-level check or stored-energy changes.
This prevents lowering a recorded high-level spell to bypass the current theft
maximum or changing its armor policy through a contradictory declaration.
Original metamagic slot accounting, class-specific list-level exceptions and
legacy records without frozen metadata still need explicit source facts; the
base-level floor is not a claim that adjusted resource level is fully derived.
Source: CAd pp.14–17, original spell parameters, Steal Spell limits and Absorb
Spell storage. No tests, compilation checks or audits were run.

Unverified implementation continuation — spell theft resource boundaries:
external spell registration and ordinary Absorb Spell now reject catalogue
entries marked psionic instead of accepting them merely because they share
the spell catalogue. Bard-provenance resources must remain arcane. Discover
Spells now resolves catalogue identities before excluding the stolen spell and
reporting other names, preventing ID/name aliases from revealing the selected
spell as a different entry. The existing spontaneous registration rejects
duplicate catalogue identities and retains resource-bound minute lockouts.
Mixed prepared/spontaneous donor ledgers and separate class slot pools remain
unfinished; these guards do not claim multiclass resource completeness or
implement a psionic substitution. Source: CAd pp.14–17, Steal Spell, Discover
Spells and Absorb Spell; SRD Bard spellcasting.
No tests, compilation checks or audits were run.

Unverified implementation continuation — repeated spell transfer provenance:
native spell-effect events now retain optional `donor_source_class` separately
from the acting character's `source_class`. Successful external materialization
and stolen-spell casting populate donor provenance; subsequent Absorb Spell
prefers it over the acting track. A stolen Bard spell therefore does not lose
its donor component identity after another transfer, and donor provenance does
not grant the current caster that class's native feature bonuses. External
resource registration bounds class/metamagic identities and rejects declared
Silent Bard variants. Unknown legacy provenance remains unresolved; external
components and action/failure adjudication still require external facts.
Sources: CAd pp.14–17, Steal Spell and Absorb Spell; SRD Bard and Silent Spell.
No tests, compilation checks or audits were run.

Unverified implementation continuation — stolen spell casting-track provenance:
stored spell resources now retain an optional original `source_class` through
external ledger entry, theft and native absorption. The ledger form accepts
this fact per resource, allowing different tracks on a multiclass donor.
Own-spell energy conversion explicitly replaces it with Spellthief provenance.
Actual stolen Bard spells now retain their mandatory verbal component across
physical restrictions, Wild Shape component checks and deafness failure; a
recorded Silent Bard variant is rejected before expenditure. Old resources
without provenance remain loadable, but original class-specific component
requirements cannot be established from those records. This is not complete
coverage of every donor class or Dragon Trickster's ancillary casting rules.
Sources: CAd Steal Spell (original parameters and components), [SRD
Bard](https://www.d20srd.org/srd/classes/bard.htm), [Silent
Spell](https://www.d20srd.org/srd/feats.htm).
No tests, compilation checks or audits were run.

Unverified implementation continuation — component manipulation under restraint:
the shared spell-component guard now also requires verified absence of material
or focus manipulation when bound, hands-bound or hands-full. Still Spell removes
somatic components only; it does not waive material/focus requirements. This
closes the former path where a verbal/material spell could pass merely because
it had no somatic component. Independent component records now include Knock
and Blur (V only) and Displacement (V, M), each with its own SRD source locator.
Eschew Materials, freeing a hand, alternative manipulation and component
inventory consumption remain unfinished and are not silently assumed.
Sources: [SRD Casting Spells](https://www.d20srd.org/srd/magicOverview/castingSpells.htm),
[Knock](https://www.d20srd.org/srd/spells/knock.htm),
[Blur](https://www.d20srd.org/srd/spells/blur.htm),
[Displacement](https://www.d20srd.org/srd/spells/displacement.htm).
No tests, compilation checks or audits were run.

Unverified implementation continuation — sourced component overlays:
native rule modules now accept independent `spell_components` records with
source, verbal, somatic and material/focus facts. Records merge uniquely and
require an existing spell and source. They apply after effect profiles and
therefore preserve damage, range, casting time and other execution metadata.
The first original-SRD entry is Dimension Door (V only), allowing its legal
Silent variant to meet the shared physical-component gate while paralyzed.
This does not establish complete spell execution, destination legality or
coverage of other spells. Other unknown material/focus profiles remain unknown;
no inference is made from zero gold cost. Source: [SRD Dimension
Door](https://www.d20srd.org/srd/spells/dimensionDoor.htm), Components entry.
No tests, compilation checks or audits were run.

Unverified implementation continuation — shared physical spell components:
ordinary spell previews and actual stolen-spell execution now use the same
pre-expenditure component guard. Silence, gagging and paralysis require a
verified absent verbal component or legal Silent modification. Bound hands,
restraints, occupied hands and paralysis require a verified absent somatic
component or legal Still modification. Natural Spell does not bypass these
physical restrictions. Bard's mandatory verbal component is resolved before
the shared guard. Spell-like abilities do not inherit spell components.

The independent spell profile now has optional `material_or_focus` metadata:
zero material gold cost does not establish absence of physical manipulation.
Paralyzed casting requires this field to be explicitly false in addition to
meeting verbal/somatic restrictions. Existing unknown profiles remain blocked
under paralysis until source-backed component facts are supplied. Component
inventory consumption, Eschew Materials and donor-class component overrides
for stolen spells remain separate unfinished work. Sources: [SRD Actions in
Combat](https://www.d20srd.org/srd/combat/actionsInCombat.htm), [Casting
Spells](https://www.d20srd.org/srd/magicOverview/castingSpells.htm), and
[Paralysis](https://www.d20srd.org/srd/specialAbilities.htm).
No tests, compilation checks or audits were run.

Unverified implementation continuation — stolen spell Wild Shape components:
CAd stolen-spell casting now uses the same native shape anatomy/component
resolver as ordinary spells before committing stolen energy or actions.
Original prepared Still/Silent modifications remain effective, and an active
qualified Natural Spell can substitute components for this actual spell use.
The all-components-available input alone cannot override known anatomy limits.
Component-free stolen SLAs remain separate. Original-donor class-specific
component overrides, physical component inventory and other shape systems
remain boundaries. Sources: CAd Steal Spell; SRD Wild Shape, Alternate Form and
Natural Spell. No tests, compilation checks or audits were run.

Unverified implementation continuation — invocation components while shaped:
Warlock skill-invocation/Eldritch Blast activation now consults the active native
Wild Shape anatomy in addition to the explicit somatic-availability input.
Missing anatomy or absence of humanlike hands prevents the component before
action expenditure. Natural Spell's explicit exception for casting spells is
not silently applied to invocation SLAs, and ordinary Still Spell is not applied
to invocations. Component-free class SLAs retain their separate activation
rules. Other transformation systems and exceptional invocation component
substitutions remain boundaries. Sources: CAr Invocations; SRD Alternate Form,
Wild Shape and Natural Spell. No tests, compilation checks or audits were run.

Unverified implementation continuation — detection concentration invalidation:
shared operation completion and aura/condition refresh now permanently clear
Detect Magic/Evil on death, unconsciousness, sleep, stun, daze, fascination,
nausea, rage or expired concentration/duration. Later recovery cannot revive a
removed session. The exact due second remains available for the next study;
times beyond it invalidate concentration. The existing consciousness helper is
crate-visible for native consumers. Corrected a prior note: the class_play
change handled nausea, not encounter reset. Clock paths bypassing shared refresh
and unmodeled incapacity sources remain integration work.
Source: SRD Concentration and concentration-duration spell rules.
No tests, compilation checks or audits were run.

Unverified implementation continuation — source-bound detection distraction:
Detect Magic/Evil can now resolve a nondamaging spell distraction only from an
actual frozen casting with a full, unresisted self outcome and current native
resolution timestamp. Concentration uses its save DC plus the detection spell
level, without Combat Casting. The event/result is retained and cannot be
replayed; failure ends the selected concentration without replaying source
effects or charging resources. English controls require actual distraction
confirmation. The environmental route rejects this category so arbitrary DC
input cannot bypass source binding. Untimed custom effects, pending-event
ingestion and automatic interruption scheduling remain incomplete.
Source: SRD Concentration, distracted by nondamaging spell. No tests, compilation
checks or audits were run.

Unverified implementation continuation — detection environmental concentration:
Detect Magic and Detect Evil now resolve sourced vigorous/violent/extraordinary
motion, entanglement, blinding wind/rain and wind-driven debris through native
Concentration DCs with the appropriate spell level. Each unique event retains
die, total, DC, source, time and result; failed checks end only the selected
session without refunds. Combat Casting is not applied to these distractions.
English scene controls expose the operation. Spell-caused nondamage distraction,
pending environmental event ingestion and automatic scene evidence remain gaps.
Source: SRD Concentration distraction table. No tests, compilation checks or
audits were run.

Unverified implementation continuation — shared detection concentration ending:
native stolen spells/SLAs, Warlock invocations and Dragon Shaman spell-like
adaptations now terminate both Detect Magic and Detect Evil through one helper.
Spellthief Arcane Sight activation also ends prior detection concentration,
including a failed executed activation; passive ongoing sight remains distinct
from concentration. Nausea clears the new evil-detection session.
Ending concentration restores no actions or daily uses. Ordinary spell casting
and mutual class-detection starts already handle cancellation. Other class SLA
consumers and non-damage distraction events remain unfinished.
Sources: SRD concentration-duration spells and spell-like abilities.
No tests, compilation checks or audits were run.

Unverified implementation continuation — lingering evil aura lifecycle:
Detect Evil now accepts a separately recorded ended/destroyed source with one
frozen d6 duration: rounds/minutes/ten-minute units/days for original faint/
moderate/strong/overwhelming power. Reusing the source identity yields only dim
residual presence and power until expiry, then no aura; original active category
inputs cannot revive it. Residuals never trigger overwhelming-aura stun. English
controls record the source and end time without spending a class action/use.
Automatic binding to creature death, item destruction or spell ending remains
external, as do scene cone/visibility facts. Source: SRD Detect Evil, Lingering
Aura table. No tests, compilation checks or audits were run.

Unverified implementation continuation — Paladin Detect Evil controls:
English scene forms now expose native activation/first report, concentration
study, queued injury checks and ending detection. Up to four aura entries per
form carry explicit category HD/levels, source, cone/range, sight and barrier
facts; all applicable categories can be provided for strongest-power resolution.
The interface states the staged information limits and does not infer evil from
ordinary danger. Native runtime limits remain broader than this compact form.
Lingering evil and automatic scene aura discovery remain unfinished.
Sources: PHB Paladin Detect Evil; SRD Detect Evil. No tests, compilation checks
or audits were run.

Unverified implementation continuation — Detect Evil injury continuity:
shared lethal/nonlethal damage events now queue Detect Evil concentration
injuries, or end detection on incapacitation. Native injury resolution uses
DC 11 + damage (half continuous damage), including the level-one spell, without
Combat Casting or reapplying HP loss. Failed checks end detection; pending checks
block further study. Ordinary spell casting and new class Detect Magic attempts
end the prior Detect Evil concentration. UI, environmental distractions and
remaining SLA/action cancellation consumers still require integration.
Sources: SRD Concentration, Detect Evil and concentration-duration spells.
No tests, compilation checks or audits were run.

Unverified implementation continuation — Paladin Detect Evil native resolver:
added independent typed evil-aura facts/session and native activation, study and
end operations. Active Paladin standing, SLA suppression, Hamper Magic, defensive
and grapple Concentration, standard actions, duration and three study stages are
enforced. Aura categories use the SRD threshold table and strongest applicable
category. Second-stage overwhelming aura at twice observer level stuns for one
round and ends detection; third stage distinguishes exact location from direction
without sight. Area changes reset depth. This is not the generic prose-only
Detect action. UI, damage/distraction continuity, lingering evil, scene-derived
aura facts and shared concentration cancellation still require integration.
Sources: SRD Paladin Detect Evil and Detect Evil spell. No tests, compilation
checks or audits were run.

Unverified implementation continuation — atomic Detect Magic activation/report:
the scene activation now calls one combined native operation for Spellthief or
Warlock activation and first-round aura reporting. Successful attempts return
round-one information with the existing single action/use expenditure; failed
Concentration attempts return failure without reporting auras. Both steps work
on uncommitted state, so invalid first-round facts cannot partially spend saved
resources. The aura form parser is shared with later study/Arcane Sight scans.
Legacy split APIs remain for compatibility. Scene aura discovery remains
external; this does not expose count, strength or school during the first round.
Source: SRD Detect Magic. No tests, compilation checks or audits were run.

Unverified implementation continuation — Detect Magic activation-round report:
successful class Detect Magic activation can now report first-round presence
information at its original second without another action or daily use. The
typed session advances to round one, so the following ordinary concentration
study reports round two. The new scene operation validates aura identities,
range/cone/barriers, residual expiry and pending concentration injuries, and
reveals presence only; no school dice are accepted at this stage. Legacy
activation calls remain available, but must use this report before time advances
to avoid delaying their information sequence. Full scene aura discovery and
automatic activation/report bundling remain boundaries. Source: SRD Detect Magic,
first/second/third round descriptions. No tests, compilation checks or audits ran.

Unverified implementation continuation — Detect Magic school results:
Spellthief/Warlock Detect Magic now retains one school-identification result per
aura identity in the current activation, including failed checks. Subsequent
third-stage study reports the stored result and rejects another supplied die
for that aura; changing study areas does not reset its check. Successful new
activation creates a fresh result map. Existing saved sessions default to an
empty map. This preserves the spell's one-check-per-aura instruction without
adding a global lifetime retry prohibition. Aura identity provenance and
distortion by strong magic remain external scene facts.
Source: [SRD Detect Magic](https://www.d20srd.org/srd/spells/detectMagic.htm),
third-round school identification. No tests, compilation checks or audits ran.

Unverified implementation continuation — hampered detection caster levels:
new Spellthief/Warlock Detect Magic and Spellthief Arcane Sight activations now
apply native Hamper Magic before spending actions or daily uses. Their frozen
caster level and spell-derived duration use the reduced value; a reduction to
zero rejects activation without resource expenditure. Class-level eligibility,
Charisma-based daily capacity and fixed spell range remain unchanged. Existing
ongoing effects are not retroactively weakened when a later hamper effect starts.
Other class SLA consumers and caster-level modifier sources remain integration
work. Sources: Dragon 353 Hamper Magic; CAd Detect Magic/Arcane Sight; SRD named
spell duration rules. No tests, compilation checks or audits were run.

Unverified implementation continuation — Arcane Sight dismissal:
the source spell's one-minute-per-level duration explicitly carries (D), so
early dismissal remains legal. Native Spellthief Arcane Sight dismissal now
requires consciousness and actually spends the declared standard action through
the shared turn budget. Clearing an already expired record spends no action.
Neither path refunds the daily activation use. This resolves the prior
early-termination source boundary; general suppression/dispel integration and
other SLA termination consumers remain separate work.
Sources: CAd p.17 Arcane Sight;
[SRD Arcane Sight](https://www.d20srd.org/srd/spells/arcaneSight.htm), Duration;
SRD dismissible spell-like abilities. No tests, compilation checks or audits
were run.

Unverified implementation continuation — Spellthief Arcane Sight execution:
creature-capability focus now spends its actual standard action before returning
information, instead of only describing that action. Swift activation enforces
rage/confusion casting restrictions and the independent grapple Concentration
check at duplicated spell level 3. A failed legal grapple attempt spends the
swift action and daily use without creating sight. No continuing concentration
is invented for the active spell. Existing early-termination legality still
needs original CAd/source-spell review and is not certified by these changes.
Sources: CAd Spellthief Arcane Sight; SRD Arcane Sight creature focus and grapple
spell-like activation rules. No tests, compilation checks or audits were run.

Unverified implementation continuation — class SLA grapple concentration:
native Spellthief/Warlock Detect Magic, Dragon Shaman Endure Elements/Spider
Climb adaptation and Ventriloquism adaptation now resolve the shared grapple
Concentration check during activation. Their component-free SLA classification
remains intact; this does not import Warlock invocation somatic restrictions.
Checks use the duplicated spell's level, apply Combat Casting, and remain
independent of defensive activation/injury checks. Failed attempts retain spent
actions and any daily use but create no new detection/adaptation delivery.
Other class SLA activations and inventory/grapple transitions remain gaps.
Sources: PHB II Draconic Adaptation; CAd Detect Magic; CAr Detect Magic;
SRD spell-like abilities and grapple casting. No tests, compilation checks or
audits were run.

Unverified implementation continuation — stolen magic grapple casting:
CAd stolen-spell casting now rejects somatic or over-standard casting while
grappled, then resolves the shared DC 20 + stored spell level check independently
of defensive casting, deafness and armor failure. The stolen energy, action and
components are consumed on a failed legal attempt without creating an effect.
Stolen spell-like activation uses the same concentration check and short-action
restriction, while retaining its own no-component rules. The ordinary and
stolen paths share one typed queued check and Combat Casting handling. Other
class SLAs, inventory hand occupancy and full grapple transitions remain gaps.
Sources: CAd Steal Spell / Steal Spell-Like Ability; SRD Grapple and spell-like
ability casting rules. No tests, compilation checks or audits were run.

Unverified implementation continuation — ordinary grapple casting:
ordinary spell preview now enforces no somatic component (or legal Still Spell),
components already in hand, and at most one standard action after casting-time
modifications while grappling/grappled/pinned. A separate typed queued check
resolves Concentration DC 20 + effective spell level at commit with Combat
Casting's +4. Failure spends the committed action, slots and preparation but
creates no effect/storage; it is independent of deafness and armor failure.
The scene form supplies the die/component fact. Native one-round casting is
not made legal by this check. Inventory hand occupancy, other casting/SLA
consumers and full grapple transitions remain incomplete. Sources: SRD Grapple,
Cast a Spell; Concentration; Combat Casting. No tests, compilation checks or
audits were run.

Unverified implementation continuation — Warlock invocation grapple restriction:
the shared skill-invocation/Eldritch Blast activation now rejects recorded
grappling, grappled and pinned conditions before action expenditure. CAr
invocations require somatic components; a supplied somatic-availability flag
or defensive Concentration roll cannot override the grapple casting restriction.
The existing light-armor exception and independent shield failure calculation
remain in that activation path. Warlock's separately granted Detect Magic
spell-like ability is not reclassified as an invocation by this change.
Other component impediments and complete grapple-state transitions remain gaps.
Sources: CAr p.8, Invocations; SRD Grapple, Cast a Spell.
No tests, compilation checks or audits were run.

Unverified implementation continuation — Buckler casting category:
ArmorContext now represents Buckler separately from Light, Heavy and Tower
shields. Automatic equipment context recognizes the Buckler tag and applies its
native base 5% failure rate. The class-specific light-shield exemption therefore
does not silently exempt a Buckler; Bard light-armor casting also leaves this
shield component intact. Existing serialized categories retain their meaning,
and callers may explicitly supply `buckler` for the shield category. This does
not implement hand occupancy, shield-arm weapon penalties or temporary loss of
the Buckler AC bonus. Sources: PHB/SRD Armor and Shields, Buckler; PHB II Armored
Mage's light-shield wording. No tests, compilation checks or audits were run.

Unverified implementation continuation — native base armor failure rates:
an independent English native module now records all eighteen PHB/SRD base
armor/shield failure percentages with a shared primary-source locator. The
native loader merges source-qualified equipment casting profiles, validates
source identity/range and applies them to existing runtime equipment identities.
These rule facts no longer depend solely on imported numeric tags. This does
not replace entire equipment definitions or implement material/magic modifiers;
ambiguous categories such as Buckler still need their own casting-category
handling. Source: SRD Armor and Shields table, linked in the new module.
No tests, compilation checks or audits were run.

Unverified implementation continuation — automatic casting armor context:
cast preview now derives armor/shield context from resolved non-carried,
non-melded equipment when category and typed failure rates are available.
No armor/shield derives a zero context; unknown rates/categories, multiple
armor/shield entries and equipment modifiers leave the result unavailable
unless an explicit ArmorContext is supplied. Class exemptions then use the
same resolver as supplied contexts. Divine, Still and verified nonsomatic
spells resolve zero failure independently of equipment. Ordinary commits and
quiescent storage now reject unknown rates rather than treating None as zero.
Customized materials, ambiguous shield categories and modifier-aware failure
rates still require explicit sourced context. Source: PHB/SRD Arcane Spell
Failure. No tests, compilation checks or audits were run.

Unverified implementation continuation — equipment arcane failure data:
EquipmentDefinition now has an optional typed `arcane_failure_percent` field;
missing data remains None rather than silently becoming zero. Its constructor
preserves that unknown state and serde defaults keep older saved data readable.
The existing compatibility importer maps a bounded numeric SPELLFAILURE fact
into this runtime field; malformed/out-of-range values remain unavailable.
This extends the independent runtime model without reusing a reference-project
data layout. Native source population, equipment modifiers, worn-item context
and automatic casting-rate derivation remain required follow-up integration.
Source: PHB/SRD armor and shields, Arcane Spell Failure. No tests, compilation
checks or audits were run.

Unverified implementation continuation — Bard light-armor casting exception:
the shared armor failure resolver now recognizes the PHB Bard's own-track
light-armor exception even without an ArmoredCasting metadata row. Shield
failure remains independent; medium/heavy armor is not exempted, and a Bard
level does not waive another casting track's failure. This feeds both ordinary
and quiescent committed failure checks. EquipmentDefinition currently has no
structured arcane-failure rate, so automatic derivation from worn equipment
still requires data-model/source population; supplied ArmorContext remains the
current explicit boundary. Source:
[SRD Bard](https://www.d20srd.org/srd/classes/bard.htm), Weapon and Armor Proficiency.
No tests, compilation checks or audits were run.

Unverified implementation continuation — committed ordinary arcane failure:
ordinary casting and quiescent storage now resolve a queued percentile against
the preview's positive armor/shield failure chance after paying action, slot,
preparation and other casting costs. Failure creates no spell/held charge or
stored weaving. Deafness and armor checks use independent queued rolls without
duplicate resource payment. The UI supplies the ordinary percentile. One-round
Hail keeps its existing frozen completion-time armor roll and skips this check
at initiation. Missing armor context still leaves the pre-existing unknown-rate
boundary; the current operation does not derive worn equipment automatically.
Source: PHB/SRD Arcane Spell Failure and Spell Failure. No tests, compilation
checks or audits were run.

Unverified implementation continuation — quiescent weaving deafness failure:
stored-weaving creation now shares the ordinary committed deafness check.
A failed verbal attempt consumes its queued percentile and committed action,
slots, preparation and casting costs but creates no dormant weaving. Existing
stored spells remain untouched. Successful checks retain the roll result in
the operation facts before storage. Preview no longer blocks deafened verbal
quiescent storage when its percentile is queued. Releasing a stored spell is
not a new verbal casting and does not use this check. Completion-time changes
for long castings and other failure causes remain separate gaps.
Sources: PHB/SRD verbal components; Heroes of Battle War Weaver Quiescent Weaving.
No tests, compilation checks or audits were run.

Unverified implementation continuation — ordinary deaf verbal casting:
a next-attempt percentile input now supports ordinary deafened
verbal casting. Preview requires a valid queued percentile without consuming it;
commit consumes it once, after recording casting action, slots and prepared
expenditure. Rolls 1–20 return a failed attempt without an active spell event,
held touch charge or target effect. Successful rolls continue normal delivery.
Bard uses its forced verbal requirement and legal Silent Spell removes the
requirement for other tracks. The one-round Hail entry retains a failed-start
transaction rather than requiring an absent effect and rolling back costs.
Unknown verbal data and deafened verbal quiescent storage remain explicit
boundaries. Other casting-failure causes, historical rolls and long-casting
completion-time deafness changes still need integration. Source: PHB/SRD Verbal
components and Deafened. No tests, compilation checks or audits were run.

Unverified implementation continuation — PHB Bard verbal casting:
ordinary cast preview now forces the Bard track's verbal component regardless
of the base spell's component profile and rejects Silent Spell, including a
requested sudden application. The effective component profile feeds Wild Shape
anatomy checks. Shared preview also rejects known verbal components in recorded
silence unless legitimately removed by Silent Spell. Other classes keep their
own spell profiles; no Bard-level or Bard-list membership is inferred from a
spell's name. This does not implement deafness failure for ordinary casting.
Whether Dragon 353 Trickster's "as a bard" language imports all ancillary Bard
casting restrictions remains a documented interpretation boundary; only its
explicit tables, lists and caster level have been projected so far.
Sources: PHB Bard Spells; SRD Bard and Silent Spell.
No tests, compilation checks or audits were run.

Unverified implementation continuation — lost-class skill purchase costs:
native permanent level-loss skill allocation now uses the class-skill
contribution of the lost level's class, rather than the character's multiclass
union. Thus a Rogue class skill is not automatically priced as a class skill
when undoing a Fighter or Trickster Spellthief level. The shared isolated query
retains that class's recognized choices/variants, including Trickster removals.
Dragon Shaman's class-only Skill Focus choice also uses the helper. Ordinary
maximum-rank checks retain the multiclass union. Historical skill purchases,
independent feat-based cost changes and unknown-history fallback details remain
boundaries. Sources: PHB multiclass skill purchase rules; DMG p.296 Level Loss;
Dragon 353 p.85. No tests, compilation checks or audits were run.

Unverified implementation continuation — Cursed Blow replacement cost:
the original Dragon 353 issue OCR was retrieved again from the Internet Archive
item's `DragonMagazine353_djvu.txt` derivative. Printed pp.84–85 confirm that the
level-5 Spellthief Sneak Attack increase is surrendered and later progression
remains one die lower. The shared native dice derivation now enforces this cost
for a recorded Cursed Blow option, feeding both attack dice and feature values;
Rogue levels remain unaffected. No ordinary selector or curse effect is enabled
by this change. The repeated slot-level penalty in the successful-save clause
and one-minute level-7 example remain printed conflicts, not adopted errata.
Source: Dragon 353, "Spellthief Substitutions", pp.84–85, original scan and
associated OCR at the Internet Archive source above. No tests, compilation
checks or audits were run.

Unverified implementation continuation — Trickster permanent level-loss skills:
native self permanent-level-loss recovery now derives the lost level's skill
award through the shared progression projection and racial award helper.
Trickster therefore loses its reduced skill-point award rather than ordinary
Spellthief's award; racial extra skill points are sourced from native race data
instead of a hard-coded Human identity. This is a non-first-level award because
losing the only remaining level follows the separate death branch. Existing
skill-removal selection, historical Intelligence, per-lane acquisition costs
and complete experience-level restoration retain their prior boundaries.
Sources: Dragon 353 p.85; PHB/SRD level loss and skill-point rules.
No tests, compilation checks or audits were run.

Unverified implementation continuation — Trickster creation selector:
a native selector and scene form now acquire Trickster at first-character-level
creation, before skill ranks, spells, preparations or casting events exist.
Selection atomically records the option and validates source replacement
conflicts and native Bard table availability (all levels 1–20). It exposes the
implemented skill budget/list, Trapfinding loss, initial-only Sneak Attack and
casting/list projection without rewriting Bard levels or existing ranks.
Historical/retraining and later multiclass acquisition remain unsupported,
as do unrecognized compatibility grants and incomplete source spell definitions.
This is not a claim of full variant verification. Source: Dragon 353 p.85.
No tests, compilation checks or audits were run.

Unverified implementation continuation — retained Trickster list level:
learning now optionally selects a spell level actually present in the combined
Spellthief/Bard lists. The selected level is retained in the native known-spell
record and reused by catalog, casting preview and capacity checks; the catalog
rejects recorded levels absent from both available lists. Bard-derived levels
retain Bard provenance without creating Bard resources. The legacy learning
API preserves its default source priority when no level is supplied. This
implements explicit list-level choice rather than silently preferring a lower
overlapping level. Duplicate known spell names are still rejected. Historical
choices, full source-list completeness and selector prerequisites remain gaps.
Source: Dragon 353 printed p.85, combined Bard/Spellthief spell-list access.
No tests, compilation checks or audits were run.

Unverified implementation continuation — Spellthief Sneak Attack value source:
a shared native Spellthief dice derivation now supplies both combined melee
Sneak Attack validation and an explicit resolved class-feature row (`dice`).
Trickster contributes 1d6; ordinary Spellthief uses its five-step progression.
This avoids deriving the current value from historical progression-row prose.
Other classes' native contributions are unchanged. Compatibility formula
variables and third-party prerequisite sources are not claimed unified by this
row; Cursed Blow's forfeited increase remains pending with that option.
Sources: CAd Spellthief Table 1-3; Dragon 353 printed p.85.
No tests, compilation checks or audits were run.

Unverified implementation continuation — Trickster progression skill budget:
the runtime progression provider now receives the current draft and projects
Trickster's Spellthief progression with two fewer base skill points and the
source-specific removed class skills. Gestalt planning/validation and current
ordinary skill-point snapshots use that projection. The reduction occurs before
the Intelligence minimum, racial bonus and first-character-level multiplier;
other classes' awards and variant skill additions remain independent. Historical
selection/retraining and existing spent-rank reconciliation remain unfinished;
the ordinary variant selector remains unavailable. Source: Dragon 353 p.85.
No tests, compilation checks or audits were run.

Unverified implementation continuation — Trickster class-skill contribution:
the shared character class-skill query now removes Appraise, Bluff, Disable
Device, Escape Artist, Hide, Jump, Move Silently, Open Lock, Search, Swim and
Tumble from the Trickster's Spellthief base contribution. It handles both native
progression rows and class-definition fallback. Other class contributions and
independent choice/variant grants are retained. This feeds current prerequisite,
skill-cost and recovery consumers using the shared query. Advancement-lane
skill accounting still has a separate progression provider and needs this same
source-specific projection; the reduced point budget is also unfinished.
Source: Dragon 353 printed p.85. No tests, compilation checks or audits were run.

Unverified implementation continuation — Trickster Sneak Attack and Trapfinding:
native combined Rogue/Spellthief Sneak Attack now limits the Trickster's
Spellthief contribution to its initial 1d6 while retaining the Rogue contribution.
The resulting count also limits distinct dice available for native theft
substitutions. Native trap actions no longer infer Trapfinding from Trickster
Spellthief levels alone. Compatibility effect seeding retracts the recognized
Spellthief Trapfinding source, leaving Rogue, Scout, Ninja and independent
ability sources intact. Generic Sneak Attack derived variables, unrecognized
source keys, skills/points and selection/history still need integration.
Source: Dragon 353 printed p.85. No tests, compilation checks or audits were run.

Unverified implementation continuation — Trickster own-spell acquisition:
the existing native Spellthief learning operation now accepts Trickster spells
from class level 1, including cantrips and unlocked levels through sixth. It
uses projected known capacities and full ordinary daily capacity, preserving
Charisma/bonus-slot access checks and Spellthief-owned spell identities. The
separate CAd replacement milestones remain 12/15/18: changing daily/known
tables alone does not establish adoption of Bard's distinct replacement rule.
Replacement's highest-castable-level comparison now includes Trickster's higher
levels. Historical acquisition and alternate levels for overlapping list spells
remain incomplete; selection is still not enabled pending the class chassis.
Sources: Dragon 353 printed p.85; CAd Spellthief spells-known replacement text.
No tests, compilation checks or audits were run.

Unverified implementation continuation — Trickster catalog and slot consumers:
the native Spellthief catalog now includes Bard-only spells with Bard list
provenance when Trickster is present, including level-zero access. Cast preview
now uses the same projected Bard capacity table as the snapshot/catalog rather
than falling back to baseline Spellthief slots, and removes the baseline
first-spell-level gate for this variant. Actual knowledge remains required;
no Bard resource pool, known spell or slot expenditure is fabricated.
For overlapping lists, the existing Spellthief level remains authoritative;
alternate Bard levels for the same named spell still need an explicit
source-backed acquisition policy and representation. Trickster learning,
replacement, class chassis and ordinary selection remain unfinished.
Source: Dragon 353 printed p.85. No tests, compilation checks or audits were run.

Unverified implementation continuation — Trickster casting capacities:
the shared casting snapshot and spell-catalog level ceiling now project native
Bard spells-per-day and spells-known tables onto the Spellthief track when
Trickster is present. Track identity remains Spellthief, avoiding duplicated
Bard resources or alteration of actual Bard levels. Caster level now uses full
effective casting progression instead of the baseline half-level formula.
Missing native Bard tables and conflicting substitutions produce diagnostics.
This is foundational integration only: no ordinary Trickster selector is enabled.
Combined spell-list access, cantrip acquisition, higher-level learning/replacement,
skill points/class skills, Trapfinding and Sneak Attack changes still require
implementation before this option is usable as a complete variant.
Source: Dragon 353, "Spellthief Substitutions", printed p.85.
No tests, compilation checks or audits were run.

Unverified implementation continuation — curse restrictions across consumers:
one shared ordinary-dispel-immunity predicate now covers Bestow Curse, Mark of
Justice and Geas-family canonical names/aliases. CAd Steal Spell Effect rejects
these sources because eligibility depends on ordinary Dispel Magic, even when
an external flag claims dispellability. The generic dispel delivery likewise
preserves them under ordinary Dispel Magic. Greater Dispel Magic retains its
explicit curse-removal exception but enforces Mark of Justice's caster-level
minimum and Geas/Quest's source caster level +2 requirement before any check or
own-source automatic success. Restoration reuses the same exception list.
This addresses existing source-attributed conditions, not full curse/Geas
application or arbitrary supplementary removal restrictions.
Sources: SRD Greater Dispel Magic, Mark of Justice, Lesser Geas and Geas/Quest.
No tests, compilation checks or audits were run.

Unverified implementation continuation — Restoration source exceptions:
the source-aware ability-penalty cleanup now preserves Bestow Curse, Mark of
Justice and Geas-family sources (including common Lesser Geas aliases). Their
explicit removal requirements must not be bypassed by a generic AbilityPenalty
condition. The result states this exception; ordinary recorded damage/drain
recovery remains independent. This corrects the prior blanket source predicate,
not the full curse/geas implementation. Other supplementary sources with special
removal requirements still need source-specific integration.
Sources: [SRD Bestow Curse](https://www.d20srd.org/srd/spells/bestowCurse.htm),
[Mark of Justice](https://www.d20srd.org/srd/spells/markOfJustice.htm),
[Lesser Geas](https://www.d20srd.org/srd/spells/geasLesser.htm).
No tests, compilation checks or audits were run.

Unverified implementation continuation — Restoration magical penalty sources:
Spelleater Restoration recovery now terminates registered spell/SLA recipient
effects carrying native RayStrengthPenalty, HellrimeDexterity, positive standard
AbilityPenalty or Fatigued conditions on self. Termination uses the shared
source/recipient cleanup, retaining other recipients and preventing deleted
borrowed conditions from returning through spell-effect theft. Native magical
fatigue is also removed from the active condition ledger, alongside encounter
fatigue/exhaustion; previously recovery only cleared generic conditions and the
rage-fatigue flag. Unregistered/custom penalties and historical experience-level
restoration still require separate resolution, explicitly stated by the form.
Source: PHB Restoration / Lesser Restoration and
[SRD Restoration](https://www.d20srd.org/srd/spells/restoration.htm).
No tests, compilation checks or audits were run.

Unverified implementation continuation — Spelleater Restoration recovery:
a dedicated native self-recovery operation now consumes one live stolen spell
of level 5+ at Spellthief 12+, spending one swift action through the existing
Spelleater resource path. It restores all recorded temporary ability damage,
all permanent drain from one selected ability, native negative levels, fatigue
and exhaustion. Permanent drain recovery has its own shared ledger operation;
Constitution recovery updates HP and zero-score consequences through the shared
recovery logic. Other abilities' drain and expended spells remain unchanged.
The scene form explicitly identifies this as recovery components, not a complete
Restoration implementation. It requires magical-penalty and experience-level
components to have been separately resolved or absent, and rejects recorded
permanent level losses or pending level rebuilds. Native dispelling of magical
ability penalties, historical level restoration and its time limit remain gaps.
Sources: Dragon 353 printed p.85;
[SRD Restoration](https://www.d20srd.org/srd/spells/restoration.htm).
No tests, compilation checks or audits were run.

Unverified implementation continuation — permanent poison ability drain:
the shared ability-loss engine now distinguishes temporary damage from permanent
drain while sharing Constitution HP and zero-score consequences. Drain respects
AbilityDrain body immunity and the native affliction drain-immunity flag, and
is recorded in the permanent ledger, so ordinary damage recovery does not erase
it. PhysicalAbilityDamage immunity alone does not imply drain immunity.
Shadow Essence now resolves injury DC 17, initial 1 permanent Strength drain,
then secondary 2d6 temporary Strength damage under the existing stage-save and
poison protection rules. The generic poison form retains its operation identity
for compatibility; it now supports this sourced drain profile as well.
Other drain poisons, complete Restoration recovery and toxin unconsciousness
remain incomplete. Source:
[SRD Poison table](https://www.d20srd.org/srd/specialAbilities.htm#poison).
No tests, compilation checks or audits were run.

Unverified implementation continuation — mixed-ability poison stages:
native poison stages now contain ordered damage components rather than one
ability-only result. A single Fortitude save and any supported save reroll
govern the whole stage. All component dice are validated before damage is
applied to the cloned state; invalid later components cannot commit earlier
damage or resource expenditure. Bloodroot now has injury DC 12, no initial
damage, and secondary 1d4 Constitution plus 1d3 Wisdom after one minute.
The scene form explains the dice order and no longer claims only eleven
profiles exist. This supports the Ninja poison-use pipeline but does not add
ingested/inhaled delivery, poison unconsciousness, HP damage or permanent drain.
Source: [SRD Poison table](https://www.d20srd.org/srd/specialAbilities.htm#poison).
No tests, compilation checks or audits were run.

Unverified implementation continuation — Ninja poison-use toxin profiles:
source comparison corrected Purple Worm Poison secondary damage from
Constitution to Strength (2d6). Greenblood Oil already correctly uses 1d2
Constitution secondary damage and was unchanged. Added Nitharit (contact DC 13,
no initial damage, 3d6 Constitution secondary), Malyss Root Paste (contact DC 16,
1 Dexterity then 2d4 Dexterity), and Black Lotus Extract (contact DC 20, 3d6
Constitution at both stages) to the existing native save/damage pipeline.
Shared protection intervals, poison immunity, independent stage saves and
one-minute secondary timing apply. Ingested/inhaled delivery, mixed-ability
stages, HP poison damage, unconsciousness and permanent drain remain gaps.
Source: [SRD Poison table](https://www.d20srd.org/srd/specialAbilities.htm#poison).
No tests, compilation checks or audits were run.

Unverified implementation continuation — Ninja poison application action budget:
weapon poison application now requires the actual open own turn and spends its
native standard action, or a move action at Ninja 9+ (Improved Poison Use),
before committing a dose or accidental exposure. Previously the operation only
described that cost in its result. Native action limits, nausea/staggered limits,
and concentration interruptions now apply through the shared action spenders;
attention is required. Rejected applications return no changed draft or dose
consumption. Poison Use at Ninja 3 still removes application accidents without
removing the separate attack accident check. Inventory acquisition, double-ended
weapons and other poison-use sources remain separate gaps. Source: Complete
Adventurer printed p.7, Poison Use and Improved Poison Use. No tests, compilation
checks or audits were run.

Unverified implementation continuation — poison protection at native delivery:
the shared poison exposure writer now immediately closes both stages for an
exposure inside a retained Neutralize Poison interval. This covers native
weapon hits and accidental application/attack exposures, including toxins
without native damage profiles, without spending poison-save rerolls. Exposure
identities remain recorded and poison doses remain consumed normally. Weapon
delivery facts now distinguish protected exposure from pending saves. The
ability-damage resolver uses the same interval predicate for older/imported
unclosed exposures. Effects resolved outside the native exposure ledger still
need their own integration. Sources: Dragon 353 printed p.85; SRD Neutralize
Poison (linked below). No tests, compilation checks or audits were run.

Unverified implementation continuation — Spelleater Neutralize Poison duration:
the self remedy now records ten minutes of poison protection per Spellthief
caster level, in addition to closing current native exposures. Native poison
ability-stage resolution checks the retained interval against exposure time;
resolving an exposure after protection expires does not revive a neutralized
toxin. Existing instantaneous damage remains. Intervals retain source and are
not discarded on expiry. Other toxin delivery/effect consumers and termination
of individually attributed temporary poison effects remain integration gaps;
this does not complete Restoration or all Spelleater modes.
Sources: Dragon 353 printed p.85 and
[SRD Neutralize Poison](https://www.d20srd.org/srd/spells/neutralizePoison.htm).
No tests, compilation checks or audits were run.

Unverified implementation continuation — Spellthief substitution retention:
ordinary character edits now retain acquired Dragon 353 substitutions and reject
the source-defined replacement collisions (Trickster with Spellskill or Cursed
Blow). This protects surrendered features from silent restoration through the
ordinary editor. Spelleater selection now rejects historical builds, matching
the other implemented substitution selectors until advancement-history support
exists. This is an implementation boundary, not a rule forbidding retraining.
Explicit retraining, historical selection, Cursed Blow and Trickster execution
remain unfinished. Source: Dragon 353, "Spellthief Substitutions", printed
pp.84–85. No tests, compilation checks or audits were run.

Unverified implementation continuation — shared Combat Casting context:
native defensive Concentration now has one shared checked-d20/total helper
that adds Combat Casting's +4 only to qualifying defensive spell/SLA attempts.
Dragon Shaman Ventriloquism/Endure Elements/Spider Climb, Warlock's supported
skill invocations, Spellthief stolen spell/SLA/Detect Magic and one-round Hail
start now use it. Their ordinary injury/environmental checks keep ordinary
Concentration totals rather than receiving the defensive bonus unconditionally.
Source: PHB/SRD Concentration and Combat Casting. The imported compatibility
entry records the bonus as a situation bonus, not an unconditional skill bonus;
no reference-project structure was adopted. Other activation consumers and
grapple-specific eligible casting remain separate pending work. No tests,
compilation checks or audits were run.

Unverified implementation continuation — one-round casting while grappled:
the Hail entry now rejects recorded grappling/grappled/pinned states before
spending resources. A successful Concentration check or removed somatic
component cannot bypass the separate grapple casting-time limit: only eligible
spells of at most one standard action may be cast there. Shared state refresh
permanently interrupts pending one-round casts when such a state is recorded;
completion also checks the restriction. Source: Revised SRD Special Attacks,
Grapple / Cast a Spell,
https://www.d20srd.org/srd/combat/specialAttacks.htm#grapple.
Grapple initiation/escape/opposed rolls and casting eligible shorter spells
with in-hand components remain separate pending work. This uses recorded
conditions and does not invent a complete grapple engine. No tests,
compilation checks or audits were run.

Unverified implementation continuation — spell-distraction source controls:
pending-cast controls now offer individually timed full-effect nondamaging
spell outcomes on self from within the casting interval. Each form retains
source event/round identity and displays the frozen source DC, then asks for
the actual-distraction confirmation and Concentration die. Already recorded
source-round distractions are not offered again. The native transaction still
validates every supplied identity and time; hidden fields are not authority.
Source: PHB/SRD Concentration nondamaging-spell distraction rules.
Legacy untimed outcomes, weather produced by spells, initial nonweapon damage
and sources outside shared spell defense remain pending. No tests, compilation
checks or audits were run.

Unverified implementation continuation — sourced nondamaging spell distractions:
shared spell-defense outcomes now retain their encounter resolution times.
A native one-round distraction transaction requires a resolved full-effect,
nondamaging source on self within the casting interval, actual-distraction
confirmation and a unique source-casting/round binding. Its Concentration DC
uses the frozen source save DC plus the pending spell's level, including a
source with no actual saving throw. It neither reruns the source spell nor
charges its resources again. Failure permanently interrupts the pending cast.
The generic environmental API cannot accept an arbitrary spell DC instead.
Source: PHB/SRD Concentration nondamaging-spell distraction row and footnotes.
Legacy untimed outcomes, source effects outside shared spell defenses,
spell-driven weather, UI and exact same-second event ordering remain pending.
No tests, compilation checks or audits were run.

Unverified implementation continuation — initial one-round casting injuries:
the start API/form now accepts distinct already resolved, positive-damage,
current-second incoming hits against self as initial casting interruptions.
Each receives its own damage + 10 + spell-level Concentration check and stores
source hit identity, die, total and outcome; HP damage is not applied again.
Any failed check loses the attempt after its one action/resource payment, as
with failed defensive casting. Later injury checks now also retain totals.
Source: PHB/SRD Concentration injury rules; Complete Arcane p.110.
The controller still identifies which same-time hits actually interrupted
casting. Nonweapon initial damage, automatic activation-window detection and
remaining spell-driven/grapple distractions remain pending. No tests,
compilation checks or audits were run.

Unverified implementation continuation — defensive one-round spell start:
Hail's native start/form now accepts optional defensive Concentration at
DC 15 + effective spell level, with Combat Casting's qualifying +4. The check
is recorded with the pending cast. Failure still spends the full-round action,
slot and preparation once, permanently ends the attempt and creates no active
effect; success avoids the attempt's provocation while subsequent distractions
remain independent. Defensive casting cannot be added retroactively through
the generic distraction API. Source: PHB/SRD Concentration, defensive casting
and Combat Casting. Nondefensive initial threats and unrelated distractions
still require external resolution; full initial-injury integration and other
one-round spells remain pending. No tests, compilation checks or audits ran.

Unverified implementation continuation — environmental casting check UI:
pending one-round casts now have an explicit distraction selector, unique event
identity, evidence and Concentration d20 form. Retained checks display their
kind, die, native DC/total, result and escaped source text even after casting
interruption. Submission calls the native per-event transaction, so UI input
does not bypass duplicate rejection or permanent failure. Source: PHB/SRD
Concentration distraction table. Automatic discovery, spell-driven distractions,
grapple/component rules and defensive-casting checks remain pending. No tests,
compilation checks or audits were run.

Unverified implementation continuation — one-round environmental Concentration:
typed distraction events now resolve vigorous/violent/extraordinary motion,
entanglement, blinding wind/rain and wind-driven debris at the sourced base DC
plus the casting's recorded spell level. Each stores event/source, die, total,
DC, result and encounter time; duplicate events cannot be retried and failure
permanently ends the pending casting without refund or an additional action.
Pending castings now retain effective spell level explicitly and injury DCs
use that value. Heighten is rejected by the current pilot pending verified
casting-time handling rather than inheriting a potentially wrong duration.
Source: Revised SRD Concentration,
https://www.d20srd.org/srd/skills/concentration.htm; CAr p.110.
UI, ongoing-condition event discovery, grappling/component restrictions,
spell-driven distractions and defensive-casting checks remain pending.
No tests, compilation checks or audits were run.

Unverified implementation continuation — irreversible casting interruption:
shared class-play completion and encounter-condition refresh now permanently
end pending one-round castings when the source becomes unconscious/dead or
nauseated. The reason stays in the casting record; later healing or condition
removal cannot revive that interrupted cast. Existing active effects are not
ended by this pending-cast rule. Beginning requires a registered conscious,
nonnauseated source, and completion separately rejects nausea. Source:
PHB casting/Concentration and nauseated condition; Complete Arcane p.110.
This covers transitions using the shared refresh paths. Other interruption
types, direct imported state rewrites and complete mental/component-specific
incapacitation rules remain pending. No tests, compilation checks or audits
were run.

Unverified implementation continuation — Hail allocation controls/event ending:
successful same-second completion now exposes an origin-grid/affected-creature
form with geometry evidence, full-footprint confirmation and origin-path
confirmation. Frozen allocations remain visible alongside casting history.
Shared defense resolution now ends the Hail event after every frozen creature
has a recorded outcome, including resistance/immunity results; it cannot
silently retain an unresolved instantaneous effect after its full recipient
set finishes. Empty sets were already ended at allocation.
Source: Complete Arcane p.110, Hail of Stone. Exact grid-intersection/vertical
geometry, object damage and external-caster completion remain pending. No
tests, compilation checks or audits were run.

Unverified implementation continuation — Hail cylinder recipient binding:
successful one-round completion now records its completion second. A native
area-allocation transaction freezes the affected creature set once before any
defense, checks medium origin range (including Enlarge), same plane and a
five-foot grid-distance footprint, and requires sourced confirmation of full
grid/vertical cylinder coverage and origin line of effect. Shared Hail defense
resolution rejects unallocated targets and later-second damage banking. Empty
creature sets end the event without refunding casting costs.
Source: Complete Arcane p.110, Hail of Stone; PHB cylinder/range rules.
Exact three-dimensional/grid-intersection coverage is externally adjudicated;
this is not a complete automatic cylinder geometry solver. Object/dead-body
damage, allocation UI, external caster completion and remaining delivery
interactions are pending. No tests, compilation checks or audits were run.

Unverified implementation continuation — one-round arcane failure resolution:
start now freezes any verified 0–100% applicable ASF chance rather than
supporting only zero. The next-turn completion transaction requires a valid
percentile when needed, records it once, and creates no active effect on
failure; the original full-round action, slot and preparation stay spent.
The completion form displays the frozen chance and requests that percentile.
Zero-ASF callers retain the existing no-roll completion API. Source: PHB arcane
spell failure and casting times; Complete Arcane p.110, Hail of Stone.
This supersedes the zero-only boundary. Equipment changes during casting,
generic longer-casting consumers, noninjury interruption automation and full
area delivery remain pending. No tests, compilation checks or audits were run.

Unverified implementation continuation — one-round casting controls:
the casting panel now offers known Hail of Stone tracks, armor context and
initial threat/distraction confirmation, plus pending-cast injury, completion
and abandonment forms. Native start preflight requires verified zero applicable
ASF before resource expenditure; unresolved/nonzero failure chances cannot be
silently treated as a successful completed cast. Pending history remains
visible after completion/interruption. Source: Complete Arcane p.110; PHB
casting times, arcane failure and Concentration.
Nonzero ASF resolution, remaining metamagic timing, generic longer-casting
consumers, noninjury interruption automation and full area delivery remain
pending. No tests, compilation checks or audits were run.

Unverified implementation continuation — one-round Hail of Stone lifecycle:
native start now spends a full-round action/casting resources once and stores
the frozen event outside active effects. Completion requires the next actual
own-turn boundary, six elapsed seconds, no turn actions yet, resolved injury
checks and explicit other-interruption confirmation. Only then is the spell
event available for defenses/damage. Shared self damage queues Concentration
checks (DC 11 plus full/half continuous damage); failure or explicit abandonment
retains spent resources and creates no effect. A pending cast prevents another
ordinary spell unless first abandoned. Source: PHB one-round casting and
Concentration; Complete Arcane p.110, Hail of Stone.
Boundaries: UI, noninjury interruption automation, other one-round spells,
casting-time-changing metamagic, late-bound choices/variables, complete action
interruption and cylinder/object delivery remain pending. Initial threats and
other distractions still require controller confirmation. No tests,
compilation checks or audits were run.

Unverified implementation continuation — unsupported casting-time expenditure:
current-state source reading found that ordinary cast recording previously
accepted a null action cost and immediately created an effect, even for a
Longer/unknown profile. The shared cost recorder now rejects that case before
action, slot or feature spending and before touch-charge discharge. A numeric
preview does not authorize immediate execution. Quicken's shared transform
also rejects Longer/unknown profiles pending verified timing, so an unresolved
profile cannot bypass the new gate simply by requesting Quicken.
Source: PHB/SRD spell casting times and Quicken Spell; Complete Arcane p.110,
Hail of Stone (one round). Earlier notes that implied Longer was already
rejected at execution were too broad; this change supplies that missing gate.
Actual one-round start/concentration/completion, longer-casting workflows and
their legal shortening cases remain pending. No tests, compilation checks or
audits were run.

Unverified implementation continuation — first-level CAr Wu Jen entries:
Accuracy, Animate Water, Animate Wood, Backbiter and Hail of Stone now have
explicit Wu Jen 1 association using their existing native spell definitions.
Hail of Stone's sourced profile now records capped CL d4 area damage, no save,
SR, creature/object applicability, verbal/somatic components and a 5 gp material
cost. Its printed one-round casting time is deliberately classified Longer
on the current action model; it is not shortened to a full-round action or a
standard action. Native one-round casting completion/interruptions and full
cylinder/object delivery remain pending. Source: Complete Arcane pp.91–92,
Wu Jen list; p.110, Hail of Stone (original PDF page index 109).
Other listed spells retain their existing partial execution profiles, and
remaining custom spell definitions still require implementation. No tests,
compilation checks or audits were run.

Unverified implementation continuation — core racial/class language eligibility:
starting-slot selection now natively checks the seven core racial bonus-language
lists and the Cleric (Abyssal/Celestial/Infernal), Druid (Sylvan) and Wizard
(Draconic) additions. Core-list rejection cannot be overridden by the form's
external eligibility checkbox. Druidic and catalog languages tagged Secret
are excluded from this path. Wu Jen substitution is charged only when neither
the ordinary racial list nor another class option already permits the language.
The editor explains that external confirmation applies to unsupported races.
Source: Revised SRD Races, https://www.d20srd.org/srd/races.htm; Complete Arcane
p.15, Bonus Languages. Noncore race lists, untagged secret-language metadata,
legacy choices and creation-history projection remain pending. No tests,
compilation checks or audits were run.

Unverified implementation continuation — starting bonus-language editor:
the ordinary editor now displays retained native language slots and offers the
next unfilled first-level slot from the language catalog. It captures racial
eligibility confirmation and its source, while Wu Jen's Draconic/Giant option
uses the same slot without that racial-list confirmation. Native selection
enforces the one-substitution limit and frozen capacity. Submission cannot
share a save with a level advance and retains one enclosing revision increment.
Source: Complete Arcane p.15, Bonus Languages; PHB/SRD starting languages.
Racial-list checking remains explicit adjudication; imported language choices,
history-aware creation and later skill learning still require separate work.
No tests, compilation checks or audits were run.

Unverified implementation continuation — starting language slots/Wu Jen option:
native starting bonus-language records now use explicit Intelligence-capacity
slots. Acquisition is restricted to character level 1, freezes capacity on the
first recorded choice, rejects occupied/out-of-capacity slots and known
languages, and feeds normal language knowledge/predicates. Racial eligibility
requires an explicit source and confirmation. A first-level Wu Jen may instead
use Draconic or Giant for one such slot; only one substitution is allowed and
it increases neither slot capacity nor ordinary feat/skill expenditure.
Source: Complete Arcane p.15, Bonus Languages; Revised SRD Races and Speak
Language (https://www.d20srd.org/srd/races.htm and
https://www.d20srd.org/srd/skills/speakLanguage.htm).
UI, fully native racial eligibility, legacy/duplicate-import reconciliation,
temporary-Intelligence creation rulings and history projection remain pending.
This is not the skill-based later-language learning path. No tests,
compilation checks or audits were run.

Unverified implementation continuation — Wu Jen book availability:
native typed book-access records and scene controls now capture availability,
source and encounter time by normalized book label. Positive Wu Jen
preparations require an available recorded book containing that spell;
Read Magic retains its memory exception and clearing preparations remains
allowed. Book loss changes neither learned entries nor already prepared
copies, so casting existing preparations does not spuriously require a book.
Free level-book acquisitions establish access to their receiving book. Legacy
entries without an access record need explicit confirmation before preparation.
Source: Complete Arcane p.16, Spellbooks; PHB preparation from spellbooks.
Physical item identity, multiple-book copying, transcription, availability event
history and acquisition-history integration remain pending. No tests,
compilation checks or audits were run.

Unverified implementation continuation — free-book acquisition timing/access:
the Wu Jen free-book transaction now requires the actual current character
level to contain the relevant Wu Jen class acquisition frame. It derives the
maximum selectable spell level from that actual Wu Jen class level's slot row,
not a later prestige-advanced casting track. A delayed first-book or level-up
selection therefore cannot use newly acquired casting progression to enlarge
an earlier free choice. Source: Complete Arcane p.16, Spellbooks: level-up
spells are based on the new Wu Jen level. Historical backfill remains a
separate missing transaction; this change supplies no extra prestige-class
learning grants and does not infer such grants from +1 casting progression.
No tests, compilation checks or audits were run.

Unverified implementation continuation — native Guardian/Extra Secret feats:
the Complete Arcane module now defines Guardian Spirit and repeatable Extra
Spell Secret as native General feats, so runtime name/identity matching and
ordinary feat selection need not rely on an incidental imported entry.
Guardian's current qualification uses Wu Jen 1's Watchful Spirit; Extra Secret
uses Wu Jen 3's Spell Secret and second-level arcane/divine spellcasting.
Extra-secret binding now accepts qualifying second-level casting from another
acquired class instead of incorrectly requiring Wu Jen Intelligence 12 and
second-level Wu Jen slots. Existing ordinary capacity is used, not remaining
unspent slots, so spending today's spells does not erase the prerequisite.
Source: Complete Arcane p.80, Guardian Spirit and Extra Spell Secret.
Other classes independently granting the prerequisite features, special casting
ability substitutions, historical proof and alternative spell systems remain
separate boundaries. No tests, compilation checks or audits were run.

Unverified implementation continuation — shared prepared-copy accounting:
the native prepared-copy lookup now sums every explicit matching preparation
row with overflow checking rather than taking the first row. A present set
of zero-count rows still overrides legacy spell-knowledge preparation fields;
legacy counts are used only when no explicit row exists. The lookup uses the
existing native class identity equivalence for display-name/underscore keys,
so aliases do not hide prepared copies or mix different casting tracks.
Source: PHB prepared-spell expenditure and preparation rules; Complete Arcane
p.15, Wu Jen preparing spells as a Wizard. This is shared accounting, not a
new prepared-metamagic variant subsystem or automatic preparation. Daily
capacity validation, book availability and acquisition-history boundaries
remain separate. No tests, compilation checks or audits were run.

Unverified implementation continuation — Wu Jen book acquisition editor:
ordinary editing now displays retained level-by-level book acquisitions and
accepts the current level's receiving book and new spell names. The route
delegates counts, eligibility and duplicate checks to the native acquisition
transaction, forbids simultaneous level advancement, and keeps the enclosing
save's single revision increment. Recorded acquisitions and their acquired
knowledge entries cannot silently disappear through ordinary editing; a
spellbook-loss/history transaction must own such a change. Preparation counts
remain editable separately and are not frozen by this guard.
Source: Complete Arcane p.16, Spellbooks. Physical book availability/loss,
transcription, legacy backfill, temporary-Intelligence rulings and full missing
spell definitions remain pending. No tests, compilation checks or audits
were run.

Unverified implementation continuation — Wu Jen free spellbook acquisitions:
a native current-level transaction records each level's free acquisition once.
At first level it adds all currently cataloged Wu Jen cantrips plus exactly
three first-level choices and the positive Intelligence bonus; later levels
add exactly two distinct new spells of an accessible castable level. It checks
Intelligence, slot access, source-list membership and existing book entries,
records receiving book, acquired names, character level and Intelligence
modifier, and adds knowledge entries with zero preparations. No free prepared
copy or daily slot is granted. Source: Complete Arcane pp.15–16, Spells and
Spellbooks. Current catalog gaps still limit selectable spells; UI, historical
backfill, temporary-Intelligence acquisition rulings, transcription/costs,
book availability and editor preservation remain pending. No tests,
compilation checks or audits were run.

Unverified implementation continuation — Wu Jen upper-level SRD access:
the native spell list now includes the printed level 7–9 SRD-defined entries,
including Disintegrate at Wu Jen 7 rather than its Wizard level. Original PDF
page 95 (PDF index 94) provides ordered text that resolves the previously
interleaved web extraction. It also places Horrid Wilting in the eighth-level
Water group; the native mastery map now includes that entry for both casting
and conditional competence saves. Source: Complete Arcane p.95, Wu Jen list,
https://manuals.plus/m/4df1346131751b0af50f2a710941fcba0f88653149308b58b32273bc2d8d0078.pdf.
Direct PDF downloading/rendering was unavailable, but the PDF's page-indexed
text was accessible. CAr-only missing definitions, full spellbook acquisition
and each spell's execution remain separate pending work; list association is
not evidence that the spell is implemented. No tests, compilation checks or
audits were run.

Unverified implementation continuation — Wu Jen middle-level SRD spell access:
the native track now explicitly includes the SRD-defined entries from the
printed level 2–6 Wu Jen lists, retaining Wu Jen-specific spell levels rather
than inheriting Wizard levels. Existing Greater Magic Weapon/Greater Scrying
mastery matching now also recognizes the native parenthesized spell names, so
canonical catalog names do not silently miss their elemental groups. Source:
Complete Arcane pp.92–94, Wu Jen spell list; p.16, Elemental Mastery.
Only catalog identity spellings were consulted in the compatibility source;
no reference-project data structures were adopted. CAr-only spell definitions,
remaining upper-level associations, book acquisition and complete independent
spell execution remain pending. No tests, compilation checks or audits were run.

Unverified implementation continuation — Wu Jen low-level lists and Read Magic:
the native class now has its complete printed cantrip list and the SRD-defined
subset of first-level spells explicitly associated with its casting track.
Custom CAr first-level definitions and higher-level spell-list associations
remain pending; no Wizard-wide list fallback is used. Read Magic is available
in the Wu Jen catalog within acquired spell-level access without requiring a
book entry, matching its memory-preparation exception. Casting still requires
an actual unspent prepared copy and normal slots; the exception neither adds
a preparation nor bypasses ordinary casting restrictions.
Source: Complete Arcane p.16, Spellbooks; pp.91–92, Wu Jen spell list.
Starting book contents, level-up learning, transcription, missing spell entries
and history-aware book acquisition remain pending. No tests, compilation
checks or audits were run.

Unverified implementation continuation — native Wu Jen class definition:
Complete Arcane's native module now includes the missing Wu Jen class record:
d4 Hit Die, half BAB, poor Fortitude/Reflex, good Will, two skill points, listed
class-skill groups, nonlawful entry, simple weapons only, prepared Intelligence
arcane casting and all twenty base slot rows. Named acquisition levels connect
the class metadata to the existing native feature APIs rather than assuming
those APIs alone create a casting class. Source: Complete Arcane pp.15–16,
Table 1-3. The module's original source reference applies to this record.
This supplies the class chassis, not a full spellbook implementation or a
complete Wu Jen spell list. Spell-list coverage, starting/level-up spellbook
acquisitions, Read Magic preparation exception, bonus languages and historical
feature selection remain pending. No tests, compilation checks or audits
were run.

Unverified implementation continuation — cross-source Wu Jen obligations:
initial/class Spell Secret taboo selection now checks existing extra-secret
taboos as well as class obligations, completing the distinct-additional-taboo
check in both acquisition directions. Ordinary editor preservation also checks
that retained extra-secret ordinals still have their supporting selected feat
occurrences; removing a supporting feat cannot silently leave its permanent
binding usable through the ordinary edit transaction. The casting path already
checks ordinal support independently. Source: Complete Arcane p.16, Taboos;
p.80, Extra Spell Secret. This does not settle feat loss/retraining or replace
history-aware transitions; semantically equivalent free-text taboos still need
adjudication. No tests, compilation checks or audits were run.

Unverified implementation continuation — Extra Spell Secret controls and taboos:
the ordinary editor now lists retained extra-secret pairs and taboos and offers
the first unfilled native feat ordinal with known-spell, modification and taboo
inputs. Submission uses the acquisition transaction without sharing a level
advance or adding a second revision increment. A separate scene form records
confirmed extra-secret taboo breaches with their own feat-slot identity; they
use the same remaining-day casting restriction, retained history and explicit
daily clearance as class taboos. Source: Complete Arcane p.80, Extra Spell
Secret; p.16, Taboos. Historical acquisition proof, other classes' secrets,
parameterized feat identities and import validation remain pending. No tests,
compilation checks or audits were run.

Unverified implementation continuation — Extra Spell Secret native acquisitions:
separate ordinal feat slots now retain permanent secret/taboo pairs and their
character acquisition level. Selection requires a selected Extra Spell Secret
feat occurrence, Wu Jen's Spell Secret ability, second-level Wu Jen casting
progression/Intelligence and a known Wu Jen spell. Class and feat secrets share
duplicate-modification checks and ordinary casting transformations; different
modifications may affect one spell without raising its slot level. Each new
extra secret requires an additional distinct taboo. Ordinary edits preserve
acquired pairs. Source: Complete Arcane p.80, Extra Spell Secret; p.16, Taboos.
Boundaries: acquisition UI, extra-taboo breach selection, historical prerequisite
proof, parameterized/imported feat identities and other classes with Spell
Secret remain pending. Current selection handles explicit native feat
occurrences, not arbitrary text grants. No tests, compilation checks or audits
were run.

Unverified implementation continuation — Guardian Spirit negative-level saves:
the native queue and scene form now support due self negative-level removal
saves, with a distinct consumer bound to index, due time, DC and current
encounter second. The ordinary negative-level resolver replaces its actual
Fortitude die before recovery/permanent-loss decisions, sharing Guardian's
single daily saving-throw use. The existing atomic level-loss transaction
still owns advancement, ranks, feats and HP consequences; a rejected level-loss
transaction does not persist partial spending. No early/additional removal
check or restoration of lost slots is granted by queueing a die.
Source: Complete Arcane p.80, Guardian Spirit; PHB/SRD Energy Drain removal saves.
The existing index-based ledger's identity limits and unsupported level-loss
histories remain; other save consumers and initial disease exposure are still
pending. No tests, compilation checks or audits were run.

Unverified implementation continuation — extra disease save input and trigger:
the disease Guardian form can now explicitly select the extra blindness/drain
check rather than the primary daily save; the route uses the distinct native
consumer and rejects disease profiles lacking that extra check. Blindness
trigger detection now uses only validated damage rolls for abilities actually
listed by the disease, capped to current ability scores as in the damage
resolver. An unrelated submitted damage field or a rolled amount capped below
two therefore cannot trigger an extra save or charge Guardian Spirit.
Source: Complete Arcane p.80, Guardian Spirit; PHB/SRD disease-specific effects.
Primary success/nontriggering damage leaves the reroll unspent. Initial
infection and other independent save consumers remain pending. No tests,
compilation checks or audits were run.

Unverified implementation continuation — disease-specific extra saves:
Guardian Spirit now has a distinct daily-disease extra-save consumer for the
native blindness/permanent-drain profiles. The primary daily save remains
unchanged; only an actual failed daily save whose damage triggers the extra
Fortitude check can consume the queued replacement. It shares the existing
daily budget and disease-case/time/state binding. The ordinary atomic damage
resolver still validates damage dice and applies blindness/drain consequences;
a primary success or nontriggering damage spends no reroll.
Source: Complete Arcane p.80, Guardian Spirit; PHB/SRD disease-specific effects.
Current initial infection exists only as a Dread Necromancer touch rider, not
a general externally identified exposure transaction. A general infection
event identity and its Guardian integration therefore remain pending, as do
extra-save UI and unsupported disease profiles. No tests, compilation checks
or audits were run.

Unverified implementation continuation — Guardian Spirit daily disease UI:
the shared panel now lists due self disease cases with their current due time
and consecutive-success count, and accepts an immediate replacement Fortitude
die. The route delegates queue binding and shared daily resource eligibility
to the native disease transaction. The existing daily disease save owns damage,
recovery and case advancement; the form explicitly grants no additional check
and does not stand in for initial infection. Source: Complete Arcane p.80,
Guardian Spirit; PHB/SRD Disease. Initial infection, disease-specific extra
saves and remaining independent save consumers are still pending. No tests,
compilation checks or audits were run.

Unverified implementation continuation — Guardian Spirit daily disease saves:
a typed disease queue now binds to the self case index, disease name, due time
and consecutive-success state. It requires a due daily check and immediate
confirmation, then shares the same Guardian save budget as spell, poison and
Slippery Mind consumers. Daily disease resolution applies the replacement to
the actual Fortitude check before damage and consecutive-save recovery; it
retains both reroll and save facts. It does not grant a new daily disease
check or cure prior ability damage. Source: Complete Arcane p.80, Guardian
Spirit; PHB/SRD Disease daily saves and consecutive-success recovery.
Initial infection, disease-specific extra saves, disease UI and other save
consumers remain pending. Index-based case identity retains the disease
ledger's existing limits; due-time and state binding prevent reuse after an
ordinary case advance. No tests, compilation checks or audits were run.

Unverified implementation continuation — Slippery Mind Guardian controls:
Guardian Spirit's scene panel now lists due unused Slippery Mind retries and
accepts an immediate replacement d20 for the selected retry. It delegates
actual-source, feature and daily-budget checks to the native transaction;
the existing retry resolver remains responsible for consuming the sole retry
and removing its original condition only on success. Spell queue creation also
rejects exhausted effect rounds and castings bound to another target, avoiding
unusable self-save inputs. Typed consumer, source/round and same-second binding
prevent a pending input from applying to a different supported save event.
Source: Complete Arcane p.80, Guardian Spirit; PHB/SRD Rogue, Slippery Mind.
Other independent save consumers, history-aware acquisition and combined
reroll sequencing remain pending. No tests, compilation checks or audits
were run.

Unverified implementation continuation — Guardian Spirit and Slippery Mind:
a third typed queue consumer now binds Guardian Spirit to a due unresolved
Slippery Mind retry with a surviving self and an ongoing qualifying condition.
The retry resolver replaces its actual die before success determination and
condition removal, sharing the existing daily Guardian save budget. The
feature supplies no extra Slippery Mind attempt. The retry's conditional save
calculation also includes Elemental Mastery's competence-aware delta where
applicable. Source: Complete Arcane p.80, Guardian Spirit; PHB/SRD Rogue,
Slippery Mind. The UI for this consumer and remaining independent save paths
are still pending. Full reading of spell-defense resolution established that
Countersong already participates after rerolls; no change to that rule was
needed. No tests, compilation checks or audits were run.

Unverified implementation continuation — Guardian Spirit poison controls:
the Guardian Spirit panel now offers self poison exposures and explicit
initial/secondary stage selection, replacement Fortitude d20 and immediate-use
confirmation. Submission delegates stage eligibility, due time, daily budget
and queue exclusivity to the native poison transaction. The pending-input
display now identifies spell versus poison consumers; both use the existing
native clear operation. Native poison resolution owns save consequences and
actual daily spending; this form does not create an additional poison save.
Source: Complete Arcane p.80, Guardian Spirit; SRD Poison stage rules.
Unsupported toxin profiles remain rejected by the engine, and other nonspell
save consumers and combined reroll sources remain pending. No tests,
compilation checks or audits were run.

Unverified implementation continuation — Guardian Spirit poison saves:
typed pending save input now distinguishes spell and poison consumers. A new
poison queue binds to the actual exposure identity, dose, exposure time and
initial/secondary stage, validates stage order and secondary due time, and
uses the same daily save resource as spell rerolls. Native ability-damage
poison resolution applies the replacement before its actual success/effects;
poison immunity and no-save stages do not charge a use. Existing spell queues
default to the spell kind for compatibility. Source: Complete Arcane p.80,
Guardian Spirit; SRD Poison initial/secondary saving throws.
Poison UI and other nonspell consumers remain pending. Multiple independent
reroll sources still require explicit combination handling; one pending source
cannot silently consume the other source's queue. No tests, compilation checks
or audits were run.

Unverified implementation continuation — Guardian Spirit save controls:
the Wu Jen scene panel now shows the separate daily save budget, eligible
unresolved casting choices, immediate-use confirmation and replacement d20.
Submission queues native save input; the ordinary spell-save resolution still
owns consequences and actual daily expenditure. Pending input displays its
casting/round/time binding and can be cleared through a native cancellation
transaction that neither reverses completed saves nor refunds spent uses.
Source: Complete Arcane p.80, Guardian Spirit.
This supersedes the missing UI/cancellation boundary for spell saves only.
Nonspell save consumers and multiple simultaneous reroll sources remain open.
The controller must still establish immediate timing before committing original
save consequences. No tests, compilation checks or audits were run.

Unverified implementation continuation — Guardian Spirit native spell saves:
a typed pending replacement now binds to one incoming casting, effect round
and encounter second. The native queue requires Wu Jen/Guardian Spirit,
immediate-use confirmation, an unresolved save and one remaining daily save
use. Actual shared self-save resolution consumes the queue, replaces the die
even if worse, and spends its separate daily resource. SR, immunity, waived
saves and other targets do not spend it. The actual replacement participates
in normal save success and downstream effects. Simultaneous Lucky/Guardian
save queues are rejected pending explicit multiple-reroll handling. Day refresh
clears pending input and daily expenditure. Source: Complete Arcane p.80,
Guardian Spirit; p.15, Watchful Spirit. Unlike initiative's explicit better-of
two rule, this save path uses the replacement die.
Boundaries: UI, nonspell saving-throw consumers, queue cancellation and complete
interactions with other reroll sources remain pending. Timing still requires
controller confirmation before committing the save's consequences. No tests,
compilation checks or audits were run.

Unverified implementation continuation — Wu Jen bonus-feat editor and progression:
the ordinary first-level editor now offers cataloged metamagic feats in the
dedicated Wu Jen bonus pool, displays retained selection and delegates
prerequisites/duplicates to the engine transaction. Selection cannot share a
save with another advancement; the enclosing save owns one revision increment.
The shared advancement path now requires that class bonus before leaving Wu
Jen 1 and an elemental mastery before leaving Wu Jen 6, alongside the existing
taboo/secret acquisition checks. Source: Complete Arcane pp.15–16, Bonus Feat,
Elemental Mastery and Taboos. Parameterized feat bindings, history-aware
acquisition and legacy backfill still require implementation; the selector
does not imply every listed feat's execution is complete. No tests, compilation
checks or audits were run.

Unverified implementation continuation — Wu Jen initial metamagic and alignment:
a native first-level bonus-feat transaction uses a dedicated class pool in the
existing ability acquisition structure. It requires a cataloged Metamagic feat,
checks its acquisition-time prerequisites, rejects an occupied slot and an
already possessed nonrepeatable feat, and records the character acquisition
level. The feat enters the normal native effect pipeline without spending an
ordinary feat choice. Ordinary persisted editing preserves that selection.
Shared Wu Jen advancement now rejects lawful alignment; this does not invent
a loss of retained abilities after an alignment change. Source: Complete
Arcane p.15, Alignment and Bonus Feat.
Acquisition UI/history and parameterized metamagic choices remain pending;
generic metamagic catalog presence does not prove complete feat execution.
No tests, compilation checks or audits were run.

Unverified implementation continuation — Elemental Mastery competence saves:
native spell-defense saves for self now include the selected mastery group's
+2 competence bonus, using the same explicit spell-group map as casting.
The evaluator creates a conditional typed-bonus context and compares it with
the already Spellgrace-aware baseline. This preserves competence stacking
against Spellgrace, Swashbuckler Grace, equipment and active spell bonuses;
it does not blindly add another +2 to an existing competence total. Unconditional
sheet saves are unchanged. Only actual spell origins qualify on this path;
other targets and unmapped spells receive no inferred bonus.
Source: Complete Arcane p.16, Elemental Mastery; pp.91–95, spell groups.
Boundary: this covers shared native spell defenses, not independent external
save resolvers or every supplementary spell classification. History-aware
selection and malformed/imported-state coverage remain incomplete. No tests,
compilation checks or audits were run.

Unverified implementation continuation — upper-level elemental spell groups:
the native mastery map now includes explicitly grouped level 4–9 entries from
Complete Arcane pp.93–95, including All-group Scrying/Greater Scrying. It retains
book groups for Dimension Door (Earth), Poison Needles (Metal), Ironwood (Wood)
and Cloud Chariot (Water), rather than inferring groups from descriptors or
spell names. The ordinary editor now offers the five-element selection at
Wu Jen 6+ and shows retained selections. Submission calls the native selection
transaction and retains the enclosing save's single revision increment.
Source: Complete Arcane p.16 and pp.91–95, original book reproduction:
https://manuals.plus/m/4df1346131751b0af50f2a710941fcba0f88653149308b58b32273bc2d8d0078.
Supplement spell classification, completeness of source-list transcription,
the competence saving-throw bonus and history-aware acquisition remain open.
This expands the earlier level 0–3 mapping without claiming full Wu Jen
implementation. No tests, compilation checks or audits were run.

Unverified implementation continuation — Wu Jen Elemental Mastery casting:
native Earth/Fire/Metal/Water/Wood selection now requires actual Wu Jen 6+,
rejects replacement, and is preserved by ordinary editor comparisons. Ordinary
Wu Jen casting gains +2 CL for currently mapped spells in the selected group,
including All entries. This affects CL-dependent variables/checks, not spell
level, slots or save DC. It precedes the existing Hamper Magic CL reduction.
Verified native groups currently cover the explicitly grouped level 0–3 list
entries on Complete Arcane pp.91–92; ungrouped spells and unmapped entries gain
no inferred benefit. In particular Steam Breath uses Water despite fire damage,
and Cat's Grace uses Fire despite lacking fire damage. Source: Complete Arcane
p.16, Elemental Mastery; pp.91–92, Wu Jen spell list, original reproduction:
https://manuals.plus/m/4df1346131751b0af50f2a710941fcba0f88653149308b58b32273bc2d8d0078.
Remaining work: grouped level 4–9 entries, supplement spell groups, the +2
competence save bonus, acquisition UI/history, dedicated item/variant rulings
and exhaustive malformed-record handling. No tests, compilation checks or
audits were run.

Unverified implementation continuation — Wu Jen acquisition-level advancement:
the shared genuine-level advancement entry point now requires the initial
taboo before advancing Wu Jen 1, and the selected Spell Secret plus its
additional taboo before advancing from Wu Jen 3/9/12/15/18. Ordinary editor
and build advancement routes already call this engine entry point. It does
not mistake level 6 for a Spell Secret grant or restrict unrelated classes.
Source: Complete Arcane pp.15–16, Spell Secret, Elemental Mastery and Taboos.
This enforces completion at each supported current-level acquisition during
new Wu Jen progression. It does not retroactively validate every earlier
level of a legacy character, supply missing acquisition-history actions, or
enforce Extra Spell Secret feat obligations. Those remain open; this is not
a claim that Wu Jen advancement is fully implemented. No tests, compilation
checks or audits were run.

Unverified implementation continuation — initial Wu Jen taboo acquisition:
Wu Jen level 1 now has a native initial-taboo selection transaction and an
ordinary editor field. Selection requires nonempty bounded text, rejects an
occupied first-level slot or repeated taboo text, and persists the obligation
used by the existing breach controls. It cannot be combined with another
level advance, replaced by an ordinary edit, or used to silently rewrite an
acquisition-history character. The enclosing editor retains one revision
increment. Source: Complete Arcane p.16, Taboos (one at first level).
This implements current first-level acquisition; higher-level legacy backfill,
mandatory completeness at advancement, history-aware acquisitions and automatic
violation/calendar detection remain pending. No tests, compilation checks or
audits were run.

Unverified implementation continuation — taboo violation UI and stolen spells:
Wu Jen scene controls now offer a recorded-taboo selector, unique breach event,
adjudication source and explicit violation confirmation. A separate retained
history displays active restrictions and clearance times with escaped text.
The route delegates state changes to the native breach transaction. Casting
a stored stolen spell now consults the same taboo restriction before action
or energy expenditure, including immediate absorbed-spell reuse. Conversion
to an own Spellthief spell already consults ordinary cast preview, so both
spellcasting paths share the restriction. Stored SLAs and item activation are
separate from this spellcasting change. Source: Complete Arcane p.16, Taboos;
Complete Adventurer, Spellthief Steal Spell/Absorb Spell.
First-level taboo acquisition, historical backfill and automatic calendar or
violation detection remain pending. No tests, compilation checks or audits
were run.

Unverified implementation continuation — Wu Jen taboo breach lifecycle:
an explicit native transaction records a confirmed violation of an acquired
taboo, its event identity, copied obligation, encounter time and adjudication
source. Duplicate events are rejected. Ordinary spell previews now reject
further casting before resource payment while any recorded breach is active.
The literal source restriction is applied to further ordinary spellcasting,
including another class track; this is not a loss of class abilities or an
antimagic effect. Existing effects and nonspell abilities remain intact.
The shared explicit day refresh clears the restriction and retains the event
with its clearance time. Source: Complete Arcane p.16, Taboos, original text
reproduction linked in the prior taboo-obligation note.
Boundaries: violation adjudication and calendar/day refresh remain explicit
controller inputs. No automated taboo detector, breach UI, first-level taboo
selection/backfill, stolen-spell casting integration or separate item ruling
is supplied by this change. No tests, compilation checks or audits were run.

Unverified implementation continuation — Spell Secret taboo obligation:
each new native Spell Secret transaction requires an additional described
taboo and commits both records atomically. Empty, excessive-length, repeated
text and occupied taboo slots are rejected. The acquisition form collects the
new taboo and displays retained obligations; ordinary editor comparisons
preserve existing taboo records. Source: Complete Arcane p.16, Taboos, which
requires a first-level taboo and an additional taboo for every learned secret.
Source reproduction: https://manuals.plus/m/4df1346131751b0af50f2a710941fcba0f88653149308b58b32273bc2d8d0078.
First-level acquisition, existing-secret backfill, breach events and the
remaining-day spellcasting restriction remain pending. Semantically equivalent
custom descriptions require adjudication. Ordinary effect recording already
retains Extend duration multipliers and applied modifications, so no separate
duration patch was necessary. No tests, compilation checks or audits were run.

Unverified implementation continuation — Spell Secret acquisition UI:
the ordinary editor now lists permanent Wu Jen secrets and offers a known-spell
selector plus the four permitted modifications at an unfilled current class
level 3/9/12/15/18. Submission calls the native acquisition transaction; it
cannot overwrite an existing secret or combine secret acquisition with another
level advance. The enclosing editor owns one save revision increment. Other
levels show retained pairs without offering retroactive acquisition.
Source: Complete Arcane pp.15–16, Spell Secret and Elemental Mastery.
Current-state implementation reading also establishes that the shared casting
path rejects ordinary prepared metamagic requests and has no separate native
prepared-variant cast entry point to extend. That is a shared pending feature,
not an existing secret integration path. Ordinary prepared spells do receive
the permanent modifications added in the preceding implementation note.
Acquisition-history/backfill, Extra Spell Secret, imported malformed records
and dedicated prepared variants remain open. No tests, compilation checks or
audits were run.

Unverified implementation continuation — Spell Secret cast transformations:
Wu Jen cast previews now gather permanent modifications for the selected spell
from acquired native secret records. They apply the common metamagic range and
duration transforms without adding their returned slot adjustments or requiring
feat possession. Still/Silent join component eligibility; Still also suppresses
somatic arcane armor failure. The frozen cast's applied-modification list now
includes secrets, preserving Enlarge for later delivery range checks. Normal
prepared copies and ordinary slot payment remain in use; other casting tracks
receive no secret benefits. A requested duplicate modification is rejected.
Malformed acquisition levels, unsupported modifications and duplicate matching
records are rejected on this casting path. Source: Complete Arcane pp.15–16,
Spell Secret (original book reproduction linked in prior source notes).
Boundary: the common transform requires verified eligible range/duration
metadata; unknown/inapplicable effects are not silently granted. Dedicated
prepared-metamagic variants, item activation, acquisition UI/history, Extra
Spell Secret and exhaustive import validation remain open. This supersedes
the prior statement that ordinary casting has no secret transformation.
No tests, compilation checks or audits were run.

Unverified implementation continuation — Wu Jen Spell Secret acquisition:
native typed permanent spell/modification records are keyed by Wu Jen class
level. The current-level acquisition transaction accepts levels 3, 9, 12, 15
and 18, excludes level 6 (Elemental Mastery), requires a currently known Wu Jen
spell and permits only Enlarge, Extend, Still or Silent. It rejects replacing
an occupied slot or repeating the same modification on the same spell, while
allowing different secrets on one spell. No feat possession or slot increase
is charged by selection. Ordinary editor comparisons preserve existing pairs.
Source: Complete Arcane, printed pp.15–16, Spell Secret and Elemental Mastery;
original book reproduction linked in the preceding source notes.
Boundaries: this adds acquisition/state, not automatic cast transformation.
Casting/preparation integration, acquisition UI, Extra Spell Secret feat slots,
historical or late acquisition and import validation remain pending. In
particular, a stored record alone does not prove an applied spell effect.
No tests, compilation checks or audits were run.

Unverified implementation continuation — Watchful Spirit scene controls:
Wu Jen characters now receive an English scene form for the native initiative
reroll transaction. It captures both d20s, a unique original-event identity,
timing evidence and explicit immediate-before-order confirmation. The route
delegates eligibility, daily limits and duplicate prevention to the engine;
it displays daily expenditure and retained event results with escaped source
text. Existing form revision handling protects submission against stale state.
Source: Complete Arcane p.15, Watchful Spirit, and p.80, Guardian Spirit.
The former UI-route boundary is now implemented but unverified. Initiative
ordering and timing provenance still require controller confirmation; Guardian
Spirit's saving-throw reroll remains pending. No tests, compilation checks or
audits were run.

Unverified implementation continuation — Wu Jen Watchful Spirit:
a native engine transaction now accepts a just-made initiative d20 and its
immediate reroll, keeps the higher die, adds the evaluated initiative modifier,
and records both rolls, the result, encounter time and external timing source
under a unique initiative-event identity. It requires an actual Wu Jen level,
rejects duplicate event use and spends one shared daily resource without a
turn action. Guardian Spirit raises the initiative limit from one to two;
its separate saving-throw reroll remains unimplemented. Shared daily recovery
clears usage while retaining event evidence. Source: Complete Arcane, printed
p.15 (Watchful Spirit) and p.80 (Guardian Spirit), original book reproduction:
https://manuals.plus/m/4df1346131751b0af50f2a710941fcba0f88653149308b58b32273bc2d8d0078.
Boundary: initiative ordering, original-roll provenance and immediate use before
learning that order require controller confirmation. This does not implement
an initiative-order subsystem, UI route, Guardian Spirit save delivery or
retroactive changes to completed checks. Warmage sudden replacement slots
already have separate acquisition-time and metamagic eligibility logic; their
presence is not a verification claim. No tests, compilation checks or audits
were run.

Unverified implementation continuation — permanent Warmage Advanced Learning:
ordinary persisted character edits now preserve each nonempty acquired Warmage
Advanced Learning selection. A native engine comparison rejects removal or
replacement, including raw choice-field submissions; capitalization and outer
whitespace changes remain equivalent. The ordinary editor marks established
Warmage learning fields read-only and explains their permanence. Initial empty
selections remain fillable and the existing learned-spell validator still
controls eligibility. Source: Complete Arcane, printed p.14, Advanced Learning
(Ex): a selected spell is permanently added to the Warmage list.
Source reproduction: https://manuals.plus/m/4df1346131751b0af50f2a710941fcba0f88653149308b58b32273bc2d8d0078.
This guard covers the ordinary editor transaction, not arbitrary imports,
direct draft mutation, acquisition-history rewriting or an explicit retraining
rule. Those paths remain separate implementation boundaries. No tests,
compilation checks or audits were run.

Unverified implementation continuation — Warmage projectile boundary:
Magic Missile already freezes individual damage bounds, places Edge on the
first selected missile, requires all target assignments before defenses, and
combines only missiles assigned to the same target. Generic single-ray delivery
has a different limit: it ends the entire casting after one attack. It now
rejects a frozen casting with multiple damage packets before attack handling,
so one missed ray cannot silently discard the other projectiles or incorrectly
complete the casting. This guard does not implement multiple-ray delivery.
That missing path still needs independent attacks, target allocation, one
chosen Edge-bearing projectile and shared casting/resource ownership.
Advanced Learning currently checks acquisition frames, eligible source lists,
school, duplicate selections and the acquisition-time casting progression;
its permanent selection/editing and historical-state boundaries remain open.
Sources: Complete Arcane, printed pp.13–14, Warmage Edge and Advanced Learning;
original book reproduction linked in the casting-ownership note below.
These are source-directed implementation findings, not a completed class or
verification result. No tests, compilation checks or audits were run.

Unverified implementation continuation — Warmage Edge casting ownership:
the shared native Edge calculator now returns zero for every non-Warmage
casting track before reading ability scores. A multiclass character's other
casting track cannot gain the Intelligence bonus merely through Edge metadata.
An actual Warmage level is required, and Warmage metadata naming an ability
other than Intelligence is rejected rather than silently changing the rule.
The staff activation exception remains supported through its selected Warmage
track; this change does not grant Edge to scrolls, wands or potions.
Source: Complete Arcane, printed pp.13–14 (Warmage Edge), original book text
at https://manuals.plus/m/4df1346131751b0af50f2a710941fcba0f88653149308b58b32273bc2d8d0078.
This is an implementation change, not proof of complete Warmage coverage.
Per-casting projectile allocation, recurring damage, staff track selection and
interactions with other damage modifiers retain their separate implementation
boundaries. No tests, compilation checks or audits were run.

Unverified implementation continuation — ex-class standing is not invalid data:
an established Dragon Shaman totem with incompatible current alignment no longer
produces a global class-choice error that prevents unrelated class actions and
all snapshot-derived statistics. It is surfaced as a class-standing rule-gap
notice while existing native ability/source guards retract the known class powers.
Missing/unrecognized totem choices still require correction, and other classes'
choice rules are unchanged. Class levels, chassis and independent abilities are
not erased. Previously cast Sp effects can continue under their own source rules
without losing all language/stat queries merely because their caster is ex-class.
This is current-state behavior; it does not reconstruct historical alignment loss,
settle alignment-return restoration or prove every imported source is retracted.
Those boundaries remain explicit rather than claiming full ex-class completion.
Source: PHB II printed p.18, Ex-Dragon Shamans. No tests, compilation checks or
audits were run.

Unverified implementation continuation — targeted dispel of voice projection:
native point-targeted delivery now consumes an already recorded unused Dispel
Magic/Greater Dispel event against one unexpired projection. It checks source
planes, current source-actor range to the stored sound point, profile range and
recorded Enlarge, with explicit line-of-effect/suppression adjudication. The
original caster automatically succeeds; otherwise captured CL and the structured
cap are checked against 11 + projection CL, without automatic natural-1/20 results.
Success ends the projection; failure still consumes the dispel delivery. No
second casting/action/resource payment occurs, and resolved/ended deliveries
cannot repeat. English forms select existing dispels and retain all voice history.
Remaining: historical caster-position capture, target-declaration ordering,
additional dispel-check modifiers, area dispel, arbitrary point spells and full
suppression geometry. This is a point-targeted delivery, not counterspelling a
spell-like activation. Source: [SRD Dispel Magic](https://www.d20srd.org/srd/spells/dispelMagic.htm).
No tests, compilation checks or audits were run.

Unverified implementation continuation — multiple adaptation injury inputs:
shared English form controls now list current positive resolved incoming hits
against self, with independent selection and Concentration dice. Blue projection
and brass/copper activation accept all selected injuries through the existing
native per-hit validation. Unselected rolls are not consumed; duplicate/malformed
selection and more than 100 injuries are rejected. Older single-hit submissions
remain accepted, with native duplicate checks across old/new inputs. Displaying
a same-time hit does not prove it interrupted activation: that association still
requires explicit selection/adjudication. Nonweapon interruptions and automatic
activation-window attribution remain open. No tests, compilation checks or audits
were run.

Unverified implementation continuation — Ventriloquism activation injuries:
the native activation now accepts separate source-bound injury checks, requiring
current positive resolved incoming damage against self. Duplicate, cancelled,
stale and other-recipient events are rejected. Each injury uses Concentration
DC 10 + damage + equivalent spell level 1, independently of defensive casting.
Existing damage is not reapplied. Any executed failure still spends the standard
action and discharges the previous held touch charge, but creates no projection.
The original API delegates with an empty injury list; the English form supports
one selected injury, while the native API accepts multiple distinct events.
Automatic activation-window attribution, nonweapon interruption sources and full
multi-injury UI remain open. Sources: PHB II p.13; SRD Concentration/spell-like
activation rules. No tests, compilation checks or audits were run.

Unverified implementation continuation — Ventriloquism proof and warnings:
native proof records now recognize an illusion without a save, preserving the
observer's prior disbelief result and evidence source. A failed ordinary save
does not override later proof. Recorded disbelievers can communicate to another
actual listener, granting one +4 save, including after ordinary failure. Repeated
warnings neither stack nor refresh attempts. Creator knowledge can be recorded
as proof without an artificial save. Sound remains audible after recognition.
English proof/warning/save forms are connected. Proof and communication require
external evidence; channels/action costs, new independent evidence beyond these
paths, hostile misinformation and generalized illusion consumers remain open.
Source: [SRD Illusion disbelief](https://www.d20srd.org/srd/magicOverview/spellDescriptions.htm#illusion).
No tests, compilation checks or audits were run.

Unverified implementation continuation — blue Ventriloquism adaptation:
native activation captures a close-range sound-origin point, current CL and
Charisma-based DC, spending a standard action even on defensive Concentration
failure. Successful source duration is one minute/CL; no component/focus/slot/ASF.
Separate vocalization records require ordinary physical vocal capability, known
language for speech, registered actual listeners and external hearing evidence.
Recorded deafness blocks listener entry. Per-listener qualifying interaction uses
Will against the frozen DC without SR; successful disbelief preserves hearing.
Projection-local source suppression and standard-action dismissal are exposed
in English forms. Prior utterances/listener outcomes survive source ending.
No ongoing caster-distance cutoff or blanket mind-affecting immunity is invented.
Remaining: activation-injury integration, 13th-level sharing, independent moving
origins, point-targeted/area dispel, audibility/3D propagation, communicated +4
disbelief warnings, automatic proof and further evidence/recheck rules. Ordinary
speech action timing and physical vocal production remain externally adjudicated.
Sources: PHB II printed p.13;
[SRD Ventriloquism](https://www.d20srd.org/srd/spells/ventriloquism.htm).
No tests, compilation checks or audits were run.

Unverified implementation continuation — source-qualified Frightful Presence:
a native external-NPC event entry and English form now distinguish actual
Frightful Presence from ordinary fear spells. Registered source creature type
controls Dragon Shaman 4+ Draconic Resolve: only a dragon's presence receives
that class immunity with compatible totem standing. Standard dragon-versus-dragon,
mind-affecting immunity, Paladin fear immunity and recorded recipient fear/mental
eligibility are also observed. Immune recipients require no Will roll.
Otherwise the common native fear-save path applies recipient defenses/morale;
a successful save records 24-hour protection keyed by source and recipient.
Failure applies the supplied source-specific shaken/frightened/panicked duration.
One trigger identity cannot change origin or resolve a recipient twice; another
origin does not inherit successful-save immunity. Existing fear rejects this path
pending source-aware stacking instead of inventing escalation or duplicate effects.
The NPC trigger/action, true-dragon age/HD eligibility, awareness, radius/DC and
rolled duration require explicit externally sourced confirmation. Initial range
and plane are checked; this entry spends no self action or NPC resource again.
True-dragon formula/trigger automation, special monster exceptions, fear stacking,
simultaneous death/movement and fear ending from new immunity remain open.
Sources: PHB II printed pp.13–14; [SRD True Dragons](https://www.d20srd.org/srd/monsters/dragonTrue.htm)
and [SRD Frightful Presence](https://www.d20srd.org/srd/specialAbilities.htm#frightfulPresence).
No tests, compilation checks or audits were run.

Unverified implementation continuation — Draconic Resolve and totem energy immunity:
native current-standing queries and snapshot body-immunity output now expose
sleep/paralysis immunity at Dragon Shaman 4+. Recognized Sleep/Deep Slumber and
Hold spell names, plus native Ghoul Touch impact, consult Draconic Resolve rather
than relying on an absent compatibility grant. The Ghoul paralysis application
also has its own native guard. No general mind-affecting/fear immunity is granted.
At class level 9+, compatible totem energy is added to shared encounter energy
immunity without deleting independent immunity sources or stacking duplicate
entries. The overlay is dynamic: a totem/standing change does not permanently
write class immunity into manually recorded base protections. Energy attacks
using shared mitigation, including Energy Shield retaliation, observe it.
Both features are Ex; supernatural-use prevention does not reclassify/suppress
them. Full sleep spell effect/profile support, unnamed/new paralysis or sleep
sources, all direct condition mutations, source-specific dragon frightful presence
and arbitrary external energy consumers remain open. The recognized spell path
prevents the effect through the existing defense result; it does not certify
every defense/provocation roll order. Sources: PHB II printed pp.13–14, Draconic
Resolve and Energy Immunity; source-backed native level-4/9 feature records.
No tests, compilation checks or audits were run.

Unverified implementation continuation — native natural armor and source filtering:
Dragon Shaman's +1/+2/+3 natural-armor improvement at class levels 7/12/17 now
enters the shared AC pipeline as an improvement to existing natural armor. It
requires current compatible totem standing and preserves unrelated natural armor
and enhancement sources. Known compatibility natural-armor ability sources have
their AC modifiers suppressed in favor of this native calculation, avoiding a
second class bonus while retaining descriptive identity and unrelated actions.
The class-source availability filter now covers known Dragon Shaman ability-key
families in identity seeding, queued execution and direct/type grant closure,
alongside the existing Druid source rules. Loss of standing retracts these known
class abilities without blanket removal of class chassis or similarly named
independent racial/feat sources. Covered names include aura, adaptation, resolve,
natural armor, energy immunity, vitality, commune, wings, class Skill Focus and
breath-weapon families under the recognized class prefixes.
Unrecognized aliases, inline root-class effects, passive immunity consumers,
temporary effective-level interactions and full class-choice diagnostic behavior
remain open. This is native integration, not verified complete ex-class coverage.
Sources: PHB II printed pp.13–14,18; source-backed native Natural Armor values.
No tests, compilation checks or audits were run.

Unverified implementation continuation — Dragon Shaman current-standing consumers:
a shared native power guard now rejects new Dragon Shaman use without a current
alignment-compatible selected totem. It is applied to Breath Weapon, generic
class-feature execution, selected Touch of Vitality, Commune initiation and the
public winged-flight query before spending actions or class resources.
Shared native feature-value derivation omits Dragon Shaman ability rows while
this condition fails, so numeric allowance/ability consumers cannot treat the
class's retained level as sufficient standing. The movement snapshot skips the
lost class-wing contribution while retaining independent flight sources.
This does not erase levels, HD, BAB, base saves or equipment proficiency data,
refund expended vitality/recharge, or retroactively dispel already cast Sp effects.
Existing spell-like effect continuation remains governed by its own duration and
source-ending rules. Remaining: historical ex-class status, complete passive/import
ability retraction, class-choice diagnostics that currently block full snapshots,
alignment-return adjudication and acquisition-history transitions. This guard and
feature filtering do not certify those broader requirements complete.
Source: PHB II printed p.18, Ex-Dragon Shamans; pp.13–14 class features. No tests,
compilation checks or audits were run.

Unverified implementation continuation — ordinary editor totem-change guard:
the persisted character editor now keeps the loaded character as the transition
baseline and invokes a shared engine guard after both structured choice fields
and raw `choice:` overrides have been applied. An established Dragon Shaman totem
cannot be replaced or removed through this route; initial unassigned choice is
still possible. The editor displays an established totem with its saved hidden
value and points to the mentor ritual instead of offering a replacement dropdown.
The backend guard remains authoritative if a submitted form is edited manually.
Comparison ignores case/outer whitespace, and ritual completion uses the same
logical old-totem comparison so harmless normalization cannot invalidate a week
of recorded expenditure. Alignment/name/other choice edits are not rejected by
this particular guard. Ritual completion remains its separate authorized
transaction. Read-only recalculation/export overrides, acquisition-history edits,
imports and direct engine callers outside the editor remain separate boundaries;
this is not a claim every possible choice mutation is guarded. Source: PHB II
printed p.18, Ex-Dragon Shamans totem-change process. No tests, compilation checks
or audits were run.

Unverified implementation continuation — week-long totem-change ritual:
PHB II printed p.18's Ex-Dragon Shamans text now has native persisted ritual
history and English start/day/end/complete forms. A separate registered willing,
conscious mentor must be a higher-level Dragon Shaman with Touch of Vitality,
follow the new supported totem, and have an explicit qualification source.
Recorded HD cannot contradict the asserted class level. The new totem must suit
the student's current alignment; the old totem remains until completion.
Seven distinct completed all-daily-vitality expenditure events must be recorded
one in each successive ritual day. Missing days require explicit termination and
restart; history/costs are not erased or refunded. Completion requires a full
elapsed week and rechecks receipt chronology, distinct identities, unchanged old
totem and current new-totem eligibility. New class Skill Focus choices cover every
acquired 2/8/16 reward and pass the existing native skill/fallback/duplicate rules
in the same atomic character update. Old Ex sharing ends; previously cast Sp
effects retain their own source durations rather than being refreshed for free.
This records externally completed mentor expenditure, not an independently tracked
mentor resource pool or extra native HP healing. Mentor class/totem/standing facts,
payment range/delivery and daily resource provenance require external evidence.
Historical build frames, automatic alignment-loss history, direct generic choice
edits bypassing this ritual, mentor changes mid-week and full class-power retraction
remain open. Source: [PHB II original PDF](https://dtdnd.neocities.org/books/player/PlayersHandbookII.pdf),
printed p.18, Ex-Dragon Shamans; p.13 Skill Focus. No tests, compilation checks
or audits were run.

Unverified implementation continuation — underwater adaptation exposure:
the environmental form now explicitly identifies actual underwater breath
holding, separately from temperature and generic suffocation-damage checks.
Native self/shared Ex underwater-breathing capability avoids that recipient's
water breath-holding check and drowning from inability to breathe water. It does
not heal existing drowning injury, grant a swim speed, or prevent pressure/cold
hazards; smoke, vacuum, sand and other air-denial are not classified as water.
Unprotected self delegates to its current Constitution/Endurance ability check.
Unprotected living external actors use recorded modified Constitution, negative
levels, sickened/fear penalties and explicitly sourced Endurance, with no automatic
natural-1/20 saving-throw result. Already-included-in-save Endurance treatment is
rejected for this Constitution-score-derived check. The same known fear stages
now apply to self environmental ability checks, rather than only panic.
UI rejects routing underwater breath holding through the generic Fortitude-based
suffocation-damage option. Breath reserve, action-based depletion, actual exposure
round identities, increasing DCs and unconscious/dying/death drowning stages are
still separate implementation boundaries, not silently inferred from a successful
check. Underwater spell/ability-use consumers and other breathing sources remain
open. Sources: PHB II printed p.13; [SRD Drowning](https://www.d20srd.org/srd/environment.htm#drowning)
and SRD Endurance. No tests, compilation checks or audits were run.

Unverified implementation continuation — shared Endure Elements exposure:
the ambient-temperature form now selects a registered recipient. Self delegates
to its existing derived-character path. An ally uses its own shared adaptation
delivery, successful defense outcome, expiry, dispel ending and local suppression;
it cannot borrow the shaman's self protection. Applicable -50 through 140 F
protection avoids a save and protects recipient/equipment without healing damage.
Unprotected living recipients use their recorded Fortitude plus common native
condition/negative-level/morale adjustments and the actual supplied DC/d20.
External Endurance treatment must explicitly identify absent/already included/
additional +4 and an adjudication source. Neither the shaman's feat nor a second
copy of an already included bonus is inferred. Other body types reject ordinary
living-exposure inference pending body-specific hazard rules.
English forms expose recipient, source and bonus treatment. This still resolves
exposure/check outcomes only; actual hazard damage/fatigue/time, non-adaptation
spell sources and complete ally statistics/provenance remain open. Sources:
PHB II p.13; [SRD Endure Elements](https://www.d20srd.org/srd/spells/endureElements.htm)
and [SRD Endurance](https://www.d20srd.org/srd/feats.htm#endurance).
No tests, compilation checks or audits were run.

Unverified implementation continuation — recipient-local adaptation suppression:
persisted per-recipient sets now identify independent externally adjudicated
magic-suppression sources. Recording/removing one exact source leaves other
sources and recipients intact; empty/unknown removal is rejected. The older
boolean now represents only additional self suppression, not a global switch
for every shared delivery. New self activation observes both the boolean and
source set; ally capability queries observe the ally's own set.
Thus suppression of self does not itself end or suppress an ally outside that
source, and ally suppression does not remove self's climb/temperature effects.
Original duration continues; dispelled, expired or rescinded deliveries do not
revive when suppression clears. Ex adaptations remain outside this magic gate.
English forms expose recipient/source-specific changes and current source sets.
This remains explicit environmental adjudication: antimagic area geometry,
automatic movement into/out of areas, overlaps with other spell systems and
source-specific line/center suppression rules are not globally implemented.
Sources: PHB II printed p.13 and
[SRD Antimagic Field](https://www.d20srd.org/srd/spells/antimagicField.htm).
No tests, compilation checks or audits were run.

Unverified implementation continuation — adaptation targeted-dispel candidates:
targeted Dispel Magic/Greater Dispel now include ongoing native adaptation
deliveries, in addition to the existing generic condition/invocation candidates.
Candidates use the captured original CL; pending/negated/resisted ally deliveries,
expired sources and rescinded/ended sources are excluded. Magic suppression does
not erase an ongoing candidate or extend its timer. Existing dispel limits,
DC 11 + source CL, nonautomatic natural 1/20 and original-caster automatic success
remain in the common resolver. English dispel forms now expose adaptation rolls.
Common recipient-source termination explicitly ends that adaptation delivery.
Ending an ally copy leaves self and sibling copies intact; ending the root self
effect also ends its linked shares under the adaptation's original-effect limit.
The same source-ending hook prevents stale native climb/temperature queries from
surviving a successful targeted dispel. No action or activation resource is refunded.
Area dispel, source-local suppression, unrelated effect theft eligibility and
complete simultaneous ordering remain open. Earlier records that only observed
CastEffect::ended did not themselves make these effects dispel candidates; this
continuation supplies that missing integration. Sources: PHB II printed p.13;
SRD Dispel Magic and the two adapted spells. No tests, compilation checks or
audits were run.

Unverified implementation continuation — brass/copper sharing at activation:
the existing self-only activation API now delegates to a sharing-capable native
transaction. At level 13+, selected registered living allies must initially be
within 30 ft on the same plane. Sharing is declared at activation and spends
the same turn's swift action in addition to the standard activation, including
an executed Concentration failure. No additional spell slots or components occur.
On success each ally receives its own bound spell-like delivery with frozen
CL/DC/expiry and parent-source identity. Will-negates harmless/SR rules are
explicitly recorded for the two spells. Shared capability remains inactive until
native target defense resolution records a full effect; resistance, negation,
immunity or an unresolved defense does not grant the benefit. The original
self-only bound target remains unchanged and arbitrary later targets are rejected.
Recipient-specific queries now expose shared Endure Elements temperature
protection and Spider Climb speed. Parent expiry/ending and recipient dispel end
the relevant source; no invented ongoing 30-ft cutoff applies after selection.
Free rescission ends passive sharing and all linked Sp recipient copies while
preserving self effects and prior costs. English activation/rescission forms are
connected to these transactions and ordinary target defense forms handle deliveries.
Remaining: independent ally skill/movement/environment consumers, complete source-
localized suppression, simultaneous event ordering, self immunity adjudication,
blue/silver adaptations and broader spell-disruption coverage. This does not claim
complete sharing/defense verification. Sources: PHB II printed p.13; SRD Spider
Climb and Endure Elements linked below. No tests, compilation checks or audits ran.

Unverified implementation continuation — Spider Climb traversal action:
a shared native wall/ceiling traversal operation now supports active copper
adaptation and CAr Warlock Spiderwalk. It requires both hands free, a capable
actor, resolved movement interruptions/opportunities, an actual open own turn,
and a positive distance within the source's current climb speed (at most 20 ft).
Running is rejected. Confusion behaviors requiring dedicated routes cannot use
this untargeted shortcut. Successful traversal consumes one shared move action
and persists source/surface/distance/time/own-turn progress without a Climb roll.
The English form exposes the source, surface and resolved route prerequisites.
It grants no special climbing attack penalty or loss of Dexterity, consistent
with Spider Climb. Position/elevation updates remain separate because the scene
does not have an integrated vertical-route model; this operation does not claim
to move a 3D actor. Web-specific freedom for Spiderwalk, interruptions occurring
mid-route, suppression/expiry on an unsupported surface, ordinary spell sources,
and complete climbing combat posture remain open. Sources: PHB II p.13; CAr
Spiderwalk; [SRD Spider Climb](https://www.d20srd.org/srd/spells/spiderClimb.htm).
No tests, compilation checks or audits were run.

Unverified implementation continuation — Endure Elements exposure consumer:
the environmental form now accepts an explicitly identified ambient Fahrenheit
temperature for ordinary heat/cold exposure. Its native resolver checks the
active, unexpired, undispelled and unsuppressed adaptation source before asking
for a Fortitude roll. Within -50 through 140 F, Endure Elements records protection
of self/equipment and no ambient heat/cold harm, without inventing a rolled save,
spending another action or healing prior damage. Outside that range, or without
an applicable source, the ordinary current Fortitude/Endurance check is used.
Temperature input is rejected for swimming, running, starvation, suffocation and
other non-temperature checks; it does not alter energy-attack mitigation.
This consumer records exposure/check outcomes only, like the existing form:
hazard damage/fatigue and elapsed time remain separate. Non-adaptation Endure
Elements sources, shared ally recipients and full temperature-severity progression
remain open; context-free legacy checks cannot infer an unspecified temperature.
Sources: PHB II printed p.13 and
[SRD Endure Elements](https://www.d20srd.org/srd/spells/endureElements.htm).
No tests, compilation checks or audits were run.

Unverified implementation continuation — brass/copper adaptation activation:
native at-will Endure Elements and Spider Climb activation now enforce current
compatible adaptation, self-only targeting, concentration capability, shared
standard-action expenditure, and explicit ordinary-provocation resolution or
defensive Concentration. Current positive incoming injuries can each supply a
separate Concentration check; their damage is not applied twice. Failed executed
Concentration consumes the action, but no spell slots/components/focus/XP/ASF.
Captured CL uses Dragon Shaman level with current Hamper Magic CL reduction;
DC uses equivalent spell level and Charisma. Successful spell-like events bind
self, identify Dragon Shaman as source class and use independent duration records:
24 hours for Endure Elements and 10 minutes/CL for Spider Climb. Generic casting
dispel-ending and explicit magic suppression are observed by source queries;
suppression neither extends duration nor removes continuous Ex adaptations.
Spider Climb grants self climb speed 20 (maximum with other sources), +8 racial
Climb through shared stacking, and existing climb-speed take-10 behavior.
Endure Elements exposes only -50 through 140 Fahrenheit ambient protection,
not fire/cold damage immunity or protection against air/smoke hazards.
English forms expose activation, interruption checks and source suppression.
Remaining: environmental hazard consumers, hands-free/path/run restrictions for
actual Spider Climb traversal, ally sharing during Sp activation, blue illusion
effects, silver action timing, general source stacking/dispel transaction coverage
and suppression attribution. Spell-like casting records alone do not prove those
consumers complete. Sources: PHB II printed p.13;
[SRD Spider Climb](https://www.d20srd.org/srd/spells/spiderClimb.htm),
[SRD Endure Elements](https://www.d20srd.org/srd/spells/endureElements.htm).
No tests, compilation checks or audits were run.

Unverified implementation continuation — original-text adaptation sharing:
the original PHB II printed page 13 was read as text and visually inspected.
It explicitly identifies red Treasure Seeker and white Icewalker as continuous Ex
abilities, and includes a previously omitted level-13 sharing paragraph. The native
source summary now records swift sharing to any/all allies initially within 30 ft,
selection at activation for Sp adaptations, and ending at free-action rescission
or the original limited-duration effect's expiry, whichever occurs first.
Native typed persistent recipient records and English forms now share/rescind the
continuous Ex adaptations. Initial recipients must be registered allies within
30 ft on the same plane. Replacing a recipient set records free rescission of the
old set plus swift sharing of the new one. Recipient capability queries preserve
the chosen set without inventing an ongoing-distance cutoff or treating Ex as Su.
Shared red bonuses still require independent ally skill-total consumers; shared
water/ice capabilities require environmental consumers. Sp sharing and adaptation
activation/effects remain pending. The consulted SRD pages disagree on general
Sp activation timing (same as mimicked spell versus standard unless noted), so
silver Feather Fall's exact action path remains an explicit source boundary.
Source: [PHB II original PDF](https://dtdnd.neocities.org/books/player/PlayersHandbookII.pdf),
printed p.13; [SRD Special Abilities](https://www.d20srd.org/srd/specialAbilities.htm#spellLikeAbilities)
and [SRD Actions in Combat](https://www.d20srd.org/srd/combat/actionsInCombat.htm).
No tests, compilation checks or audits were run.

Unverified implementation continuation — current-totem Draconic Adaptation:
an independent native adaptation enum and current-totem query now cover all ten
totems at Dragon Shaman 3+, gated by compatible selected totem/alignment rather
than an active aura. Red contributes +5 competence to Appraise and Search through
the shared typed bonus pipeline, so it competes with other competence bonuses
and retains ordinary trained-only availability. Black/bronze/gold/green expose
underwater-breathing capability, and white exposes ice-walking capability without
inventing general suffocation, difficult-terrain or Balance immunity.
Blue Ventriloquism, brass self-only Endure Elements, copper self-only Spider Climb
and silver self-only Feather Fall are explicitly identified as spell-like options;
this identity record does not itself cast or apply their spells. Their native
activation/actions, defenses and effects remain pending, including use of actual
Dragon Shaman caster level and Charisma-based save DC where applicable.
Water/ice environmental consumers, underwater spell/ability restrictions, source
suppression and historical totem changes are also open. The grouped source record
now states partial execution and names these boundaries rather than describing
the entire adaptation row as unimplemented. Source: PHB II printed p.13,
Draconic Adaptation; existing source-backed native class records. No tests,
compilation checks or audits were run.

Unverified implementation continuation — Skill Focus source retraction and order:
shared effect derivation now removes Dragon Shaman's native Skill Focus source
from its working draft when the selected totem is absent or alignment-incompatible,
before identity seeding, choice binding and prerequisite closure. Persisted rewards
are retained for recovery/retraining history. General and Scout acquisitions are
preserved independently; losing this class source does not erase another source's
feat. Snapshot bonuses already use the same totem-compatibility condition.
The current-configuration acquisition API now requires earlier 2/8/16 reward slots
to be resolved first, preventing a later native reward from establishing eligibility
for a subsequently backfilled earlier slot. Chronology of general/other-class
feats, imports and ritual-based totem remapping still require history integration.
The low-level identity-only ability matcher does not itself adjudicate class
standing; consumers requiring availability must use the derived effects result.
Source: PHB II printed pp.12–13, totem alignment and Skill Focus rewards. No tests,
compilation checks or audits were run.

Unverified implementation continuation — Dragon Shaman Skill Focus rewards:
independent persisted level-2/8/16 slots and English acquisition forms now select
catalog skills without spending ordinary feat capacity. Selection requires a
compatible totem, an acquired unused reward, and explicit acquisition confirmation;
build-history acquisition remains rejected pending historical integration.
The current totem's three skills are required until all three have Skill Focus;
then another Dragon Shaman class skill is allowed using a class-isolated skill
query. Existing native Dragon Shaman, Scout and resolved general Skill Focus
bindings are considered, and a duplicate skill is rejected. An active but wholly
unbound existing Skill Focus cannot silently be guessed.
The shared snapshot pipeline applies +3 to each bound skill with a compatible
totem, preserving trained-only availability. Feat identity and native skill
bindings are exposed to the effects engine; compatibility CHOOSE/modifier
execution is suppressed for native-only bindings to avoid a second bonus.
Remaining boundaries include chronology across separately backfilled slots,
totem-change ritual remapping of these rewards, imported mixed-source duplicates,
aliases in general targeted bindings, exotic class-skill variants and complete
ex-class retraction of feat identity used by prerequisites. This is partial
implementation, not completed source/consumer coverage. Source: PHB II printed
p.13, Skill Focus; source-backed native class records. No tests, compilation
checks or audits were run.

Unverified implementation continuation — pre-expiry and recovery aura ordering:
the shared encounter-time transition now refreshes Draconic Aura before advancing
the clock and removing expired conditions. Consequently an aura recorded while
the source is unconscious/asleep cannot survive merely because the same update
expires that condition before the normal post-update refresh. Natural daily
ability-damage recovery, negative-level save resolution, and Touch of Vitality's
condition-removal transaction likewise observe source consciousness before their
recovery/removal mutations. These paths preserve the need for a new swift
activation after recovery; already captured Energy Shield contacts are retained.
This is lifecycle integration, not broader condition-removal coverage or a claim
that arbitrary imported event histories can be reconstructed. Sources: PHB II
printed pp.12–13, Draconic Aura; existing source-backed recovery rules. No tests,
compilation checks or audits were run.

Unverified implementation continuation — Draconic Aura end-before-recovery:
the aura source-consciousness query now also checks sleeping/asleep conditions,
negative current HP and derived nonlethal unconsciousness, in addition to raw
death/unconscious actor flags. Shared HP healing observes that old state before
recovery can remove its cause, permanently ending the old aura. Explicit HP
updates refresh both before and after mutation; scene-actor replacement refreshes
before overwriting old consciousness and through its existing post-update path.
Recorded ability-damage restoration, negative-level restoration, timed-level
unconsciousness recovery and Fiendish Resilience's direct nonlethal recovery also
end stale auras before recovery. Waking or healing does not itself reactivate
an aura or pay a swift action. New activation still requires a conscious source.
Native damage already reaches common aura refresh; captured Energy Shield hits
remain independent of this active aura's later ending. Arbitrary imports and
condition-removal paths outside these recovery helpers still need lifecycle
integration. Other incapacity is not reclassified as unconsciousness.
Source: PHB II printed pp.12–13, Draconic Aura ending on unconsciousness/death.
No tests, compilation checks or audits were run.

Unverified implementation continuation — Energy Shield contact retaliation:
new incoming melee-hit records capture the eligible recipient's Energy Shield
damage and totem energy at contact, before physical damage can incapacitate the
shaman or subsequent events can switch the aura. Ranged hits capture no shield.
The English hit form resolves a noncancelled, damage-resolved event once using
an explicit natural/nonreach-melee/reach-melee contact classification. Natural
and nonreach melee weapons trigger twice the captured aura bonus; reach melee
weapons close the contact without damage. Zero physical damage from DR does not
erase a successful hit's contact. No new action, attack roll, save or SR applies.
Retaliation uses shared energy immunity/resistance, including resistance theft,
and shared HP/concentration/death handling; weapon DR does not reduce it.
Per-hit resolution survives reloads and prevents repeating retaliation. Older
events without a captured shield are not retroactively assigned one.
Remaining boundaries: direct native attack channels outside incoming-hit records,
external aura sources, automatic event ordering, protected source attribution
through teleport/time gaps, and independently derived weapon contact metadata.
Attacker protections are currently read at retaliation resolution; a complete
simultaneous event model must capture/reconcile intervening defense changes.
Sources: PHB II printed pp.12–13, Draconic Aura/Energy Shield, and the source-backed
native class records. No tests, compilation checks or audits were run.

Unverified implementation continuation — Resistance, Toughness and self Vigor:
Draconic Resistance now overlays shared encounter protections for any eligible
self/allied recipient, using the selected totem's energy and the maximum of
existing resistance and five times the aura bonus. Toughness contributes a
separate DR aura-bonus/magic candidate to shared physical mitigation; it does
not arithmetically stack existing DR or change weapon traits.
Self Vigor now has an English actual-turn-start operation, a persisted per-turn
marker and before-action guards. It checks current HP at or below half normal
maximum before granting its fast-healing rate. Eligible nonlethal wounds heal
first, and remaining nonlethal wounds prevent bypassing them for lethal healing.
Lethal eligibility is supplied explicitly to exclude starvation/thirst/suffocation;
shared healing handles HP recovery without regrowth or resource refunds.
Neither elapsed seconds nor duplicate turn submissions generate extra healing.
Other recipients' Vigor turns require independent actor turn ledgers; only self
is exposed by this operation. Competing fast-healing sources, source eligibility
capture before other start-of-turn effects, Energy Shield retaliation, and full
external aura-source attribution remain open. Resistance theft interactions
outside shared encounter protection queries also need separate integration.
Sources: PHB II printed pp.12–13 (Draconic Aura), source-backed native class
records, and [SRD Fast Healing](https://www.d20srd.org/srd/specialAbilities.htm#fastHealing).
No tests, compilation checks or audits were run.

Unverified implementation continuation — native Draconic Aura lifecycle:
independent typed known-aura choices and one active-aura state now support all
seven PHB II options. Acquisition capacity is three at level 1, then one each at
3/5/7/9; duplicate choices and replacement of already acquired choices are not
silently accepted. Historical build-history acquisition remains unsupported.
English forms support learning, swift activation/switching and own-turn free
dismissal. Activation requires an alignment-compatible selected totem and passes
the Hamper Magic supernatural-use guard before spending the swift action.
The dynamic recipient query checks allies/self, 30 feet, line of effect, plane,
known choice and compatible totem; bonus progresses +1/+2/+3/+4/+5 at 1/5/10/15/20.
Common event refresh ends the aura on death or recorded/derived unconsciousness.
Other incapacity does not automatically erase an established aura.
Power now enters native self melee flat damage with ordinary critical scaling;
Presence enters Bluff/Diplomacy/Intimidate; Senses enters Listen/Spot/initiative.
Skill rank/training rules remain in the shared bonus pipeline. External allies
can query the same source bonus but their complete independent derived totals
are not implemented here. Energy Shield retaliation, Resistance protection,
Toughness DR and Vigor fast-healing consumers remain pending, as do multiple
external aura sources and imported/historical choice validation. UI explicitly
states this effect coverage; selection is not a claim all seven effects execute.
Source: PHB II printed pp.12–13 and source-backed native class records in
`data/rules/phb2-classes.rules.json`. No tests, compilation checks or audits ran.

Unverified implementation continuation — Dragon Shaman and Monk supernatural use:
Hamper Magic's failed-save use restriction now gates Dragon Shaman Breath Weapon
before recharge/action expenditure and the shared selected Touch of Vitality
entry before healing/cure resource expenditure. PHB II identifies both as Su;
Commune with Dragon Spirit (Sp) and Draconic Wings (Ex) are not misclassified.
Draconic Aura selection/effects still need their native lifecycle and consumers.
Monk Empty Body initiation and the shared Abundant Step commit now reject a new
use while hampered; teleport passengers cannot bypass this guard. Quivering Palm
declaration and the later free-action killing attempt also reject new use.
If a previously declared palm reaches its attack while hampered, ordinary damage
continues but no vibration is established; previously paid weekly use is retained.
Existing vibration records are not deleted merely because their owner is hampered.
The killing attempt becomes available after expiry if its own deadline survives.
Passive Diamond Body/Ki Strike and ongoing effects still need separate treatment;
the new guards do not claim complete Su coverage or implement general antimagic.
Sources: PHB II printed pp.13–14, the source-backed class records in
`data/rules/phb2-classes.rules.json`, and
[SRD Monk](https://www.d20srd.org/srd/classes/monk.htm), whose Abundant Step,
Quivering Palm and Empty Body headings explicitly specify Su.
No tests, compilation checks or audits were run.

Unverified implementation continuation — Hamper Magic supernatural-use enforcement:
a shared active-duration guard now rejects new supernatural uses before action
or daily-resource expenditure. Native Wild Shape entry and voluntary return,
Paladin Smite Evil declaration and attack resolution, shared turning/rebuking,
Lay on Hands, Touch of Vitality, Wholeness of Body, Ninja Ki Dodge, Ghost Step
and Ghost Strike activation now use the guard. Forced/expired shape return and
already established effects are not dispelled by this use-prevention rule.
Spellthief spell, energy, SR, SLA and spell-effect theft declaration/transfer
paths, Absorb Spell, and improved absorption's immediate reuse also reject
new use while the failed-save Hamper effect remains active. External antimagic
flags remain independent and cannot clear the Hamper record. Ex/Sp abilities
are not globally classified as Su, and article-unclassified Dragon substitutions
are not assigned a fabricated classification.
Ongoing/passive Su effects and other native ability entry points remain open;
this is not complete supernatural-ability coverage. Sources: Dragon 353,
"Spellthief Substitutions", printed page 85; CAd Spellthief/Ninja entries;
[SRD Druid](https://www.d20srd.org/srd/classes/druid.htm),
[SRD Paladin](https://www.d20srd.org/srd/classes/paladin.htm),
[SRD Cleric](https://www.d20srd.org/srd/classes/cleric).
No tests, compilation checks or audits were run.

Unverified implementation continuation — Hamper Magic attack and caster-level paths:
native typed declaration/effect records and English selection/attack forms now
support the Dragon 353 level-3 substitution. Selection explicitly replaces
Steal Energy Resistance and Steal Spell-Like Ability; both willing and hostile
transfer paths reject the replacement, and their queued declarations are cleared.
Historical build-history selection remains unsupported by this configuration API.
The next native weapon attack consumes the Hamper declaration. A qualifying
Sneak Attack hit gives up the requested distinct dice after other substitutions;
Sudden Strike alone does not qualify. Spell/SLA CL drops by floor(Spellthief/3)
for Spellthief-level rounds, independently of the Will save. The separate save
uses DC 10 + Charisma modifier + floor(Spellthief/2), with natural 1/20 handling,
and records supernatural-use prevention on failure. Existing overlapping effects
are rejected pending external adjudication rather than assigned invented stacking.
Shared ordinary casting preview and external spell attempts apply the reduction
before expenditure; CL reduced to zero blocks the attempt. External attempts
capture reduced CL while preserving their original source ledger and existing
spell effects. External SLA expenditure also checks CL and reports its effective
value. A public supernatural-block query is available, but individual Su actions
still require integration; the stored flag alone is not complete enforcement.
Article-silent SR/type interactions require an explicit external adjudication.
Other attack channels, imported declarations, ongoing/aura Su behavior, stolen
spell/SLA caster-level attribution and full per-ability enforcement remain open.
Source: Dragon 353, Owen K. C. Stephens, "Spellthief Substitutions", printed
page 85, original scan linked below. No tests, compilation checks or audits ran.

Unverified implementation continuation — Spellskill selection and forms:
the character configuration API now accepts Spellskill only at Spellthief 4+
with an explicit declaration that native casting was replaced at acquisition
of class level 4. Duplicate selection and Trickster conflicts are rejected.
Build-history characters are rejected by this configuration shortcut; historical
choice integration is still required rather than silently changing earlier frames.
The English form exposes selection, eligible skill pairs, usage, captured bonus,
remaining duration and an external activation/action adjudication source.
Own Spellthief spell acquisition and conversion of stolen energy into a native
known spell explicitly reject Spellskill. Casting the stolen spell itself keeps
its independent implementation and original spell parameters.
Existing stored native spell choices are historical data, not a casting grant;
selection does not erase them or refund previous expenditure. Native casting
track derivation remains disabled by the replacement. Remaining boundaries:
historical acquisition, general imported-choice validation, and complete coverage
of external/indirect casting grants. Article-silent activation action and ability
classification remain external adjudications. Source: Dragon 353, Owen K. C.
Stephens, "Spellthief Substitutions", printed page 85, original scan linked below.
No tests, compilation checks or audits were run.

Unverified implementation continuation — Spellskill runtime and casting replacement:
native typed skill pairs now encode their exact 4/8/11/14 acquisition thresholds.
An externally adjudicated activation records a source, consumes one of
floor(Spellthief level/2) daily uses, replaces the previous pair, captures an
enhancement bonus of floor(level/3), and expires after Spellthief-level minutes.
The shared typed bonus pipeline applies the effect to snapshots and skill checks,
competing with other enhancement bonuses while retaining trained-only limits.
Selected Spellskill removes the ordinary Spellthief casting track from shared
casting derivation and prestige-advancement candidates; stolen-spell casting
retains its separate path. Existing spent slots are not refunded.
Selection UI, acquisition-history validation, imported conflicting selections,
other casting consumers outside this shared derivation, suppression classification
and action adjudication remain implementation boundaries. No activation action
or Ex/Su/Sp type is invented from the article's silence. The recording operation
requires explicit external activation evidence and does not spend a guessed action.
Source: [Dragon 353 original scan](https://archive.org/details/DragonMagazine260_201801/DragonMagazine353/),
"Spellthief Substitutions", printed page 85. No tests, compilation checks or audits
were run; this is an implementation record, not a verification claim.

Unverified implementation continuation — Dragon substitution provenance and conflicts:
all five independently modeled substitution records now identify issue 353,
the article "Spellthief Substitutions", author Owen K. C. Stephens, printed
page locators and the original scan URL. Native typed replacement-conflict
metadata records Trickster versus Spellskill (native casting) and Trickster
versus Cursed Blow (the surrendered Sneak Attack increase), symmetrically.
This metadata does not grant an option or imply that its runtime is complete.
The original Cursed Blow save-result and duration contradictions remain visible;
the forum discussion is not treated as an authoritative published correction.
Source: [Dragon 353 original scan](https://archive.org/details/DragonMagazine260_201801/DragonMagazine353/),
printed pages 84–85. No tests, compilation checks or audits were run.

Unverified implementation continuation — shared Restoration negative-level component:
a shared native recovery helper now removes both negative levels waiting for
their 24-hour save and timed negative levels from the selected recipient. It
restores their actual five-HP current/maximum penalties and ends the corresponding
roll/capacity penalties without refunding already expended spells. The existing
externally completed Restoration entry now uses this complete negative-level
component, retaining its old API/form operation identifier for compatibility.
It still requires a completed source event and does not cast a free spell.
This helper is groundwork for Spelleater's full Restoration option; that option
is not enabled until the other components are integrated. Permanent experience
level history, ability damage/drain, magical ability reductions and fatigue cures
remain separate missing Restoration components. Source:
[SRD Restoration](https://www.d20srd.org/srd/spells/restoration.htm).
The full endpoint timed out, while the primary SRD search excerpt confirmed
negative-level recovery; later-edition permanent-negative-level rules were not used.
No tests, compilation checks or audits were run for this continuation.

Unverified implementation continuation — Spelleater level-12 poison/disease remedies:
Spelleater now shares one atomic energy/action spender across HP healing and
advanced remedies. At actual Spellthief 12, an unexpired stolen spell of level
5 or higher can instead neutralize current self poison or remove self diseases.
SLA energy remains supported for ordinary healing only, following the advanced
paragraph's explicit stolen-spell wording. Poison resolution closes both pending
stages without deleting exposure indices or healing past damage; disease cure
preserves registered special cure restrictions. Neither option also grants HP
healing, changes another actor, refunds original-owner uses or refreshes slots.
English controls expose only eligible stored spells. Full Restoration, parasite
models outside DiseaseCase, native-venom suppression, ability-type/component/SR
classification and broader special cure transactions remain incomplete. Source:
[Dragon 353 original scan](https://archive.org/details/DragonMagazine260_201801/DragonMagazine353/),
printed p.85, plus the existing native poison/disease cure consumers.
No tests, compilation checks or audits were run for this continuation.

Unverified implementation continuation — Spelleater baseline healing:
a native persisted substitution set and explicit level-7 Spelleater configuration
operation now select this option independently. The native Absorb Spell path,
improved immediate reuse and absorption form are disabled; existing stored
energy is not erased. New English controls consume one unexpired stored spell
or stolen SLA exactly once, spend the actual swift action, and heal twice its
spell level through the existing HP/nonlethal healing consumer. No owner-use
refund or additional owner expenditure, own slot, spell component or XP payment
is created. Invalid resources/action/health return without committing the clone.
Only Spelleater can be selected by this new configuration operation; other
Dragon definitions remain source-only. Level-12 restorative modes, historical
selection validation, imported passive display, ability-type/suppression rules
and body-specific classification adjustments remain incomplete. Source:
[Dragon 353 original scan](https://archive.org/details/DragonMagazine260_201801/DragonMagazine353/),
printed p.85. No ability classification was invented from the untyped article.
No tests, compilation checks or audits were run for this continuation.

Unverified implementation continuation — original Dragon 353 Spellthief source:
public archive metadata exposed the original image PDF and OCR. The complete
printed pp.84-85 were rendered and read, resolving the prior original-source
access blocker. A native enum and source-definition catalog now identify all
five optional substitutions separately, their selection levels, lost rules,
concise benefits and unresolved semantics. This catalog grants no ability and
is not a compatibility import of reference-project syntax. Cursed Blow's
successful-save penalty and duration example are preserved as unresolved;
Spellskill's unstated action/type are not invented. The baseline remains active
until actual variant selection and every relevant native consumer are wired.
Source: [Dragon 353 original scan](https://archive.org/details/DragonMagazine260_201801/DragonMagazine353/),
printed pp.84-85 (PDF pages 66-67).
No tests, compilation checks or audits were run for this continuation.

Unverified implementation continuation — Obscure Lore and native daze cure:
Bardic Knowledge now applies selected eligible Obscure Lore's +4 insight bonus.
A new explicit-insight query and English input allow another adjudicated insight
source, taking the greater value rather than stacking it with Obscure Lore. The
original API delegates with no external source; actual d20, history-rank synergy
and the restriction against identifying item powers remain unchanged. Lore from
other classes, unclassified bonuses, indirect feat grants and broader knowledge
check conditions remain incomplete. Source:
[Complete Adventurer](https://dtdnd.neocities.org/books/player/Complete%20Adventurer.pdf),
p.111, original scan previously extracted locally.
The existing Touch of Vitality dazed-condition option now also clears the native
timed daze ledger introduced for Devoted Inquisitor; it retains the existing
condition cost and removes no unrelated condition.
No tests, compilation checks or audits were run for this continuation.

Unverified implementation continuation — Natural Bond companion growth:
selected, currently eligible Natural Bond now adds up to three effective Druid
levels to native companion growth, capped so the added bonus cannot raise the
result above character level. The bonus is applied to the species-adjusted
level and is exposed separately in the native growth result. Bonus HD, natural
armor, Strength/Dexterity, tricks and special abilities consume that resulting
level. Actual source level and species eligibility are checked first: the feat
does not grant a companion to an otherwise ineligible character or unlock a
new alternative species by itself. Unavailable Druid levels remain excluded;
independent Ranger contribution is retained. Previously saved scene statistics
still require their explicit synchronization path; indirect feat grants,
non-core companion classes and epic progression remain incomplete. Source:
[Complete Adventurer](https://dtdnd.neocities.org/books/player/Complete%20Adventurer.pdf),
p.111, original scan previously extracted locally.
No tests, compilation checks or audits were run for this continuation.

Unverified implementation continuation — Lingering Song persistence:
Courage, Greatness and Heroics now record a per-performance hearing-loss
persistence duration: normally 30 seconds, or 60 with eligible selected Lingering
Song. Explicit hearing loss, voluntary stop and automatic incapacity/deafness/
plane-change refresh paths use that duration, without extending an already
established recipient deadline. Heroics still requires the initial full round
of hearing before any lingering benefit. Legacy serialized performances default
to 30 seconds. Fascinate, Competence, Countersong and Freedom receive no extension.
Feat eligibility is captured when the performance begins; changing acquisition
or prerequisites during an existing performance remains a boundary. Other
suppression/lifecycle gaps and indirect feat grants also remain incomplete.
Source: [Complete Adventurer](https://dtdnd.neocities.org/books/player/Complete%20Adventurer.pdf),
p.111, original scan extracted locally for this continuation.
No tests, compilation checks or audits were run for this continuation.

Unverified implementation continuation — repeatable Extra Music:
the shared native Bardic Music limit now adds four uses for each catalog-backed
Extra Music feat acquisition in the current materialized FEAT list. Repeated
acquisitions are counted separately rather than collapsed by the active-ability
set. Current compiled prerequisites are checked through the common matcher;
Devoted Performer's Paladin contribution remains independent. All existing
native song activation consumers use the same limit and the English feature
panel now displays its spent/total count. No song level, save DC, recipient count,
or daily spending is reset by gaining the feat. Indirect bonus grants without
an acquisition count, alternate sources of Bardic Music without actual Bard
levels and prerequisite data omitted by the catalog remain boundaries. Source:
[Complete Adventurer](https://dtdnd.neocities.org/books/player/Complete%20Adventurer.pdf),
p.109, original scan previously extracted locally.
No tests, compilation checks or audits were run for this continuation.

Unverified implementation continuation — class-pair feat prerequisites:
the shared class-pair feat matcher now re-evaluates every compiled prerequisite
against current effect state before granting native multiclass exceptions,
level stacking, AC replacement or activated riders. A false or unresolved
prerequisite does not count as permission. Known Paladin-prefixed ability IDs
are removed from that prerequisite-only context while Paladin standing is
unavailable, preventing those lost sources from satisfying an ability requirement.
Selected feats remain recorded rather than being erased; satisfying their
requirements again can restore use. This does not infer missing/uncompiled
requirements, resolve generic ability IDs without source provenance, recognize
all indirect feat grants, or fully incorporate encounter-only prerequisite
changes. Other classes' independently acquired sources are retained. Sources:
[SRD Feat Prerequisites](https://www.d20srd.org/srd/feats.htm#prerequisites),
[Complete Adventurer](https://dtdnd.neocities.org/books/player/Complete%20Adventurer.pdf),
pp.105-109, original scan previously read locally.
No tests, compilation checks or audits were run for this continuation.

Unverified implementation continuation — Devoted Inquisitor daze:
a feat-gated form records a Will d20 bound to the pending Smite Evil target.
A native hit that successfully smites an evil target and qualifies for Sneak
Attack now resolves Will against 10 + half character level + current Charisma
modifier. Failure records one round of daze in a separate timed condition
ledger. Missing required save data rejects the atomic attack result so the
record can be supplied before resubmission. The rider spends no additional
action or feat use, is consumed with the smiting attack, and is cleared on a
new declaration or recorded Paladin fall. Explicit daze immunity is separate
from stunning immunity; no unsupported mind-affecting classification is inferred.
Daze now blocks common native action eligibility and shared swift/immediate/
standard/move spending without introducing stunning's AC penalties. Other attack
channels, indirect feat grants, full prerequisite-loss handling and external
actor action scheduling remain boundaries. Source:
[Complete Adventurer](https://dtdnd.neocities.org/books/player/Complete%20Adventurer.pdf),
p.107, original scan previously extracted locally.
No tests, compilation checks or audits were run for this continuation.

Unverified implementation continuation — Ascetic stunning DC riders:
the shared native Stunning Fist delivery now receives whether the attack was
unarmed and qualified for native Sneak Attack. Ascetic Hunter adds half the
matching favored-enemy damage bonus, rounded down, to the stunning DC; Ascetic
Rogue adds 2 on a qualifying unarmed Sneak Attack. These independent riders may
both contribute when their actual conditions hold. Manufactured/natural weapons
that are not unarmed strikes do not receive them. Misses, no-damage delivery,
wrong-target declarations and stunning immunity retain their existing handling;
no extra action or Stunning Fist daily use is spent for the feat riders. Sneak
qualification is captured before any Spellthief precision-dice substitution,
consistent with existing native Sneak Attack riders. Other stunning abilities,
indirect feat grants and prerequisite-loss handling remain incomplete. Source:
[Complete Adventurer](https://dtdnd.neocities.org/books/player/Complete%20Adventurer.pdf),
pp.105-106, original scan previously extracted locally.
No tests, compilation checks or audits were run for this continuation.

Unverified implementation continuation — Ascetic Mage spell sacrifice:
a native swift-action operation and feat-gated English form now sacrifice one
ordinary daily prepared/spontaneous spell. The catalog, acquired slot row,
spell-level bounds, remaining shared slot allowance and prepared copy (when
applicable) are checked; slots/prepared expenditure persist in the normal
resource ledger. A typed one-round state grants the sacrificed spell's level
to native unarmed attack/confirmation and physical damage, including supported
flurry and opportunity routes. Flat damage follows the ordinary critical
multiplier. The effect ends at its six-second deadline or the next actual own
turn, whichever occurs first. It is not spellcasting: no spell effect, material
or XP payment, held-charge discharge or additional standard action is generated.
A zero-level sacrifice legally grants zero bonus. Restricted specialist/domain
slots, prepared metamagic variants, indirect feat grants, full prerequisite-loss
handling and attack channels outside the shared weapon resolver remain
boundaries. Source: [Complete Adventurer](https://dtdnd.neocities.org/books/player/Complete%20Adventurer.pdf),
pp.105-106, original scan previously extracted locally.
No tests, compilation checks or audits were run for this continuation.

Unverified implementation continuation — Devoted music and empathy contributions:
a shared native Bardic Music daily-limit query now includes Paladin levels
from selected Devoted Performer when actual Bard levels exist. Courage,
Competence, Countersong, Fascinate, Greatness, Freedom and Heroics activation
checks all use it while retaining one shared spent-use ledger. Actual Bard
level still controls acquired songs, Perform thresholds, DCs, durations and
recipient counts. Ranger Wild Empathy now adds Paladin levels from selected
Devoted Tracker after requiring actual Ranger acquisition; the chosen Druid
path is independent. Smite daily uses and spellcasting remain unchanged. These
changes do not implement Extra Music, indirect feat grants or dynamic loss of
feat prerequisites; Devoted Tracker's combined mount/companion rule and other
feat riders remain incomplete. Source:
[Complete Adventurer](https://dtdnd.neocities.org/books/player/Complete%20Adventurer.pdf),
pp.107-109, original scan previously extracted locally.
No tests, compilation checks or audits were run for this continuation.

Unverified implementation continuation — Ascetic Mage AC:
native unarmored AC now adds Sorcerer levels to actual Monk levels only for
Monk AC tier progression when Ascetic Mage is selected. Its positive Charisma
modifier replaces Wisdom under the existing armor/shield/load/helplessness
eligibility gate. The replacement also applies to an otherwise eligible native
Ninja Wisdom-to-AC contribution; Monk and Ninja complete contributions still
use the higher result rather than stacking. Sorcerer levels alone do not create
a Monk AC progression. Recognized direct imported Ascetic Mage AC modifiers
are skipped to prevent double application; unrelated feat effects remain.
This does not affect movement, flurry, unarmed dice, ki, spellcasting or daily
resources. The spell-sacrifice attack/damage rider, indirect feat grants,
prerequisite loss and unrecognized imported aliases remain boundaries. Source:
[Complete Adventurer](https://dtdnd.neocities.org/books/player/Complete%20Adventurer.pdf),
pp.105-106, original scan previously extracted locally.
No tests, compilation checks or audits were run for this continuation.

Unverified implementation continuation — CAd damage-only level stacking:
native Monk unarmed dice now add Ranger/Paladin/Rogue levels from selected
Ascetic Hunter/Knight/Rogue respectively. Native Smite Evil extra damage adds
Monk/Bard/Ranger levels from Ascetic Knight/Devoted Performer/Devoted Tracker.
Each contributing class is counted once per specified source; Ascetic Mage does
not improve unarmed dice and Devoted Inquisitor does not improve smite damage.
Actual Monk/Paladin acquisition is still required. Smite daily uses, flurry,
Ki Strike, spellcasting and other class features continue to use their own
actual-level rules. A shared catalog-backed selected-feat matcher is reused by
these calculations and the multiclass gate. Bonus-granted feats, dynamic loss
of prerequisites, epic unarmed progression, Ascetic Mage AC and remaining feat
riders are still incomplete. Source:
[Complete Adventurer](https://dtdnd.neocities.org/books/player/Complete%20Adventurer.pdf),
pp.105-109 (original scan read locally in the preceding continuation).
No tests, compilation checks or audits were run for this continuation.

Unverified implementation continuation — CAd multiclass feat exceptions:
Complete Adventurer pp.105-109 was obtained as an original-book scan. The
forward-level gate now recognizes selected Ascetic Hunter/Knight/Mage/Rogue
and Devoted Inquisitor/Performer/Tracker feats for their named class pairs.
Every post-entry other-class lane must be independently covered; one paired
exception does not waive an unrelated class departure. Monk lawful and Paladin
lawful-good/standing gates still apply. Devoted Performer also bypasses the
ordinary lawful-Bard advancement prohibition. This change does not grant the
feats, waive their acquisition requirements, or extend their damage/AC/music
stacking to every class feature. Feat recognition currently uses catalog-backed
selected-feat matching; indirect bonus grants, historical acquisition timing,
loss of prerequisites, prestige exceptions and simultaneous multi-lane ordering
remain boundaries. Original scan:
[Complete Adventurer](https://dtdnd.neocities.org/books/player/Complete%20Adventurer.pdf),
pp.105-109. The web reader rejected its size; the same PDF was downloaded and
its relevant pages extracted locally for source reading.
No tests, compilation checks or audits were run for this continuation.

Unverified implementation continuation — first Paladin acquisition:
Paladin standing eligibility is now separate from possession of an active
Paladin class ability. Forward advancement checks the lawful-good/no-recorded-fall
standing predicate without requiring an existing Paladin level; ability
consumers still require actual Paladin levels. A qualified character entering
Paladin for the first time is therefore not rejected by the continuation gate,
while a recorded fall or prohibited alignment still blocks entry. Existing
post-Paladin multiclass-return checks remain independent. Other class-entry
prerequisites and unresolved multiclass exceptions are unchanged boundaries.
Source: [SRD Paladin](https://www.d20srd.org/srd/classes/paladin.htm).
No tests, compilation checks or audits were run for this continuation.

Unverified implementation continuation — core Monk/Paladin multiclass return:
the forward-level gate now locates the first acquired Monk/Paladin frame and
rejects a later return if another actual class was raised afterward. Levels in
other classes acquired only before first entering Monk/Paladin do not cause
this restriction. Raising a prestige class counts as another class unless an
applicable exception is implemented; advancing a spellcasting track does not
turn that prestige level into an actual Monk/Paladin level. Retained old levels
and abilities are not removed. Simultaneous multi-lane continuation is explicitly
unsupported rather than assigned an invented ordering. Feat/prestige/campaign
exceptions, erased history after permanent level loss and past-frame rewrites
remain incomplete, so this gate implements only the unexcepted core rule.
Sources: [SRD Ex-Monks](https://www.d20srd.org/srd/classes/monk.htm#exMonks),
[SRD Ex-Paladins](https://www.d20srd.org/srd/classes/paladin.htm#exPaladins).
Both endpoints were unavailable in this continuation; no new exception wording
was inferred from search results.
No tests, compilation checks or audits were run for this continuation.

Unverified implementation continuation — core class advancement standing:
a shared forward-level eligibility API now extends the Druid standing gate to
lawful Bard/Barbarian, nonlawful Monk and unavailable Paladin advancement. Both
ordinary and appended-history level operations use it for each lane. Existing
Bard and Monk abilities remain governed by their retention rules; lawful
Barbarian Rage was already rejected in its native feature resolver. Existing
levels and other class advancement are not erased. Monk/Paladin multiclass
return restrictions, qualifying exceptions and direct-import acquisition flows
remain separate missing rules; this gate does not claim to implement those.
Sources: [SRD Ex-Bards](https://www.d20srd.org/srd/classes/bard.htm#exBards),
[SRD Ex-Barbarians](https://www.d20srd.org/srd/classes/barbarian.htm#exBarbarians),
[SRD Ex-Monks](https://www.d20srd.org/srd/classes/monk.htm#exMonks),
[SRD Ex-Paladins](https://www.d20srd.org/srd/classes/paladin.htm#exPaladins).
The Monk endpoint returned an availability error during this continuation.
No tests, compilation checks or audits were run for this continuation.

Unverified implementation continuation — ex-Druid forward advancement:
a native forward-advancement eligibility API now materializes current character
standing and rejects an added Druid level while loss is unresolved or current
alignment is prohibited. The ordinary editor's next-class operation and the
history editor's appended-level operation call it, including both primary and
secondary lanes. Existing levels, HD, BAB, saves and proficiencies are retained;
other class advancement is independent. Historical frame replacement remains
an explicit build-edit operation rather than a newly gained level. Raw draft
mutation/imports, creation flows outside these entry points and automatic
historical alignment-loss detection still require integration. Source:
[SRD Ex-Druids](https://www.d20srd.org/srd/classes/druid.htm#exDruids).
No tests, compilation checks or audits were run for this continuation.

Unverified implementation continuation — adjudicated forced Wild Shape return:
a distinct native operation and English form now record a source-adjudicated
forced return from an existing Wild Shape, including when voluntary Druid power
use is unavailable. It requires a source note and explicit clear-space ruling,
uses the existing natural-geometry restoration and removes the form record so
melded equipment becomes available through the established equipment consumer.
It spends no voluntary standard action, does not heal or refund uses, and saves
the ending source. This does not assert that becoming an ex-Druid automatically
ends every existing transformation: the class-loss paragraph does not specify
that lifecycle timing. Obstructed-space/shunting resolution, newly worn equipment
and automatic standing-triggered return remain boundaries. The search during
this continuation also returned later-edition Wild Shape rules; those were not
used for this 3.5 implementation. Sources:
[SRD Wild Shape](https://www.d20srd.org/srd/classes/druid.htm#wildShape),
[SRD Ex-Druids](https://www.d20srd.org/srd/classes/druid.htm#exDruids).
No tests, compilation checks or audits were run for this continuation.

Unverified implementation continuation — adjudicated shared-delivery endings:
new animal-companion sharing already passes the standing-sensitive companion
growth gate. Existing spells are not automatically dispelled merely by changing
class standing: the source does not state such a general termination rule. A
new English operation records an adjudicated ending source for one recorded
companion/mount delivery and invokes the shared recipient cleanup, including
borrowed spell effects. The master and other recipient copies remain independent;
recording the external resolution consumes no new action or casting resource.
The source note persists separately and an ended delivery cannot be ended again
or reactivated. Automatic companion source-loss/ceremony consequences, full
scene-stat resynchronization and suppression decisions remain incomplete.
Source: [SRD Share Spells](https://www.d20srd.org/srd/classes/druid.htm#shareSpells).
No tests, compilation checks or audits were run for this continuation.

Unverified implementation continuation — ex-Druid companion contribution:
animal-companion effective master level now excludes unavailable Druid levels
while retaining the independent Ranger contribution at Ranger 4 and above.
Companion qualification, growth and ceremony entry use that result. The shared
bound-companion query returns no active companion growth when the remaining
source level cannot support the selected species, rather than failing unrelated
encounter defenses. Link, Devotion and other consumers of that query therefore
lose their unsupported source contribution. Selection, base profile, advancement
choices and the scene actor remain recorded; this does not delete the animal or
automatically recalculate already saved scene HP/ability/save components. Pending
spell shares, source-aware allegiance, resynchronization after lost bonus HD and
restoration/ceremony semantics remain incomplete. Woodland Stride, Trackless
Step and Timeless Body were found to consume the already filtered ability IDs;
no separate direct-Druid-level replacement was necessary for those paths.
Source: [SRD Ex-Druids and Animal Companion](https://www.d20srd.org/srd/classes/druid.htm#exDruids).
No tests, compilation checks or audits were run for this continuation.

Unverified implementation continuation — imported Druid ability sources:
the effect evaluator now filters known Druid ability-source IDs when native
standing is unavailable. Selected-ability identity seeding, granted IDs,
GrantByType candidates, queued source effects and source-specific variant actions
all apply the same filter. Covered sources include Nature Sense, Wild Empathy,
Animal Companion, Woodland Stride, Trackless Step, Resist Nature's Lure, Wild
Shape variants, Venom Immunity, A Thousand Faces, Timeless Body and Spontaneous
Casting. Druid class chassis and proficiency sources are not removed; independently
sourced effects are not filtered merely for providing the same benefit. Unknown
source aliases, inline class-root modifiers, native direct-level consumers,
companion source separation and current transformation state remain boundaries.
Source: [SRD Ex-Druids](https://www.d20srd.org/srd/classes/druid.htm#exDruids).
No tests, compilation checks or audits were run for this continuation.

Unverified implementation continuation — ex-Druid native passive defenses:
Resist Nature's Lure and the Druid contribution to poison immunity now require
native Druid standing as well as their acquired source abilities. A recorded
unresolved loss or prohibited current alignment therefore disables these
contributions even if imported active-ability IDs remain visible. Monk Diamond
Body and separately recorded body/effect immunities retain their independent
paths. Restoring standing does not change disease/poison histories or retroactively
reroll saves. These changes cover the shared native consumers; imported passive
display, other Druid passive bonuses, companion powers and existing transformation
state still require source-specific integration. Sources:
[SRD Resist Nature's Lure](https://www.d20srd.org/srd/classes/druid.htm#resistNaturesLure),
[SRD Ex-Druids](https://www.d20srd.org/srd/classes/druid.htm#exDruids).
No tests, compilation checks or audits were run for this continuation.

Unverified implementation continuation — persistent ex-Druid standing:
native typed loss reasons now record abandoning nature, prohibited alignment
or teaching Druidic to a nondruid, with source notes and encounter time. The
shared ability eligibility gate now also requires no unresolved loss. Druid
Wild Empathy, spell preparation, existing power/casting gates and generic Druid
feature use consume this standing. English forms record the adjudicated loss
and completed appropriate atonement; the latter requires an allowed alignment,
archives the loss, and does not reset resources. Alignment reversal alone does
not clear a recorded loss. Automatic detection of past alignment edits, passive
source removal, advancement restriction, companion source separation and active
form return still require integration. Existing gear/form/companion records are
preserved for that work rather than silently discarded. Source:
[SRD Ex-Druids](https://www.d20srd.org/srd/classes/druid.htm#exDruids).
No tests, compilation checks or audits were run for this continuation.

Unverified implementation continuation — Druid alignment eligibility:
a shared native eligibility helper now recognizes the five permitted neutral
alignments, including abbreviated and full names. Druid Wild Empathy, Druid
prepared-spell entry, the existing Druid supernatural/spell-like power gate
(including casting), and generic Druid feature use now reject a prohibited
current alignment. Independently acquired Ranger Wild Empathy remains usable
through its own class selection; extraordinary Wild Empathy is still not
subject to the metal-equipment power lockout. This is only the current-alignment
portion of ex-Druid rules: persistent loss after teaching Druidic or abandoning
nature, required atonement after returning alignment, passive source removal,
companion separation and existing form return remain incomplete. Returning to
a permitted alignment is not claimed here to implement full atonement semantics.
Source: [SRD Ex-Druids](https://www.d20srd.org/srd/classes/druid.htm#exDruids).
No tests, compilation checks or audits were run for this continuation.

Unverified implementation continuation — Wild Empathy interaction work:
Wild Empathy now respects derived unconsciousness, attention and forced-condition
restrictions, including the target's derived unconsciousness and same-plane
eligibility. A separate native work entry and English form option spend the
initial full round, interrupt incompatible concentration and advance the chosen
ordinary interaction duration before resolving attitude. The original entry
continues to import work whose elapsed time was already accounted for; it does
not charge that work twice. The new entry requires 60-86400 seconds and an
explicit uninterrupted-work/observation adjudication. Later actual own turns,
intervening confused behavior, rushed or specially timed attempts, retries and
full ex-Druid source loss remain incomplete. Wild Empathy remains extraordinary;
Druid metal-armor supernatural lockout is not applied to it. Source:
[SRD Wild Empathy](https://www.d20srd.org/srd/classes/druid.htm#wildEmpathy).
No tests, compilation checks or audits were run for this continuation.

Unverified implementation continuation — bolstering undead:
a native Bolster operation now derives the effective-HD table result from a
rebuking check, spends one shared standard action and rebuking use, and records
independent 60-second effects for the explicitly adjudicated recipients. Range,
line of effect, plane, active undead body and actual HD are checked; an undead
issuer may include itself. Values below actual HD do not weaken the creature;
concurrent bolsters use the highest still-active value without stacking or
erasing a longer weaker effect. Ordinary turning/rebuking and Dispel Turning
now use this effective HD before turn resistance. Actual HP, BAB and saves do
not change. Recipient allocation is an explicit source-adjudicated boundary:
the Bolstering paragraph specifies the turning check and duration but does not
separately state a turning-damage allocation procedure, so the operation does
not invent a second dice roll. Automatic recipient allocation, supernatural
suppression and external bolstering origins remain incomplete. Source:
[SRD Bolstering Undead](https://www.d20srd.org/srd/combat/specialAttacks.htm#bolsteringUndead).
No tests, compilation checks or audits were run for this continuation.

Unverified implementation continuation — turning approach across movement paths:
the ten-foot approach ending rule is now a shared source-aware helper used by
scene actor updates, native land Charge and Confusion's run/closing movement.
It ends turning only when the recorded origin approaches its recipient on the
same current plane, at an endpoint no farther than ten feet and closer than the
previous position. An undead moving toward its turner or an unrelated actor
moving nearby does not end this effect. Ended effects clear their check/source
metadata. Remaining boundaries include intermediate route squares, teleport
and materialization semantics, other movement consumers and simultaneous
turning-source stacks. Source:
[SRD Effect and Duration of Turning](https://www.d20srd.org/srd/combat/specialAttacks.htm#effectAndDurationOfTurning).
No tests, compilation checks or audits were run for this continuation.

Unverified implementation continuation — external turning provenance:
native turning now stores its origin, original check and source in a typed
recipient record. A separate English form imports an already adjudicated
external turning event with a registered origin, undead recipient, original
check, source and 1-60 seconds remaining; importing spends no current action or
turning use. Dispel Turning consumes this provenance, with legacy native-check
fallback. Scene actor updates now apply the ten-foot approach ending rule only
when the recorded turning origin moves, including external origins, rather than
assuming every turning effect came from self. Legacy origin-less effects keep
the previous self-origin interpretation. Import rejects an active recorded
conflicting origin. Simultaneous turning-source stacks, other movement consumers
and source-adjudication validation remain boundaries. Source:
[SRD Turning](https://www.d20srd.org/srd/combat/specialAttacks.htm#turnOrRebukeUndead).
No tests, compilation checks or audits were run for this continuation.

Unverified implementation continuation — dispelling undead turning:
new native turning effects retain their original Charisma-check total, including
religion synergy, per recipient. A rebuker's new dispel-turning operation and
English form spend one standard action and shared rebuking use, compare against
that original check (ties succeed), and allocate 2d6 plus the existing turning
damage bonus to eligible effective HD nearest first within 60 feet, line of
effect and the same plane. Success removes only the recorded Turn Undead
condition, without applying rebuke or command. Legacy effects without the
original check reject resolution instead of inventing a DC. External cleric
source registration, simultaneous turning sources and undead bolstering remain
incomplete; original-check records alone are not treated as active effects.
Source: [SRD Dispelling Turning](https://www.d20srd.org/srd/combat/specialAttacks.htm#dispellingTurning).
No tests, compilation checks or audits were run for this continuation.

Unverified implementation continuation — rebuking mental commands:
the existing undead-order API now spends an actual shared standard action for
rebuke-commanded undead and persists the recipient's latest instruction with
encounter time in an independent typed record. English forms display this
record and allow issuing the command. A destroyed/non-undead recipient, impaired
issuer or incompatible Confusion behavior cannot receive this operation; the
mental command does not require physical presentation of a holy symbol or a
new turning use. Relinquishing rebuke control clears its pending order. Existing
spell/animation bond orders retain their separate spoken-order path, now also
respecting derived action and attention restrictions. Recipient AI, command
execution, speech hearing/language validation and cross-controller contests
remain boundaries; recording a command does not move or attack for the undead.
Source: [SRD Commanded Undead](https://www.d20srd.org/srd/combat/specialAttacks.htm#commanded).
No tests, compilation checks or audits were run for this continuation.

Unverified implementation continuation — turning under forced behavior:
the shared native turning-family action gate now requires the current Confusion
behavior to be Act Normally before allowing an untargeted turning operation.
The existing action gate first validates the active confusion source and actual
own-turn behavior record. Babble, Flee Caster and Attack Caster cannot bypass
those requirements through turning; Attack Nearest/retaliation are explicitly
unsupported by this automatic multi-target operation rather than silently
selecting arbitrary undead. Panicked actors also cannot use this path. These
rejections occur before spending a standard action or a turning use. Targeted
turning under attack-required confusion outcomes, frightened escape ordering
and divine-focus inventory presentation remain implementation boundaries.
Sources: [SRD Confusion](https://www.d20srd.org/srd/spells/confusion.htm),
[SRD Turning](https://www.d20srd.org/srd/combat/specialAttacks.htm#turnOrRebukeUndead).
No tests, compilation checks or audits were run for this continuation.

Unverified implementation continuation — turning action integration:
native undead turning/rebuking and the Air-domain turning-family operation now
require a registered capable origin, respect native action/charge/attention
restrictions, and spend the shared standard action. This also applies ordinary
turn-budget checks and concentration interruption; an otherwise legal attempt
still spends its standard action and turning resource when no target is affected.
The undead path now excludes targets on another encounter plane before building
the nearest-first HD budget. Existing no-opportunity behavior is retained.
Divine-focus possession/presentation remains an explicit scene responsibility;
Air-domain target facts are still supplied rather than derived from scene actors.
Supernatural suppression, confusion-specific targeting and other turning pools
remain separate boundaries. Source:
[SRD Turn or Rebuke Undead](https://www.d20srd.org/srd/combat/specialAttacks.htm#turnOrRebukeUndead).
No tests, compilation checks or audits were run for this continuation.

Unverified implementation continuation — overlapping courage suppression:
Aura of Courage now retains an independent set of supplied suppression-source
identities. Adding one does not overwrite another; removing one requires that
exact recorded identity and leaves all others intact. The shared availability
query requires both this set and the legacy optional suppression record to be
empty. The first source edit migrates the legacy record into the set, preserving
its effect. English forms list separate remove operations and a distinct add
operation, without an implicit clear-all checkbox. Source identities and their
actual end times remain externally adjudicated; automatic antimagic overlap
and effect geometry remain outside this change. This supersedes the single
suppression-source limitation of the preceding entry. Source:
[SRD Paladin Aura of Courage](https://www.d20srd.org/srd/classes/paladin.htm#auraOfCourage).
No tests, compilation checks or audits were run for this continuation.

Unverified implementation continuation — Aura of Courage availability:
the shared Paladin courage query now rejects derived unconsciousness, including
nonlethal wounds exceeding current HP. An independent, source-labelled optional
suppression record and English form also disable this supernatural aura's own
fear immunity and allied morale contribution. Clearing suppression does not
bypass consciousness, level, alignment or fallen-standing requirements. Other
fear immunity sources are not removed, existing fear effects are not dispelled,
and Divine Grace/Divine Health are not controlled by this aura-specific fact.
Automatic antimagic geometry, multiple overlapping suppression sources and
external actors' separate class sheets remain implementation boundaries.
Source: [SRD Paladin Aura of Courage](https://www.d20srd.org/srd/classes/paladin.htm#auraOfCourage).
The source endpoint timed out in this continuation; this extends the previously
recorded conscious supernatural-aura rule without changing its range or bonus.
No tests, compilation checks or audits were run for this continuation.

Unverified implementation continuation — Warlock invocation incapacity consumers:
Spiderwalk's traversal-capability query, Voidsense location and invocation vision
now reject derived unconsciousness, including excess nonlethal wounds, without
requiring an independently edited raw actor flag. Their underlying invocation
sources remain active according to their own durations and suppression rules;
unconsciousness does not itself dispel them. Brimstone's external-recipient
extinguishing operation now also rejects derived unconsciousness, matching the
self-action path. This does not simulate falling from a wall, infer every
nonvisual sensory obstruction, or provide action ledgers for external actors.
Sources: Complete Arcane invocation descriptions, as linked in the existing
invocation records; [SRD Nonlethal Damage](https://www.d20srd.org/srd/combat/injuryandDeath.htm#nonlethalDamage).
No tests, compilation checks or audits were run for this continuation.

Unverified implementation continuation — full-round trap work:
`resolve_trap_work` now spends the initial shared full-round action before
advancing work time and resolving Search/Disable Device. This rejects a spent
standard/move allocation and staggered full-round work, and ends concentrating
Bard performances or Dragon commune through the existing action hooks. A skill
failure still commits the spent action and elapsed work in its returned result;
validation errors do not commit the cloned draft. This bulk operation continues
to require the supplied uninterrupted-work fact. It does not synthesize actual
own-turn boundaries for subsequent rounds, trigger hazards between work rounds,
or impose action costs on the separate externally timed skill-only APIs.
Sources: [SRD Search](https://www.d20srd.org/srd/skills/search.htm),
[SRD Disable Device](https://www.d20srd.org/srd/skills/disableDevice.htm).
These source URLs timed out during this continuation; this change connects the
existing native full-round work duration, without changing the duration table.
No tests, compilation checks or audits were run for this continuation.

Unverified implementation continuation — Defensive Roll Dexterity qualification:
Defensive Roll now rejects native flat-footed state unless the evaluated
character has Uncanny Dodge. The integrated incoming-hit path also treats its
recorded unseen-attacker flag as denied Dexterity unless Uncanny Dodge applies;
a caller cannot erase that recorded cause merely by leaving the manual denial
box unchecked. Existing helpless/paralyzed/stunned/immobilized/bound checks
still override this permission. The blow must still threaten zero HP after
temporary HP, use a Reflex save against post-DR damage, spend the daily use on
failure as well as success, and exclude Evasion. Awareness remains an explicit
fact; other attack-specific denial causes, Blind-Fight exceptions and the
unbound standalone damage request remain external adjudication boundaries.
Source: [SRD Rogue](https://www.d20srd.org/srd/classes/rogue.htm#defensiveRoll).
No tests, compilation checks or audits were run for this continuation.

Unverified implementation continuation — Opportunist and shared opportunity budget:
Opportunist's separate once-per-round allowance and the shared opportunity
attack budget now use actual own-turn counters when tracking exists. Advancing
seconds within the same tracked turn no longer refreshes either allowance or
clears movement/event deduplication. A newer own-turn counter refreshes the
shared budget even if encounter seconds have not changed. The first tracked
use retains legacy usage when it belongs to the same six-second bucket;
untracked encounters retain their prior bucket-based behavior. Opportunist
still requires the latest immediate damaging melee hit from another character,
consumes a shared opportunity, and receives no second use from Combat Reflexes.
Initiative changes and external provoking-event chronology remain supplied
facts; this does not implement a global reaction scheduler. Source:
[SRD Rogue Opportunist](https://www.d20srd.org/srd/classes/rogue.htm#opportunist).
No tests, compilation checks or audits were run for this continuation.

Unverified implementation continuation — Deflect Arrows round allowance:
Deflect Arrows now records the actual own-turn counter when reactive turn
tracking exists, including uses between own turns. That allowance refreshes at
the next actual own-turn boundary rather than by advancing encounter seconds.
Existing untracked records keep the six-second fallback; the first tracked use
also honors an outstanding legacy deadline when no tracked marker exists.
Deflection remains a no-action cancellation of one recorded incoming weapon
hit and does not interrupt a concentrating performance. The choice of actual
own-turn boundaries remains supplied by the encounter operator; generalized
initiative changes and encounter-ledger removal are not modeled here.
Source: [SRD Deflect Arrows](https://www.d20srd.org/srd/feats.htm#deflectArrows).
No tests, compilation checks or audits were run for this continuation.

Unverified implementation continuation — dedicated action entry points:
native land Charge and Confusion's full-round fleeing run now spend the shared
full-round action before committing movement. Voluntary self-SR lowering now
spends the shared standard action before setting its lowered-turn marker. These
paths therefore end concentrating Bard performances and an ongoing Dragon
commune through the existing action hooks. SR lowering also rejects an already
spent ordinary standard action and staggered standard-plus-move conflicts,
instead of trusting only the external available-action fact. Validation errors
still return without committing the cloned draft. Dedicated charge/run markers
and their movement counts remain for their existing attack and defense rules.
This does not cover every dedicated action path or implement extra-action
exceptions. Sources: [SRD Bardic Music](https://www.d20srd.org/srd/classes/bard.htm#bardicMusic),
[SRD Charge](https://www.d20srd.org/srd/combat/specialAttacks.htm#charge),
[SRD Spell Resistance](https://www.d20srd.org/srd/specialAbilities.htm#spellResistance).
No tests, compilation checks or audits were run for this continuation.

Unverified implementation continuation — music and other standard actions:
the shared ordinary standard-action spender now ends Competence, Fascinate
and Song of Freedom and discards their dependent injury queue after successful
action validation. Native music maintenance uses a separate internal spender
that preserves these effects; Suggestion uses that same path for its explicit
Fascinate exception. Failed action validation leaves the draft unchanged. The
untracked full-round path now also passes through standard-action validation
and interruption, instead of returning before it. Move, swift and immediate
actions do not end concentration merely because of their action type. Courage,
Greatness and Heroics persistence is unaffected by this concentration rule.
This covers callers of the shared spenders; dedicated action ledgers, external
actions, extra-standard-action effects and automatic interruption explanations
in every caller's result remain boundaries. Source:
[SRD Bardic Music](https://www.d20srd.org/srd/classes/bard.htm#bardicMusic).
No tests, compilation checks or audits were run for this continuation.

Unverified implementation continuation — unresolved performance injury ordering:
Inspire Competence's ally skill-total API, Fascinate's potential-threat save
operation and the lower-level Song of Freedom check API now reject pending
performance injury checks. Suggestion already uses the music standard-action
gate, which rejects the same queue. This prevents these explicit operations
from bypassing the injury decision through an alternate entry point. Pending
checks do not themselves remove Fascinate or treat a check as failed: existing
conditions remain until the reactive result or another genuine ending event.
A universal encounter event scheduler and ordering against externally resolved
actor actions remain outside this implementation. Source:
[SRD Concentration](https://www.d20srd.org/srd/skills/concentration.htm).
No tests, compilation checks or audits were run for this continuation.

Unverified implementation continuation — concentrating performance injuries:
shared lethal and nonlethal damage now queue a native performance injury while
Competence, Fascinate or Song of Freedom requires concentration. The existing
reactive check consumes the oldest queued injury and rejects a DC below 10 plus
damage (half for a continuous event). Applicable equivalent spell-level additions
remain explicit adjudicated inputs. Failed checks end dependent performances
and discard their remaining checks; expired/stopped concentration clears stale
injuries. Music standard-action continuation and Freedom release reject pending
injuries, without charging an extra action for the check. Freedom performer
eligibility now also recognizes derived unconsciousness. Continuous-damage
classification still depends on the damage caller; other distractions remain
manual and not every effect-query channel blocks pending resolution.
Source: [SRD Concentration](https://www.d20srd.org/srd/skills/concentration.htm).
No tests, compilation checks or audits were run for this continuation.

Unverified implementation continuation — Bard performance incapacitation:
shared performance refresh now recognizes derived unconsciousness, including
nonlethal wounds exceeding current hit points. It stops Inspire Courage and
starts only previously unset five-round listener deadlines, and clears active
Inspire Competence, Countersong and Fascinate. Competence and Fascinate
participant eligibility also rejects derived unconsciousness for either party;
Countersong save queries no longer grant protection from an unconscious
performer before refresh. Healing does not automatically restart a stopped
performance. This does not establish a general model for hearing while asleep,
automatic task interruption, or every condition that could prevent a particular
performance medium. Source: [SRD Bard](https://www.d20srd.org/srd/classes/bard.htm#bardicMusic)
and [SRD Nonlethal Damage](https://www.d20srd.org/srd/combat/injuryandDeath.htm#nonlethalDamage).
No tests, compilation checks or audits were run for this continuation.

Unverified implementation continuation — restored resistance against Suggestion:
native Suggestion and Mass Suggestion records now retain their original caster
level and whether resistance was lowered on delivery. The web action is routed
to a recipient-specific, one-time restoration check against current effective
SR and SR-style immunity. Failure ends that recipient's ongoing effect without
charging another action or music use; the stored result prevents repeat checks.
Actual next-turn restoration for external recipients remains an explicit supplied
fact, rather than an automatic turn event. Legacy records without original
resistance metadata cannot reconstruct this check. Other SLA caster-level
bonuses, automatic restoration timing and full instruction enforcement remain
outside this change. Source: [SRD Spell Resistance](https://www.d20srd.org/srd/specialAbilities.htm#spellResistance).
No tests, compilation checks or audits were run for this continuation.

Unverified implementation continuation — Suggestion spell resistance:
native Suggestion/Mass Suggestion now queries effective encounter SR, including
implemented mount and Spellthief adjustments, rather than using only the raw
saved value. SR-style spell immunity is applied independently of numeric SR.
Explicit recipient-specific lowered-SR facts can bypass the initial check;
the form records them and rejects facts for unselected recipients. Penetration
uses Bard level reduced by current negative levels. Existing callers delegate
with no external lowering facts. The normal standard action is still spent on
resisted attempts. Late SR when resistance returns, specific SLA caster-level
bonuses and full suggestion-source lifecycle remain boundaries. Source: SRD
Bard Suggestion and Spell Resistance. No tests, compilation checks or audits
were run.

Unverified implementation continuation — music concentration and Suggestion:
continuing Inspire Competence, Fascinate and Song of Freedom now charges the
shared standard action before committing that round's concentration. Stopping
or an obvious-threat termination does not spend a maintenance action. Native
Suggestion/Mass Suggestion also charges its standard action, including resisted
or successfully saved attempts, without another daily music use. Its stated
permission not to break Fascinate concentration is modeled as this round's
combined action preserving the concentration window; no second standard action
is charged for the same round. Target validation remains based on the original
active Fascinate state. Exact legacy untracked action exclusivity, other
concentration interruptions and broader spell-like delivery remain boundaries.
Source: SRD Bardic Music, Fascinate and Suggestion. No tests, compilation checks
or audits were run.

Unverified implementation continuation — Bardic Music start actions:
Inspire Courage, Inspire Competence, Fascinate, Inspire Greatness, Inspire
Heroics, Song of Freedom and initial Countersong now charge a shared standard
action through one start helper. Ordinary-action, post-teleport, attention and
nonlethal capability restrictions apply. Deafness-failed attempts still commit
the action and existing daily music use; invalid inputs remain atomic errors.
Continuing nonconcentration music is not incorrectly charged another start
action. Concentration-maintenance actions, Suggestion's separate activation,
exact long-performance timing and exceptional acceleration remain boundaries.
Source: [SRD Bardic Music](https://www.d20srd.org/srd/classes/bard.htm#bardicMusic),
which specifies standard-action starts and concentration maintenance. No tests,
compilation checks or audits were run.

Unverified implementation continuation — Knight AC and Bard performance:
the explicit Knight AC-against-attacker query now applies helpless Dexterity-0
AC, stun and blindness without subtracting positive Dexterity multiple times.
Its calculation uses derived snapshot Dexterity and preserves Shield Block's
actual shield-bonus classification rather than treating it as a dodge bonus.
Existing Inspire Heroics dodge eligibility already rejects helpless targets.
Inspire Heroics and Inspire Greatness performance refresh now stop a producer
whose nonlethal damage causes native unconsciousness, preserving the existing
post-performance listener duration rather than deleting all effects instantly.
Other bard performances, independent dodge sources and externally included
AC components remain boundaries. No tests, compilation checks or audits ran.

Unverified implementation continuation — helpless target defenses:
shared helpless queries recognize raw unconsciousness, native unconscious/
helpless conditions and paralysis. Native melee, held melee touch, vitality
touch, single rays and ranged-touch Eldritch Blast now treat a helpless target's
Dexterity as zero for AC through a dedicated delta, without modifying the
actual ability score or corrupting ability damage/recovery. Melee paths also
receive the ordinary plus-four attack bonus; ranged attacks receive no such
bonus. Stunned, blinded and invisibility Dexterity-denial calculations avoid
subtracting the same positive Dexterity again. Other AC components, coup de
grace, ranged physical weapons and unintegrated combat paths remain boundaries.
Sources: SRD Helpless and relevant condition rules. No tests, compilation
checks or audits were run.

Unverified implementation continuation — nonlethal restricted action paths:
the dedicated native full-round charge and confusion-run operations now reject
staggered actors, complementing the shared standard/move/full-round budget
limits. The opportunity-attack expenditure gate rejects native unconsciousness
and helplessness, including derived nonlethal causes. Staggered alone does not
remove an otherwise legal opportunity attack: it limits the actor's turn
actions rather than granting universal immunity to provocations. This closes
these direct action-path gaps without changing the existing confusion response
rules or reaction budget. Mounted movement, other legacy action paths and
complete nonlethal attack defenses remain boundaries. Sources: SRD Staggered,
Unconscious and Attacks of Opportunity. No tests, compilation checks or audits
were run.

Unverified implementation continuation — selected melee damage modes:
native equipment damage-mode choices and a form now select lethal/nonlethal
physical damage for the equipped melee weapon. The actual attack applies the
ordinary minus-four conversion penalty to its attack/confirmation arithmetic.
Unarmed attacks normally deal nonlethal damage; Monk unarmed attacks may choose
either mode without that penalty. Native damage routing follows the selected
mode. Ninja Sudden Strike remains disabled for nonlethal attacks, and a lethal
weapon converted to nonlethal does not gain Rogue Sneak Attack. Choices are
stored per equipment identity and can be changed before another attack; this
grants no attack or action refresh. Natural-weapon conversion and source-specific
alternative penalties remain boundaries. Sources: SRD Nonlethal Damage, Monk
Unarmed Strike and Rogue Sneak Attack. No tests, compilation checks or audits
were run.

Unverified implementation continuation — nonlethal immunity and casting injury:
nonlethal weapon immunity is now applied before damage-dependent consumers,
so an immune recipient does not acquire the melee-wounded marker, injury poison
through damage, Crippling Strike or damage-required declared blow effects from
a zero-damage event. The hit itself remains available to truly hit-based
effects and contact-poison logic retains its existing independent rule.
Native nonlethal damage now calls the same injury-Concentration recorder as
lethal HP damage for active dragon commune casting and Detect Magic study.
Derived nonlethal unconsciousness ends detection concentration instead of
queuing a retry for an incapacitated observer. Zero damage adds no injury.
Other concentration systems, temporary HP and source-history granularity
remain boundaries. Sources: SRD Nonlethal Damage, Concentration and relevant
PHB/Complete class feature damage triggers. No tests, compilation checks or
audits were run.

Unverified implementation continuation — nonlethal Sneak Attack:
the native melee path now retains qualifying Rogue/Spellthief Sneak Attack
dice when equipment is explicitly Nonlethal and identified as Sap, Sap
(Blackjack), Unarmed Strike or Unarmed-tagged. These dice remain outside the
critical multiplier, enter the same post-DR nonlethal damage event, and do not
apply against nonlethal immunity. The existing anatomy, concealment and
Dexterity/flanking gates remain. This does not permit taking the ordinary
lethal-weapon conversion penalty to make nonlethal Sneak Attack; that mode is
not yet implemented. Ninja Sudden Strike retains its own lethal-only rule.
Other weapon identities, explicit unarmed mode selection and full secondary
on-damage rider immunity integration remain boundaries. Source:
[SRD Rogue Sneak Attack](https://www.d20srd.org/srd/classes/rogue.htm#sneakAttack).
No tests, compilation checks or audits were run.

Unverified implementation continuation — native nonlethal weapon hits:
native melee equipment explicitly tagged Nonlethal now applies its post-DR
physical damage to the sourced nonlethal ledger instead of subtracting lethal
HP or invoking massive-damage death saves. Nonlethal immunity prevents that
ledger change. Ordinary weapon wounds increase both magical- and fast-healable
subsets and feed the dynamic unconscious/staggered conditions and class healing
already connected to that ledger. Damage can still break fascination. Lethal
weapons retain the existing HP path. Choosing lethal/nonlethal conversion with
the attack penalty, nonlethal precision damage, natural/unarmed mode selection,
temporary-HP interaction and injury-Concentration events remain boundaries;
this is not complete nonlethal combat support. Source: SRD Nonlethal Damage.
No tests, compilation checks or audits were run.

Unverified implementation continuation — distinct nonlethal healing eligibility:
the wound ledger and form now separately preserve the magically healable total
and its fast-healable subset. Registration enforces fast eligible <= magical
eligible <= total; exceptional inverse source restrictions remain unsupported
instead of being guessed. Ordinary magical class healing uses the magical
subset, removing common fast-healable wounds first, then magic-only wounds.
Fiendish Resilience uses only the fast subset and decrements both overlapping
eligible totals when healing it. Legacy records and API calls preserve the
former shared eligible subset through a default/compatibility delegate.
This removes the forced shared-exclusion boundary for these nested categories;
automatic wound-source classification and inverse/custom restrictions still
need dedicated rules. Sources: SRD Healing Nonlethal Damage and Fast Healing.
No tests, compilation checks or audits were run.

Unverified implementation continuation — magical class healing and nonlethal:
ordinary magical vitality healing now uses a shared helper that also removes
an equal available amount of eligible recorded nonlethal damage without
charging a second action or healing-pool expenditure. This includes the
ordinary class vitality path (Lay on Hands/Wholeness of Body) and combined
Touch of Vitality, after living-construct reduction where applicable. The HP
maximum still caps lethal recovery; nonlethal recovery uses the supplied
healing amount and its existing eligible subset. Half-HP-capped paths and
Fiendish Resilience retain separate fast-healing handling, avoiding double
allocation. The current wound ledger supplies one conservative eligible subset;
finer distinctions between magical/fast-healing exclusions, automatic incoming
wounds and all other healing channels remain boundaries. Source:
[SRD Healing Nonlethal Damage](https://www.d20srd.org/srd/combat/injuryandDeath.htm#healingNonlethalDamage).
No tests, compilation checks or audits were run.

Unverified implementation continuation — nonlethal passive consumers:
native Evasion eligibility now rejects derived unconsciousness and helplessness
as well as the existing raw actor flags. Scout target-specific blindsight and
the blindsense/blindsight query stop functioning while the scout is natively
unconscious. Visual Hide observers cannot roll Spot while nonlethal damage
renders them unconscious. Common feint/aura-range condition refresh also
recognizes the source's derived unconsciousness. These consumers follow
current nonlethal wounds and HP, so healing removes only that derived cause;
independent raw flags and spell conditions remain effective. Broader direct
actor-flag consumers and automatic incoming nonlethal damage integration remain
boundaries. Sources: SRD Unconscious, Evasion and Nonlethal Damage, CAd p.13.
No tests, compilation checks or audits were run.

Unverified implementation continuation — nonlethal conditions and action limits:
native condition queries now derive unconscious/helpless when recorded
nonlethal damage exceeds current HP and staggered when positive nonlethal
damage equals current HP. These are computed from current wounds/HP rather
than writing an irreversible unconscious flag, so fast healing can remove the
nonlethal cause without clearing independent unconsciousness sources. The
ordinary action capability guard rejects derived unconsciousness; shared
action spending limits staggered actors to one standard or move action and
rejects full-round actions. Tracking is required for staggered action limits.
Direct actor-flag consumers, incoming attack defenses, automatic nonlethal
damage registration and other healing-system synchronization remain boundaries.
Source: SRD Nonlethal Damage and Staggered. No tests, compilation checks or
audits were run.

Unverified implementation continuation — Fiendish Resilience nonlethal priority:
typed sourced current nonlethal wound records and a web entry now preserve a
recipient's total and fast-healing-eligible subset without overwriting lethal
HP. Fiendish Resilience spends its one per-turn healing budget on eligible
nonlethal damage first; remaining budget heals eligible lethal HP only after
all nonlethal damage has been cleared. Ineligible nonlethal damage is not
bypassed to repair lethal wounds. Nonlethal immunity and bounded totals are
checked at registration. This replaces the prior nonlethal-first allocation
boundary, but automatic attack damage registration, staggering/unconsciousness
transitions and other healing systems' interactions remain incomplete and
require separate status synchronization. Sources: SRD Fast Healing and CAr
p.8. No tests, compilation checks or audits were run.

Unverified implementation continuation — Fiendish Resilience timing:
the existing once-per-actual-turn fast-healing operation now rejects use after
the turn's recorded standard/move/swift, SR-lowering, charge or run actions.
This prevents delaying a start-of-turn benefit to heal wounds taken after
acting during that turn. Activation also rejects dazed/stunned/paralyzed
casters and records that this separate free action ends an active commune.
The existing once-daily activation, two-minute expiry, 1/2/5 rates and
per-turn last-use marker remain. Unrecorded/external actions, exact ordering
against all other start-of-turn events, nonlethal-first healing and automatic
eligible-wound classification remain boundaries. Source: CAr p.8 and SRD
Fast Healing's beginning-of-turn trigger. No tests, compilation checks or
audits were run.

Unverified implementation continuation — Eldritch Blast mixed concealment:
the native ranged-touch Eldritch Blast path now uses the same shared
concealment calculation as ordinary single rays, with separate visual and
nonvisual/unclassified components. The visual component is negated only by
current functioning target-specific Scout blindsight; independent nonvisual
chance survives and the highest remaining chance is rolled once. The blast
form exposes both inputs and old callers retain unclassified concealment.
Essence, critical, incorporeal, SR and damage resolution stay on their existing
paths. Area/cone shapes, other physical ranged attacks and automatic source
classification remain separate incomplete components. Sources: CAr pp.7–8,
CAd p.13 and SRD concealment/blindsight rules. No tests, compilation checks
or audits were run.

Unverified implementation continuation — mixed ray concealment:
single-ray delivery now accepts independent bounded visual and
nonvisual/unclassified concealment components. Active target-specific Scout
blindsight removes only the visual component; the final miss chance is the
highest remaining component, also including the attacker's ordinary blindness
when not countered by blindsight. One concealment percentile is used, with
incorporeal defense kept separate. Existing public entry points preserve their
prior unclassified/visual semantics; new form submissions supply the two
components explicitly. This replaces the prior mixed-component boundary for
single rays. Other attack channels, automatic classification of every effect
and complete sensory state remain incomplete. Sources: SRD Concealment and
Blindsight, CAd p.13. No tests, compilation checks or audits were run.

Unverified implementation continuation — Scout blindsight and native rays:
single-ray delivery now accepts an explicit visual-concealment classification.
Current target-specific Scout blindsight removes that classified visual miss
chance and the attacker's blindness concealment. Unclassified concealment is
preserved by the compatibility entry point, so Ki Dodge and other nonvisual
miss chances are not silently erased. The form distinguishes these inputs.
The attack still requires the existing range, path, plane and native delivery
gates; this is not permission to shoot through solid barriers. Blindsense
continues to locate without negating concealment. Mixed visual/nonvisual
concealment decomposition, other ranged channels and complete perception
state remain boundaries. Sources: CAd p.13 and SRD Blindsight and Blindsense.
No tests, compilation checks or audits were run.

Unverified implementation continuation — visual Hide observer eligibility:
the opposed Hide entry now rejects visual Spot rolls by dead, unconscious or
natively blinded observers. It also rejects cross-plane observation without
a separate sourced perception rule and current observer facts identifying
nonvisual perception. These are explicit unsupported/nonapplicable paths,
not automatic hiding successes: scent, blindsight and special planar sight
retain their own detection rules. Deafness alone does not prevent a visual
Spot check. The form explains this scope. Transparent barriers, total cover,
actual line of sight, invisibility modifiers and observer-specific senses
remain scene/perception integration boundaries. No tests, compilation checks
or audits were run.

Unverified implementation continuation — Scout/Ranger hiding checks:
a native opposed Hide/Spot operation and form now use the existing natural
terrain, Camouflage, Hide in Plain Sight and equipment eligibility gate before
resolving one registered observer. The derived Hide total includes the gate's
diversion penalty and an explicit 0/-5/-20 movement category. Opposed ties use
the higher total modifier; a tie in both total and modifier requires rerolling
both dice. Natural one/twenty do not decide the check automatically. This
replaces the prior check-only eligibility boundary for the opposed roll, but
does not persist unseen status, grant invisibility, alter targeting, execute
movement or implement sniping. Observer Spot modifiers, distance and special
senses remain sourced scene inputs. Source: CAd pp.12–13, SRD Hide and Using
Skills opposed checks. No tests, compilation checks or audits were run.

Unverified implementation continuation — Ghost Mind source matching:
the existing one-check-per-casting restriction remains. Ghost Mind records now
also preserve the original caster actor identity. Native spell defense requires
a record matching the exact spell, caster actor and frozen caster level, rather
than accepting any record with the same casting map key as permission to pass
the prerequisite. The same matched record determines prevention, and only for
the Scrying subschool. A mismatched record cannot silently turn a failed check
into permission to detect the ninja; a distinct source event must retain its
own casting identity. Legacy records default an absent caster actor to None,
matching only legacy castings with the same absent identity. This does not
implement unmodeled scrying sensors or targeted-versus-area outcomes beyond
the existing native delivery. Source: CAd p.8. No tests, compilation checks or
audits were run.

Unverified implementation continuation — Great Leap and Jump speed:
the shared skill-check resolver now adds Jump's current derived land-speed
modifier: minus six per complete ten feet below thirty, plus four per complete
ten feet above thirty. This uses the snapshot's current movement, including
native armor/load and other implemented speed changes, and is not installed
as a second unconditional skill bonus. Ninja's Great Leap query uses that
shared result and adds its existing single Run-equivalent four-point bonus;
having Run and Great Leap does not add that same benefit twice. Acrobatics
remains included in the native derived skill total. Other imported conditional
bonus provenance, nonland jump modes, full movement and landing consequences
remain boundaries. Source: [SRD Jump](https://www.d20srd.org/srd/skills/jump.htm)
and CAd p.7. No tests, compilation checks or audits were run.

Unverified implementation continuation — Ninja Speed Climb movement action:
the native Speed Climb resolver now spends one shared move action before its
Climb result and any integrated fall. Success, ordinary failure and a resolved
fall all preserve that action expenditure; invalid missing fall inputs still
return atomically without committing. Incapacitation checks include dazed,
stunned, bound and immobilized in addition to the existing paralysis/death
checks, using the effective movement context. This replaces the previous
instruction to record initiative expenditure separately; actual wall/grid
position, intermediate multi-action positioning and soft/water landings remain
boundaries. Great Leap's existing check-only query is not charged a second
movement action: it still does not execute a movement path. Acrobatics remains
part of the derived skill total. Source: CAd pp.7–8. No tests, compilation
checks or audits were run.

Unverified implementation continuation — Ninja expired invisibility state:
a shared lifecycle helper now removes an expired Invisible Ghost Step and its
stale observer facts, and removes expired Ki Dodge effect records. It runs on
common operation completion and aura/encounter refresh. Ghost activation also
normalizes a cloned state before checking for an existing ghost effect, so an
expired invisible record cannot require an otherwise unnecessary manual end
operation before reuse. Daily ki expenditure and action timestamps remain
unchanged. Ethereal Step and Ghost Walk are deliberately retained until their
Material return geometry and any shunting damage are resolved; expiry does not
teleport them into an assumed clear square. Suppression without expiry does not
refund or erase an Invisible Step whose duration may resume. Source: CAd
pp.7–8, one-round Ghost Step and Ki Dodge durations. No tests, compilation
checks or audits were run.

Unverified implementation continuation — Ninja ghost action expenditure:
Ghost Walk activation and voluntary early dismissal now spend the shared
standard action, including ordinary-action/post-teleport restrictions. Expired
or suppressed return remains automatic and does not spend an action. Ghost
Strike now spends its move action through the shared budget before committing
its existing one-ki next-attack window. This prevents recording both the move
power and a full-round attack/charge as though the power had no action cost.
Ghost Step retains its existing swift-action integration; original ki costs,
duration, planar return and shunting rules remain separate. Legacy encounters
without an initialized action ledger still rely on explicit action-availability
facts. Source: Complete Adventurer pp.7–8. No tests, compilation checks or
audits were run.

Unverified implementation continuation — sourced rally binding integrity:
fear ability registration now rejects condition bindings from multiple casting
sources and bindings already owned by another active rally record. Retrying a
bound record requires at least one matching current unexpired native fear
condition, so stale registration metadata cannot authorize expenditure against
an effect already removed. Empty bindings still explicitly represent externally
tracked effects; their current status depends on the supplied expiry and ended
facts. This does not certify automatic registration, stolen ownership or
external consequence synchronization. No tests, compilation checks or audits
were run.

Dragon 353 source access continuation: a fresh request to the publisher's
historical General Discussion archive (page 12) did not yield the discussion
body; the direct archive route returned HTTP 404. Search indexing alone still
does not establish the proposed errata's authorial or editorial authority.
The original article and correction text remain required before enabling the
five Spellthief substitutions. This local source limitation does not block
implementation of independently sourced class abilities elsewhere in scope.

Unverified implementation continuation — Impetuous Endurance and Lucky retries:
the new Knight retry paths already route final saves through the shared
natural-1 exception for Knight 17; a one still must meet the DC and natural
twenty still succeeds. Bond of Loyalty now additionally consumes an explicitly
queued Swashbuckler Lucky replacement for its exact native/external source,
actual turn and current time. The original save is evaluated first; success
does not spend Lucky, while failure uses the mandatory replacement and spends
the shared daily use. Challenge expenditure remains one regardless of either
die's result. A dedicated queue operation and form require both acquired
features and an unused save queue. Native source eligibility is still finally
validated by the actual loyalty operation; queueing is not permission to retry
an otherwise invalid effect. Other external save paths remain incomplete.
Sources: PHB II pp.27–28 and Complete Warrior pp.11–12. No tests, compilation
checks or audits were run.

Unverified implementation continuation — Call to Battle fear abilities:
typed sourced fear records and forms now preserve recipient, original save/DC,
expiry and optional native condition-to-casting bindings for nonspell effects
whose original successful save negates them. Registration grants no retry or
resource. The retry spends one swift action and shared challenge use on either
result, adds positive Knight Charisma and uses effective fear saving throws.
Success ends the selected record and removes only still-matching bound native
shaken/panicked conditions. Source casting identities protect against stale key
reuse. Independent conditions remain intact. Empty bindings explicitly mean
external consequences, which must be synchronized with the external source
tracker. Nonnegating ability outcomes, automatic event registration, stolen
ownership and independent external save modifiers remain boundaries. Source:
PHB II p.26. No tests, compilation checks or audits were run.

Unverified implementation continuation — Bond of Loyalty Fear outcome:
Bond of Loyalty now accepts the specific Fear spell's partial successful save
when its current native condition on self is panicked or shaken. A shared
source/recipient transition implements both this retry and Call to Battle:
panic becomes one-round shaken with the frozen duration multiplier; already
shaken duration cannot be extended. Other sources and recipients remain intact.
Negating saves continue to use source-aware effect termination. Other partial
outcomes, temporarily stolen fear condition ownership and external effects
remain boundaries. Source: PHB II p.27 and SRD Fear's Will-success rule. No
tests, compilation checks or audits were run.

Unverified implementation continuation — Bond of Loyalty save and lifecycle:
the retry now uses the shared effective save bonus (including native dynamic
save contexts) before its source-specific adjustments. A successful native
negating retry invokes source/recipient cleanup rather than deleting only
visible conditions, preventing a temporarily stolen effect from returning to
the same original recipient after the retry ended it. Independent recipients
remain intact. With actual-turn tracking initialized, use requires an open own
turn and records its identity to enforce one free-action retry per turn even
if seconds advance; legacy untracked scenes retain the six-second interval.
The operation still permits action control by the effect being retried and
spends one daily challenge on either save result. Performing this separate
free action also ends an active dragon commune. Off-turn exceptions, partial
successful-save transitions and external effect consequences remain boundaries.
Source: PHB II p.27. No tests, compilation checks or audits were run.

Unverified implementation continuation — Call to Battle and Fear partial saves:
the native retry now supports the specific Fear spell's Will-success outcome.
A successful retry changes only the selected casting's current native panicked
condition on the recipient to shaken for one round, applying the frozen
duration multiplier. An already shaken result cannot have its duration extended
by this operation. Other sources and recipients remain unchanged. The engine
requires a current panicked/shaken native condition for this path and does not
mistake Fear's partial save for negation or invent a generic Partial save enum
that existing spell delivery cannot execute. Other partially saved fear spells,
stolen condition ownership and external fear ability transitions remain
boundaries. Source: [SRD Fear](https://www.d20srd.org/srd/spells/fear.htm),
applied through PHB II p.26's original successful-save outcome rule. No tests,
compilation checks or audits were run.

Unverified implementation continuation — Call to Battle native fear spells:
a native operation and web form now grant another living registered ally a
retry against an ongoing Fear-descriptor spell whose original save negates
the effect. The original save kind/DC are retained, positive Knight Charisma
is added, and existing effective fear-save, source-specific class and nature
save adjustments apply. One shared swift action and daily challenge use are
spent on success or failure. Success ends only the selected casting's effects
on that ally through source-aware cleanup, preserving unrelated effects and
other recipients. Eligibility requires lawful Knight 8. No numeric range is
invented. Partial-save outcomes, external fear abilities, perception details
and automatic effect selection remain implementation boundaries. Source:
PHB II printed p.26, Call to Battle. No tests, compilation checks or audits ran.

Unverified implementation continuation — challenge hearing and fear immunity:
Daunting Challenge now queries the shared MindAffecting immunity helper,
covering registered native body/immunity facts rather than only an undead
special case. Explicit fear immunity and Paladin fear immunity still apply.
An issued attempt still consumes its daily challenge and target attempt when
the otherwise eligible recipient is immune. Test of Mettle and Daunting
Challenge hearing checks now also reject native deafened/deaf conditions even
if the stored tactical hears flag is true. Test of Mettle is not automatically
classified as mind-affecting merely from the word compelled; an authoritative
classification or explicit sourced ruling remains a boundary. No speculative
universal mind-immunity gate was added to Fighting Challenge either. Source:
PHB II pp.25–27 and the [SRD Fear rule](https://www.d20srd.org/srd/specialAbilities.htm#fear),
which classifies fear attacks as mind-affecting fear effects. No tests,
compilation checks or audits were run.

Unverified implementation continuation — Knight challenge duration lifecycle:
ordinary challenge duration now converts a positive resolved round count with
checked arithmetic, and all challenge expiry timestamps check overflow. The
condition-duration conversion also rejects values outside its native u32
storage instead of truncating. Fighting Challenge and Test of Mettle expiry
cleanup now uses one shared helper from both explicit time advancement and
common operation completion; expiry does not reset their daily expenditure or
per-target attempt history. Daunting Challenge still requires the explicit
duration ruling because the printed feature supplies no duration. Native
compulsion behavior, alternative time mutation paths and full condition-source
lifecycle coverage remain separate incomplete components. No tests,
compilation checks or audits were run.

Unverified implementation continuation — Knight challenge swift actions:
Fighting Challenge, Test of Mettle and Daunting Challenge now spend the shared
actual-turn swift action once per issued challenge, including attempts with no
eligible targets or successful target saves. This enforces existing immediate
action debt and prevents a second swift challenge in the same turn. These
paths require initialized turn tracking and a capable conscious knight; they
do not incorrectly demand an unused standard action. The daily allowance plus
earned extra challenge now checks overflow. Fighting Challenge rejects self
and another-plane targets; area challenges filter other planes. Test of Mettle
now also checks the registered hearing fact, alongside Daunting Challenge's
existing hearing requirement. These changes preserve shared daily expenditure
and native per-target daily limits. Source: PHB II printed pp.25–27. Remaining
perception, silence, compulsion movement and challenge lifecycle boundaries
are unchanged. No tests, compilation checks or audits were run.

Unverified implementation continuation — Dragon Shaman breath action:
the native breath template now spends one shared standard action for the whole
area, including an empty area or immune recipients, and checks the ordinary
action gate before resolving. The registered user must be conscious and not
fascinated. Template recipients must share the origin's plane in addition to
the existing range, shape and line-of-effect checks. Recharge timestamp
addition now checks overflow. Action and cooldown changes are committed only
with the atomic successful resolution; missing required recipient rolls remain
input errors. This also connects breath use to commune interruption through
the common action helper. Existing cardinal-only geometry, five-foot origin,
three-dimensional placement and actual-turn versus elapsed-time recharge
ordering remain boundaries. Source: PHB II printed pp.13–14. No tests,
compilation checks or audits were run.

Unverified implementation continuation — noninjury commune distractions:
a typed native distraction operation and form now derive Concentration DCs
for vigorous motion (15), violent motion (20), nonmagical wind/rain (10),
wind/debris (15), grappling/pinning (25), entanglement (15), and a distracting
spell (its actual or hypothetical save DC + 5). These use Commune's equivalent
fifth spell level where applicable; entanglement retains its fixed DC. Each
event records a unique supplied source, time, kind, die, total, DC and result;
the same source cannot be checked again. Failure ends the session. This path
only accepts active, continuously maintained casting before ready_at and spends
no separate action. Spell-like use has no somatic/material constraints, so the
grappling check does not import ordinary Commune's component requirements.
Automatic detection/queuing from environmental and incoming nondamage spell
events is still pending; callers must identify each real distraction and use
the spell category for magical weather. Source:
[SRD casting Concentration](https://www.d20srd.org/srd/magicOverview/castingSpells.htm#concentration).
No tests, compilation checks or audits were run.

Unverified implementation continuation — continuous commune casting:
sessions now track casting_maintained_until separately from the ten-minute
ready time. Initiation accounts for the first six-second full-round interval;
each further interval requires the native continuation operation at the next
six-second boundary and spends its full-round action through existing action
accounting. Continuation preserves the same session after charging the action,
does not restart cooldown and requires all prior injury checks to have passed.
Skipping an uncovered casting interval ends the session on common refresh;
answer recording also rejects incomplete casting independently of refresh.
The form exposes continuation and its deadline. This replaces the previous
per-round casting boundary. The engine still relies on actual turn tracking
for action exclusivity and explicit scene adjudication for distractions not
handled by native damage/actions. Legacy sessions with no continuation ledger
cannot silently become completed casts. Source: general long casting-time
rules and PHB II p.14's Commune equivalent. No tests, compilation checks or
audits were run.

Unverified implementation continuation — commune casting injury:
native shared HP damage during the ten-minute casting interval now appends
source-event injury records to the commune session. A native operation and web
form resolve each pending Concentration d20 using the derived skill total and
DC 10 + damage + the equivalent fifth-level Commune spell; continuous damage
uses half damage. The result, die and total remain recorded. Failure ends the
session without refund; pending checks prevent receiving answers. This applies
to casting injuries before ready_at, not an invented concentration-duration
requirement after the spell has completed. Direct HP mutations bypassing the
shared damage helper, final continuous-damage tick classification, other
distractions and per-round continuous casting remain boundaries. Source:
[SRD Casting Spells, Injury](https://www.d20srd.org/srd/magicOverview/castingSpells.htm#injury)
and Commune's fifth-level entry. No tests, compilation checks or audits ran.

Unverified implementation continuation — dragon commune interruption:
sessions now retain an explicit ending reason, with a native operation and web
form for voluntary cessation, interruption, pausing or discussion. Successful
shared standard, move, swift and immediate action expenditure ends an existing
commune; beginning a new commune creates its session after the initial action
is spent. The common feature-operation completion path ends expired sessions
or sessions whose registered caster is dead, unconscious or subject to native
dazed, stunned, paralyzed, nauseated or fascinated conditions. Answers and the
original cooldown remain recorded. Reaching the question limit records its own
ending reason. This closes part of the prior action/interruption boundary;
operations outside shared action accounting/completion, unnoticed discussion,
damage-triggered Concentration, continuing each casting round and exact failed
attempt cooldown adjudication remain pending. No tests, compilation checks or
audits were run.

Unverified implementation continuation — Commune with Dragon Spirit:
native persisted sessions and web forms now start the ability, enforce the
resolved question limit and seven-day timestamp cooldown, and open questioning
only after the ten-minute casting interval. A session lasts one round per
recorded caster Hit Die after casting, following the general spell-like caster
level rule where no other caster level is specified. Each bounded question and
GM-supplied answer is stored with its adjudication source; short phrase answers
are limited to five words. Exhausting the question count ends the session.
No material, focus or XP cost is charged. This is partial: the initial action
budget is charged, but the intervening continuous casting, interruption,
concentration and automatic ending on unrelated actions are not yet modeled;
the answer operation requires explicit uninterrupted-session confirmation.
Answers and the dragon spirit's knowledge remain GM adjudication. Cooldown is
recorded at initiation, including an interrupted attempt; precise interrupted
use handling remains part of the casting-lifecycle boundary. Sources: PHB II
printed p.14 and [SRD Commune](https://www.d20srd.org/srd/spells/commune.htm).
No tests, compilation checks or audits were run.

Unverified implementation continuation — Draconic Wings snapshot integration:
the movement snapshot now uses the same resolved-feature flight calculation
as the public query, without recursively evaluating a snapshot. Eligible
light/medium-load wing speed contributes to the fly mode by taking the maximum
with independent existing flight sources; heavy/overloaded wings add no speed
and do not erase another source. Missing carried-load facts produce a diagnostic.
The contribution occurs before the existing blindness movement reduction and
alongside independent Fell Flight processing. Good maneuverability remains
source-specific in the typed wings result; the aggregate speed map does not
assign that maneuverability to a faster independent flight source. This
replaces the earlier snapshot-integration boundary. Existing-wing replacement,
source choice and three-dimensional flight actions remain pending. No tests,
compilation checks or audits were run.

Unverified implementation continuation — Draconic Wings movement:
a native typed flight query derives the acquired class feature's 60-foot speed
or 40-foot medium-load speed from resolved feature values and explicitly
recorded carried load. It reports good maneuverability and blocks heavy or
overloaded winged flight under the general winged-flight load restriction.
Missing load facts do not silently become a light load. The class ability UI
shows the result and unresolved facts. This remains partial: the query is not
yet part of snapshot movement, three-dimensional travel, flight maneuvers,
other flight-source selection, or existing-wing replacement state. Source:
PHB II printed p.14 and the SRD Movement Modes flight rule. No tests,
compilation checks or audits were run.

Unverified implementation continuation — selective negative-level cures:
Touch of Vitality now supports explicit indices from the current revision's
energy-drain and timed negative-level vectors. The engine rejects duplicate,
missing, expired timed, wrong-recipient and count-mismatched selections before
spending an action or points. The form displays recipient, timed source and
expiry/save-due information; checked records determine the removal count.
Unselected levels and their parent effects remain intact. Existing count-only
callers preserve the prior ordered behavior. The web form's normal revision
gate protects these snapshot indices from stale submissions. This replaces
the earlier arbitrary-source-selection boundary; permanent level loss and
source-specific cure exceptions remain outside this path. No tests,
compilation checks or audits were run.

Unverified implementation continuation — Touch of Vitality living constructs:
the combined native operation now accepts registered LivingConstruct recipients.
Allocated HP healing has half effect, rounded down, while consuming the full
allocation. Ability recovery fields denote actual damage points restored;
their ordinary five-point cost doubles to ten so the supernatural healing has
half effect without fractional recovery. Condition and negative-level removal
are not HP or ability-damage healing and retain their original costs. The web
form explains these units. This replaces the earlier combined-operation living
construct exclusion; immunity and special creature exceptions still require
their corresponding native facts. Source: living construct subtype healing
rule, corroborated by the publisher's D&D 3.5 FAQ, update June 30, 2008, printed
p.13 (Dragon Shaman supernatural healing),
[primary FAQ mirror](https://files.spawningpool.net/docs/Vault2.0.-.TTRPG-Gamebooks/Dungeons%20%26%20Dragons%20%5Bmulti%5D/D%26D%203rd%20Edition/FAQ/3.5e%20Main%20FAQ.pdf).
No tests, compilation checks or audits were run.

Unverified implementation continuation — Touch of Vitality negative levels:
the combined operation and web form now accept a count of current negative
levels to remove at the resolved 20-point cost each, sharing the same standard
action and daily pool with all other selected cures. Selection cannot exceed
the recipient's live native negative-level count. Stored save-bearing energy
drain records are removed first, then unexpired timed negative levels, in their
existing order. Each removed level restores five current and maximum HP;
derived penalties and slot-capacity reductions follow the remaining records.
Source effects and their other levels remain active. Already expended spells,
permanent experience-level losses and death are not reversed. Existing APIs
delegate with zero negative-level recovery for compatibility. Arbitrary
per-source selection, living constructs and source-specific affliction
exceptions remain boundaries. Source: PHB II printed p.14, linked primary book.
No tests, compilation checks or audits were run.

Unverified implementation continuation — Touch of Vitality poison and disease:
the combined operation and form now accept poisoned (10 points) and diseased
(20 points) selections under the existing level-11 and single-action gates.
Poison removal closes both stages of existing recipient exposure records,
preserving their indices and history so subsequent stage requests cannot apply
the neutralized toxin again. New exposures remain independent. Disease removal
deletes recipient disease cases except those named in the existing special-cure
restriction registry; a diseased condition marker remains when such a case
survives. Existing damage, drain and blindness are not implicitly repaired;
they require separately selected recovery. This supernatural touch does not
borrow the Paladin spell-like ability's spell-resistance check or weekly pool.
Negative-level recovery, living constructs, source-specific reapplication and
unregistered special affliction exceptions remain implementation boundaries.
Rule source: PHB II printed p.14 (primary book linked below); the feature's
resolved 10/20-point costs are shared with the existing data declaration.
No tests, compilation checks or audits were run.

Unverified implementation continuation — Touch of Vitality ability damage:
the combined native operation and web form now accept positive recovery amounts
for each of the six abilities, charging the resolved five-point cost per actual
damage point. Recovery cannot exceed the recipient's stored ability damage and
does not remove permanent drain or temporary penalties. Constitution recovery
updates current and maximum HP through the recorded Constitution-loss ledger;
recovery of all zero scores clears native Ability Score Loss conditions and the
associated mental-score coma flag when HP permits. Recovery and optional HP
healing share the existing single action and daily-pool transaction. The older
condition-only API delegates with an empty recovery selection. Poison, disease,
negative levels, living constructs and other unconsciousness sources remain
boundaries. Source: PHB II printed p.14,
[primary book](https://files.spawningpool.net/docs/Vault2.0.-.TTRPG-Gamebooks/Dungeons%20%26%20Dragons%20%5Bmulti%5D/D%26D%203.5/Core/Player%27s%20Handbook%20II.pdf).
No tests, compilation checks or audits were run.

Unverified implementation continuation — PHB II p.14, Touch of Vitality:
the native combined-touch operation and web form spend one standard action
and debit healing plus selected condition costs from the existing shared
daily pool. The level-11 gate and per-condition 5/10/20-point costs come from
the resolved class feature data. Supported current native conditions are
dazed, fatigued, sickened, exhausted, nauseated, stunned, blinded and deafened.
The recipient must be a living, nondead willing touch target on the same plane;
self-targeting is supported. Undead and living constructs are not supported
by this combined operation. Native stored conditions and the mapped blinded,
nauseated, fatigued, sickened and stunned runtime records are removed, including
the self fatigue flag; source-specific continuous
reapplication remains a boundary. Ability damage, poison, disease and negative
levels still require dedicated cure integration. This is a partial execution
implementation, not completion of Touch of Vitality. Source: Player's Handbook
II, printed p.14 (primary book linked under Sources and editions).
No tests, compilation checks or audits were run for this continuation.

### Unverified Empty Body voluntary versus expired return continuation

Sources: [SRD Monk Empty Body](https://www.d20srd.org/srd/classes/monk.htm#emptyBody),
[Etherealness](https://www.d20srd.org/srd/spells/etherealness.htm) and inherited
[Ethereal Jaunt](https://www.d20srd.org/srd/spells/etherealJaunt.htm), dismissible
duration, material return and nearest-open-space shunting. Voluntary early
Empty Body termination now requires a capable conscious actor and records a
standard action. It respects existing ordinary-action expenditure and the
native post-Dimension-Door lock. The shunted voluntary-return wrapper reaches
the same one termination commit and does not charge another activation for
displacement or damage settlement.

Once the recorded duration has expired, materialization remains an automatic
mandatory result: no conscious-actor, available-action or post-teleport action
gate is added, and no standard action is consumed. Both paths retain the
existing rounds-used/reservation refund calculation and material-space checks.
English forms and result facts identify the distinction. Invalid destination,
occupied-space or dice input commits no partial voluntary action.

Remaining boundaries: supernatural suppression/forced return, complete
terrain geometry, exact start/end-turn expiration ordering, source-specific
reduced ending actions and broader ethereal movement/perception execution.
No tests, compilation checks or implementation audit were run.

### Unverified actual-turn post-teleport action lock continuation

Sources: [Dimension Door](https://www.d20srd.org/srd/spells/dimensionDoor.htm),
no further actions until the user's next turn, inherited by native Monk
Abundant Step. The native Abundant Step commit now records the current actual
own-turn identity alongside its legacy six-second fallback. General action
capability, standard/move/swift/immediate expenditure and opportunity attacks
consult one shared post-teleport guard. A tracked lock persists through the
rest of the own turn and its following off-turn interval even if encounter
seconds advance; beginning the next actual own turn releases it even when
six seconds have not yet elapsed. Passengers do not acquire the caster's lock.

Legacy operations without a recorded turn identity still use the existing
seconds-based fallback. The action lock does not prevent passive damage,
expiration, saving throws or automatic arrival/shunting settlement, and it
does not refund the attempted teleport's standard action or daily use. English
turn tracking displays the stored identity and its actual-turn release rule.

Remaining boundaries: native ordinary Dimension Door spell delivery beyond
the existing class teleport path, legacy timeline migration, explicit rules
that override the no-actions clause and free/action entry points bypassing
the general capability guard. This change does not implement all teleport
spells or a complete initiative scheduler. No tests, compilation checks or
implementation audit were run.

### Unverified Monk teleportation and ethereal activation action continuation

Sources: [SRD Monk](https://www.d20srd.org/srd/classes/monk.htm), Abundant Step
and Empty Body; [Dimension Door](https://www.d20srd.org/srd/spells/dimensionDoor.htm),
standard casting and post-use action lock; supernatural default activation.
The shared native Abundant Step commit now checks general capability,
attention and supported ordinary-action availability, then records a standard
action alongside its daily use. Self-only, clear-arrival and passenger-group
wrappers all reach that one commit, so shunting, failed arrival or a blocked
Dimensional Anchor attempt do not refund the executed action or charge a
second activation. Invalid destination/passenger/dice input remains atomic.

Empty Body activation likewise records its standard supernatural action before
reserving daily rounds and entering the Ethereal override. No ordinary move,
another standard action or a preceding full-round action is silently refunded.
Automatic return/materialization and existing reserved-round accounting remain
separate from activation; this change does not charge another activation for
their resolution. English result facts identify both action costs.

Remaining boundaries: complete SLA disruption/provocation for Abundant Step,
supernatural suppression, actual-own-turn scheduling of Dimension Door's
existing seconds-based post-use lock, voluntary Empty Body ending action and
all materialization/extra-action ordering. No tests, compilation checks or
implementation audit were run.

### Unverified Monk Wholeness of Body action continuation

Sources: [SRD Monk Wholeness of Body](https://www.d20srd.org/srd/classes/monk.htm#wholenessOfBody)
and [SRD supernatural abilities](https://www.d20srd.org/srd/specialAbilities.htm#supernaturalAbilities),
default standard activation without provoking. The native feature-resolution
entry now records the actual-own-turn standard action before self-healing.
It rejects another recipient and a previously consumed standard/full-round
action, while retaining the existing independently split daily healing-point
pool and HP restoration path. No spell slot, armor or load restriction is
invented. Invalid amount, unsupported body or insufficient resource input
returns no committed action/resource change through the atomic result path.

The Core I rule-row boundary now identifies this native action behavior and
retains partial/unverified status. Remaining boundaries include supernatural
suppression, all body-type healing interactions, restricted-action/extra-action
rules and the broader encounter scheduler. No tests, compilation checks or
implementation audit were run.

### Unverified shared-delivery use-time proximity continuation

Sources: [SRD Druid Share Spells](https://www.d20srd.org/srd/classes/druid.htm#shareSpells)
and [SRD Paladin Share Spells](https://www.d20srd.org/srd/classes/paladin.htm#shareSpells),
continuing five-foot sharing and terminal range loss. A common native sharing
predicate now checks the recipient link's ended state, actual actor positions,
plane and, for the bound special mount, recorded calling presence/expiry.
Personal-Instead delivery remains outside the continuing-distance restriction.

Native delivered-spell resolution checks this predicate before target defense
or effect resolution. An already ended or currently broken shared delivery
returns a committed unsuccessful result with link cleanup; it does not roll
saves, apply effects/HP changes or refund the original casting. Native Shield
and common condition queries also ignore currently broken shared copies even
when a legacy position update has not yet run common refresh. The same
predicate drives persistent link termination during ordinary refresh, avoiding
different range rules at delivery and cleanup. One copy's loss remains local.

Remaining boundaries: all direct effect readers outside these query paths,
legacy movement excursions that leave and return without any native operation
observing the out-of-range position, effects on absent recipients and complete
whole-spell dismissal propagation. Read-only queries suppress a currently
invalid benefit but cannot reconstruct an unrecorded past excursion; native
refresh or delivery persists the terminal link state. No tests, compilation
checks or implementation audit were run.

### Unverified simultaneous companion and mount sharing continuation

Sources: [SRD Druid Share Spells](https://www.d20srd.org/srd/classes/druid.htm#shareSpells)
and [SRD Paladin Share Spells](https://www.d20srd.org/srd/classes/paladin.htm#shareSpells).
A native simultaneous Share Self operation now validates an active sourced
animal companion and currently called special mount with distinct actor IDs.
Each must satisfy its own source eligibility, five-foot initial distance,
same-plane and willing/line-of-effect requirements. The operation casts once
on self and records two source-bound recipient deliveries. Slot, components,
XP and standard/full-round/swift expenditure occur only in the original
casting, not again for the second recipient.

Both copies retain the original casting identity as their sharing source,
frozen spell parameters and independent recipient defense outcomes. Continuing
distance links terminate separately, so one recipient leaving range does not
erase the other's copy. English casting controls now permit selecting Share
Self for both recipients; Personal Instead remains a single-recipient mode
because it replaces the self target. Invalid recipient combinations return no
committed casting or costs.

Remaining boundaries: additional familiar/multiple-companion sources, full
self-target spell profile coverage, explicit whole-spell dismissal propagation,
cross-copy special ending consequences and effects on absent recipients. No
tests, compilation checks or implementation audit were run.

### Unverified instantaneous-source and curse dispel eligibility continuation

Sources: [SRD Dispel Magic](https://www.d20srd.org/srd/spells/dispelMagic.htm),
instantaneous effects cannot be dispelled;
[Bestow Curse](https://www.d20srd.org/srd/spells/bestowCurse.htm), ordinary
dispel immunity; and
[Greater Dispel Magic](https://www.d20srd.org/srd/spells/dispelMagicGreater.htm),
the additional chance against effects removable by Remove Curse. Native
single-creature dispel processing now excludes candidates whose known spell
profile explicitly identifies an instantaneous source. Persisting results of
instantaneous magic are not treated as ongoing effects merely because a
condition record remains. No roll is requested for such excluded candidates.

Bestow Curse is rejected by ordinary dispelling before checking original
caster identity, so automatic own-caster success does not bypass immunity.
The native Greater Dispel Magic source is distinguished explicitly and may
attempt the normal dispel check against Bestow Curse under its remove-curse
exception. A higher maximum dispel bonus on an unrelated spell or invocation
does not silently grant that exception. Spellthief's separate ordinary-dispel
eligibility for Steal Spell Effect remains unchanged by the greater spell.

Remaining boundaries: other remove-curse-removable effects and dispel-immune
spell exceptions, missing/unknown source profiles, permanent effects with
special caster-level limitations, individual-spell/area targeting, counterspell
and magic-item modes. The known Bestow Curse eligibility path is not proof of
complete curse execution or removal. No tests, compilation checks or
implementation audit were run.

### Unverified targeted dispel iteration and own-caster success continuation

Source: [SRD Dispel Magic](https://www.d20srd.org/srd/spells/dispelMagic.htm),
Targeted Dispel. The native single-creature dispel delivery now processes all
registered ongoing candidates instead of stopping at the first success. Each
non-own candidate still requires its own d20 and capped caster-level check;
failure leaves that candidate intact and does not skip later candidates.
This is targeted-creature iteration, not the area-dispel first-success rule.

Own-caster candidates automatically succeed without requesting a d20 or
applying the caster-level check cap. Identity is taken from the actual frozen
caster actor, falling back to a source-bound SLA actor when appropriate, not
from recipient identity. Native sustained self Warlock invocations also
retain their original self attribution. Shared deliveries keep original
caster attribution, so sharing does not turn them into another caster's
effects. Successful removal retains the recipient-specific termination/theft
cleanup introduced previously; casting costs remain those of the dispel.

Remaining boundaries: explicit individual-spell and area-dispel targeting,
complete candidate eligibility including dispel-immune spell exceptions,
instantaneous effects, carried magic items, counterspelling, persistent area
origins and source-specific ending consequences. This continuation does not
certify every Dispel Magic mode or all spell profiles. No tests, compilation
checks or implementation audit were run.

### Unverified shared-copy termination and dispel cleanup continuation

Sources: [SRD Dispel Magic](https://www.d20srd.org/srd/spells/dispelMagic.htm),
successful dispelling ends an ongoing effect, and
[SRD Paladin Share Spells](https://www.d20srd.org/srd/classes/paladin.htm#shareSpells),
recipient sharing and continuing proximity. Successful native dispel effect
removal now uses the common source/recipient termination helper instead of
only deleting currently materialized conditions and stench. The helper also
cancels matching temporary theft records and borrowed conditions, preventing
ended original effects from being restored by a later theft expiration.

When the terminated source/recipient is a native companion or mount sharing
copy, its sharing record and delivery event are marked ended. This prevents
that terminated recipient copy from remaining eligible for delivery while
preserving the master's and other recipient copies. Existing distance-break
cleanup, later restored-SR rejection and supported source-bound dismissal
paths use the same recipient termination mechanism. This is recipient-local
cleanup; it does not infer whole-family termination merely from an unrelated
held-touch charge's exhausted `ended` flag.

Remaining boundaries: complete targeted/area dispel selection and all-success
iteration semantics, automatic success against one's own spells, explicit
whole-shared-spell dismissal and cross-copy propagation, stolen-copy targeting,
and spells whose ending has additional source-specific consequences. The
existing native dispel consumer still stops after its first successful
candidate; this change does not certify complete Dispel Magic behavior.
No tests, compilation checks or implementation audit were run.

### Unverified mount Share Spells continuation

Source: [SRD Paladin Share Spells](https://www.d20srd.org/srd/classes/paladin.htm#shareSpells).
A native mount-specific casting entry now requires the active Paladin's
currently called, living bound mount and uses the existing source-bound native
sharing lifecycle. Supported modes are casting on self and sharing within
five feet, or delivering a Personal spell to the willing mount by touch
instead. Any supported native spellcasting track of the master may supply the
spell; SLA/invocation activation does not enter this path. Ordinary spell
resources and effective casting action are paid once. The mount delivery
waives creature-type exclusion, not its remaining save/SR or effect rules.

Shared continuing effects retain the five-foot/same-plane link; a broken link
ends permanently even after return. Mount presence refresh now precedes
shared-spell refresh at common operation completion, so dismissal/death/expiry
can terminate a distance-limited copy in that same completion. Personal-Instead
delivery does not receive that continuing proximity restriction. English
casting forms expose the mount modes and reject simultaneous animal-companion
and mount selection in this operation. Native tapestry/dormant storage cannot
silently combine with this delivery path.

Remaining boundaries: simultaneously sharing with multiple eligible companions,
all self-target spell profiles and their delivery details, cross-copy dispel
and dismissal propagation, effects on an absent mount, legacy commits missing
presence/link refresh, and remaining mount progression/abilities. Source-bound
casting copies are not proof that every copied spell effect is executable.
No tests, compilation checks or implementation audit were run.

### Unverified affliction shared-save integration continuation

Sources: [SRD Paladin Share Saving Throws](https://www.d20srd.org/srd/classes/paladin.htm#shareSavingThrows)
and [SRD afflictions](https://www.d20srd.org/srd/specialAbilities.htm#disease).
The disease/energy-drain Fortitude helper now takes the engine and constructs
an effective context from the current working encounter state. Disease
infection, daily disease saves, disease-specific secondary saves and permanent
negative-level saving throws therefore receive the mount's sourced higher
base-save component through the same native path as other supported saves.
The old local Constitution/negative-level/knight adjustments are replaced by
that shared calculation, avoiding double application. Existing disease-only
conditional bonuses are added once afterward; immunity, incubation, damage,
success streak and level-loss outcomes retain their own source rules.

The native initial/secondary poison ability-damage stage already called the
effective-save helper, so it inherits mount shared-base calculation without
another toxin-specific bonus or duplicate code path. Its source-bound Lucky
self-save window does not transfer to an external mount. Explicit manually
resolved saves are still external facts rather than proof of native execution.

Remaining boundaries: legacy save consumers outside these helpers, automatic
mount base-save generation and rebuilding after own level loss, complete mount
ability integration and other source-specific affliction effects. No tests,
compilation checks or implementation audit were run.

### Unverified shared-save consumer integration continuation

Source: [SRD Paladin Share Saving Throws](https://www.d20srd.org/srd/classes/paladin.htm#shareSavingThrows).
Additional native consumers now use the engine's effective-save path rather
than raw scene totals: common melee massive damage, incoming weapon damage
and shield-ally damage, vitality saving throws and massive damage, supported
spell-damage massive saves, breath-damage massive saves, falling HP damage,
Stunning Fist, Quivering Palm and stench exposure. Existing roll/DC, immunity,
damage and outcome rules remain their respective consumers' responsibility;
this change supplies the correct sourced save components at that decision.

A corresponding effective fear-save entry preserves existing fear immunity
and nonstacking morale logic while supplying mount shared-base adjustments.
Native fear auras, Daunting Challenge and Frightful Blast use that entry.
Supported Bard Fascinate/Suggestion Will-save consumers also use effective
save bonuses. The read-only contexts preserve the source scene totals and do
not permanently add shared bonuses after repeated saves. Master extra save
bonuses still do not transfer; only the sourced higher base component does.

Remaining boundaries include poison/disease and other affliction consumers
that maintain their own save calculation, external manually resolved saves,
automatic mount growth/base provenance and remaining mount abilities. This
consumer list does not certify all class or encounter save paths. No tests,
compilation checks or implementation audit were run.

### Unverified mount Share Saving Throws continuation

Source: [SRD Paladin Share Saving Throws](https://www.d20srd.org/srd/classes/paladin.htm#shareSavingThrows).
The bound mount can now record sourced own base Fortitude/Reflex/Will and the
base components already included in its entered scene totals. Native spell
defense queries and the shared engine effective-save/effective-save-bonus
paths replace only those base components with the higher of the mount's own
base and the master's class-derived base. Master base saves use the native
class/gestalt progression derivation, not displayed final saving throws.
The mount's own ability modifiers and other entered bonuses remain intact;
master Divine Grace, resistance, feats and conditional bonuses are not copied.

The calculation can remove an older, higher included shared base after master
progression changes rather than only adding positive deltas. It operates on
read-only effective contexts, so repeated queries do not permanently add the
same bonus to saved scene values. The feature applies only to the currently
called, living bound mount of an active Paladin. Missing base provenance is
left unimplemented rather than guessing a base by subtracting ability scores
from an unexplained total. English forms collect all six base components and
their source, without spending an action or changing the creature's HP.

Remaining boundaries: direct save consumers bypassing engine effective-save
or native spell-defense queries, automatic mount growth/base-save generation,
level-loss rebuilding of the mount's own base provenance and template/racial
base-save treatment outside existing class progression. Share Spells, improved
speed, Command and other mount ability execution remain unfinished. No tests,
compilation checks or implementation audit were run.

### Unverified special mount type and defenses continuation

Source: [SRD Paladin's Mount](https://www.d20srd.org/srd/classes/paladin.htm#thePaladinsMount),
type-dependent effects, Improved Evasion and the level-15 Spell Resistance
grant. Calling and active-presence refresh now classify the mount's scene
creature type as `magical_beast`; this does not rebuild its HD, BAB, saves,
skills or feats using magical-beast progression. Those retain the sourced
animal-derived profile. The shared native protection query supplies Improved
Evasion for the currently called bound mount, without importing a Monk/Rogue
armor restriction. Existing helpless/paralyzed/unconscious checks in the
evasion pipeline remain in force.

At actual Paladin 15+, the native spell-defense query supplies mount SR equal
to effective master Paladin level + 5 (current negative levels reduce the
calculated level, not the actual acquisition threshold). Independent SR uses
the higher value, then the existing source-bound Spellthief SR-theft adjustment
applies. This feeds supported spell resistance checks without permanently
overwriting entered external defenses. Absent, expired, dead or inactive
Paladin mounts do not receive these derived protection grants. English UI
distinguishes these native grants from profile-based growth statistics.

Remaining boundaries: complete mount growth synchronization, Share Saving
Throws, Share Spells, empathic link, improved speed and Command execution,
source-specific suppression and legacy commits bypassing presence refresh.
External defense facts may independently include their own grants; those are
not erased by this source-specific derivation. No tests, compilation checks
or implementation audit were run.

### Unverified direct mount death and recall-history continuation

Sources: [SRD Paladin Special Mount](https://www.d20srd.org/srd/classes/paladin.htm#specialMount),
including the waiting restriction even after restoration from death, and
[SRD Monk Quivering Palm](https://www.d20srd.org/srd/classes/monk.htm#quiveringPalm).
Native Quivering Palm death now captures the mount's current event time,
actual Paladin level and gear-drop manifest before common completion removes
scene presence. Native permanent negative-level resolution likewise captures
external mount death from losing its last Hit Die and explicitly refreshes
presence in its direct character-result commit. Successful saves do not create
a death record.

Mount binding, recall and release now all consult persistent death history for
the thirty-day/new-Paladin-level waiting rule. Updating the stored actor to a
living state cannot bypass the recorded wait through a living-mount release
or another binding. Eligibility does not erase the independent thirty-day
attack/weapon-damage penalty or refund the daily calling resource. This is a
recall restriction, not an implementation of resurrection itself.

Remaining boundaries: other direct death-effect sources, full resurrection
and repeated-death identity tracking, proof of historically gained Paladin
levels after later level loss, cross-encounter clocks, actual dropped-item
inventory and complete mount growth/ability integration. No tests, compilation
checks or implementation audit were run.

### Unverified non-HP mount death capture continuation

Sources: [SRD Paladin Special Mount](https://www.d20srd.org/srd/classes/paladin.htm#specialMount)
and [SRD special abilities](https://www.d20srd.org/srd/specialAbilities.htm),
ability loss and energy drain. Shared native ability damage now receives the
actual character context and captures mount death from Constitution zero or
resulting HP loss. Its current callers include native poison stages, Rogue
Crippling Strike and Swashbuckler critical ability damage. The native disease
damage/drain transition, persistent Enervating Touch rider and timed negative
level transition also capture death after their existing score/HP/HD checks.
STR/DEX zero or mental-score unconsciousness alone does not create a death
record. Existing immunity and saving-throw checks still resolve before capture.

Capture uses the same event's encounter time and actual Paladin level; it does
not infer death from elapsed duration or an unconscious flag. The common
source-bound record retains dropped gear and replacement/penalty history,
avoids duplicate capture and leaves the actor readable for same-event riders
until operation completion removes its presence. The English mount UI names
these newly supported automatic death sources.

Remaining boundaries: other direct death effects and permanent-level-loss
transitions, resurrection/repeated death, legacy mutation paths bypassing
capture or presence refresh, actual ground inventory and source-specific mount
abilities/progression. No tests, compilation checks or implementation audit
were run.

### Unverified mount death capture and touch-attack penalty continuation

Source: [SRD Paladin Special Mount](https://www.d20srd.org/srd/classes/paladin.htm#specialMount),
the thirty-day attack and weapon-damage penalty. The native held-touch spell
attack/critical-confirmation path and generic vitality touch attack now include
the existing -1 mount-death attack penalty. Spell damage and Lay on Hands
points are not reduced: they are not weapon damage rolls. Willing recipients
with no attack roll do not acquire a penalty or another roll.

Native encounter damage (including massive-damage death), dying-turn HP loss
and explicit encounter HP-state commits now capture a bound mount's first
death automatically at the current encounter second and actual Paladin level.
The capture stores source and dropped-gear manifest without requiring a later
manual event to reconstruct level/time. Duplicate capture of the same recorded
identity is ignored. Shared damage resolution leaves the dead actor available
to remaining same-event readers, while common operation completion removes
its scene presence and riding link. The direct HP-state and dying-turn commits
perform that presence refresh explicitly. Manual death recording remains for
uncaptured source-specific deaths and rejects an already captured identity.

Remaining boundaries: non-HP death sources (ability-zero, energy drain, death
effects and other direct mutations), repeated death after resurrection, legacy
commits bypassing common completion, physical ranged attacks, actual ground
inventory/gear effects and complete mount progression/ability synchronization.
No tests, compilation checks or implementation audit were run.

### Unverified special mount death and replacement continuation

Source: [SRD Paladin Special Mount](https://www.d20srd.org/srd/classes/paladin.htm#specialMount).
A source-bound actual-death transition now requires the current bound actor
to be dead, records the current encounter second and actual Paladin level,
removes any remaining scene/riding presence and transfers its descriptive gear
manifest into a persistent dropped-gear death record. The call operation cannot
resurrect the stored dead actor. Release of a dead mount requires its recorded
death and either thirty elapsed days or a strictly higher actual Paladin level;
an unrecorded death cannot be bypassed by release. A living mount must first be
dismissed before release. Release permits new binding without refunding the
daily call or erasing death history.

The thirty-day death penalty is independently derived from the death clock:
native common melee/natural attacks receive -1 attack and -1 ordinary weapon
damage, including critical confirmation and normal flat-damage multiplication.
Native single-ray spell and Eldritch Blast attack rolls receive -1 attack only,
not reduced spell damage. Gaining a replacement-qualifying level or binding a
replacement does not erase this timed penalty. English forms expose death
recording, release and historical dropped-gear manifests.

Remaining boundaries: automatic capture at every death-producing commit,
backdated deaths/level history and cross-encounter clocks, repeated death after
resurrection of the same identity, remaining attack consumers such as held
touch/vitality attacks and physical ranged weapons, actual ground inventory
and gear-effect transfers, and complete mount growth/ability integration. The
explicit death record must currently be made before advancing time or levels;
passive disappearance alone does not supply its source/time/level record.
No tests, compilation checks or implementation audit were run.

### Unverified special mount calling continuation

Source: [SRD Paladin Special Mount](https://www.d20srd.org/srd/classes/paladin.htm#specialMount).
A native source-bound special-mount record now preserves one registered living
allied actor profile and a descriptive gear manifest outside the scene. Calling
requires active Paladin 5, a clear nonoverlapping adjacent arrival, positive
recorded maximum HP, an unused daily call and a full-round action. It restores
current HP to the recorded maximum, preserves the bound identity/manifest,
places the creature on the Paladin's plane and expires after two hours per
Paladin level. Equivalent spell level is floor(Paladin level / 3), and calling
is identified as conjuration (calling). No automatic riding action is granted.

Voluntary dismissal uses the free-action path, removes the creature from scene
targets and clears an active riding link without refunding daily expenditure.
Common feature-result refresh also returns an expired, fallen-Paladin or dead
mount to its reserve record. A dead stored actor cannot be resurrected by
calling, and binding cannot overwrite an existing mount or reuse the native
animal companion's actor ID. Existing HP, defense and creature statistics are
profile inputs; registration does not claim to calculate or verify them.
English forms expose binding, calling and dismissal.

Remaining boundaries: death's thirty-day/new-level replacement eligibility and
attack/weapon-damage penalty, gear dropping and inventory transfers, mount
release/replacement, derived-stat growth synchronization, all mount-granted
abilities, activation disruption/provocation and antimagic, conditions such as
nonlethal unconsciousness, precise presence refresh in legacy direct commits,
and effects targeting an absent mount. The descriptive gear manifest does not
implement actual gear effects or movement. Death currently preserves a dead
reserve profile and prevents recall; it is not the completed death lifecycle.
No tests, compilation checks or implementation audit were run.

### Unverified Paladin vitality and disease action continuation

Source: [SRD Paladin](https://www.d20srd.org/srd/classes/paladin.htm), Lay on
Hands, Remove Disease and Special Mount. Native Lay on Hands now requires
current Charisma 12+, records its standard action on the tracked actual own
turn and delays healing-pool expenditure until after any required melee touch
hits. A missed undead touch returns the spent-action state with no healing
points spent, rather than refunding the whole action by returning the original
character state. Successful healing/damage still uses the existing daily pool
and native HP pipeline. This change is specific to the Paladin feature and
does not reinterpret other classes' point-based vitality resources.

Native Remove Disease now checks supported ordinary-action availability and
records a standard action along with its weekly use, including an executed
use that finds no removable disease. Existing disease-specific cure blocks,
already suffered damage/drain and recipient resistance rules remain intact.
Smite Evil remains a declaration attached to an existing normal melee attack,
not an extra standard action; declaration does not obtain another attack.

Special Mount has class summary and derived companion data but no executable
summon/dismiss transition in the inspected Paladin action path. Its full-round
calling, adjacent placement, daily call resource, HP/gear restoration, free
dismissal and death/replacement lifecycle remain missing and are not certified
by a data row. Other remaining boundaries include full vitality touch attack
modifiers/defenses, every positive-energy body interaction, restricted-action
turns and independent extra actions. No tests, compilation checks or
implementation audit were run.

### Unverified per-item Druid equipment evidence continuation

Sources: [SRD Druid equipment restriction](https://www.d20srd.org/srd/classes/druid.htm)
and [Ironwood](https://www.d20srd.org/srd/spells/ironwood.htm). Existing equipment
definitions do not establish reliable actual material or wear merely from an
inventory name. A new independent native per-item evidence record therefore
stores source, armor/shield category, actual metal/wood/other-nonmetal material
and current use. Core prohibition is derived from these explicit facts: worn
metal armor or an in-use nonwood shield triggers the lockout. Wood includes
functioning ironwood for this material rule; classification does not grant
armor/shield proficiency or bypass separate item restrictions.

Item identities are normalized for updates, so removing one offending item
does not remove another. Ending the last recorded item violation starts the
24-hour aftermath without shortening any existing deadline. The prior
aggregate scene-fact record remains independent and cannot clear per-item
evidence. The shared power guard consumes both evidence paths, including
Druid casting and transformation activations. The English UI lists item
evidence and its derived prohibition and supports explicit material/use
updates. It never treats unannotated inventory as worn or guesses material
from a display name. No inventory or equip action is performed by recording.

Remaining boundaries: automatic inventory/slot synchronization, material
spell expiry/dispel events, campaign-specific material exceptions, detailed
proficiency restrictions and existing ongoing supernatural effect behavior.
Ironwood ending needs updated actual-material evidence; its casting timeline
and duration are not implemented by this equipment record. No tests,
compilation checks or implementation audit were run.

### Unverified Druid prohibited-equipment lockout continuation

Source: [SRD Druid weapon and armor proficiency](https://www.d20srd.org/srd/classes/druid.htm),
prohibited armor/shield use prevents Druid spells and supernatural/spell-like
class ability use while equipped and for 24 hours afterward. Native state now
records ongoing prohibited-equipment use and the post-removal encounter-clock
deadline. Recording the end of all offending use starts a full 86,400-second
lockout; re-equipping and later removing offending equipment starts a fresh
deadline without shortening an existing one. No manual early-clear or daily
resource reset is provided. At the exact deadline, with no ongoing violation,
the time predicate permits power use without requiring another state mutation.

The lockout is consumed by native Druid casting preview/commit, Wild Shape
activation/form changes and voluntary reversion, and A Thousand Faces changes
and voluntary restoration. Blocked activations commit no action or resource
cost. Other casting tracks and extraordinary abilities are not disabled by
this Druid-specific guard. Already active shape attacks and automatic
expiration/death reversion do not acquire a new transformation activation.
An English UI records already resolved equipment transitions; it does not
grant a free don/doff action or change inventory.

Remaining boundaries: automatic equipment-material classification and worn
slot detection, wooden/ironwood and campaign exceptions, transfer between
encounter clocks, existing ongoing supernatural effect suppression and other
Druid supernatural/spell-like ability consumers. The actual prohibited-use
event remains an explicit scene fact; merely adding an inventory item does
not establish wear or a material violation. No tests, compilation checks or
implementation audit were run.

### Unverified Druid transformation action continuation

Sources: [SRD Druid](https://www.d20srd.org/srd/classes/druid.htm#wildShape),
Wild Shape's standard-action change and return without provoking;
[Disguise Self](https://www.d20srd.org/srd/spells/disguiseSelf.htm), the spell
referenced by A Thousand Faces; and the default supernatural-ability standard
action. Native Wild Shape activation, changing from an existing form and
voluntary reversion now record one actual-own-turn standard action. The
existing animal/plant and elemental daily pools remain separate; a new form
still spends its selected pool, while voluntary reversion refunds no use.
These paths cannot follow another recorded standard/full-round action and
leave the normal move portion available. Native expiration/death refresh
still restores geometry without requiring or consuming an action.

A Thousand Faces appearance changes and voluntary restoration now record a
standard action. Voluntary restoration requires the same conscious,
unfascinated Druid 13 natural-form context as activation; passive expiration
remains automatic. The existing physical-appearance scope, duration and
suppression outside natural form remain intact. English forms now distinguish
voluntary transformations from automatic reversion. Invalid form, resource or
appearance requests return no committed action expenditure.

Remaining boundaries include Druid prohibited-armor/shield supernatural lockout
and its 24-hour aftermath, antimagic/supernatural suppression, source-specific
extra/reduced transformation actions, transformation interaction with restraints
and precise expiry ordering. Other elemental abilities and unsupported form
profiles remain incomplete. No tests, compilation checks or implementation
audit were run.

### Unverified invocation and detection action expenditure continuation

Sources: Complete Arcane printed pp.7-8, standard invocation activation and
standard-action dismissal
([original book text](https://manuals.plus/m/4df1346131751b0af50f2a710941fcba0f88653149308b58b32273bc2d8d0078));
[SRD spell duration](https://www.d20srd.org/srd/magicOverview/spellDescriptions.htm),
standard-action concentration and dismissal. Native Warlock skill/luck/vision
invocations and Eldritch Blast activation now record the standard action on
the actual own turn. ASF/defensive/injury Concentration failure still spends
the attempted activation action; invalid input returns no committed state.
Later ray delivery, essence saves and damage resolution do not spend another
activation action. Sustained-invocation dismissal, ongoing blast-effect
dismissal and original-caster Shield dismissal each record their standard
action. Native self Brimstone extinguishing records a full-round action;
external recipients' explicit action facts do not consume self's ledger.

The shared Warlock/Spellthief Detect Magic activation now records its standard
action even when an executed activation fails, and each supported study round
records the standard action used to maintain concentration. Resulting action
records constrain subsequent supported attacks, casting, willing theft and
movement. Resolving a pending injury Concentration check, ending concentration,
ongoing acid/burning damage and passive effect expiry remain separate from
activation expenditure. Fiendish Resilience retains its source-specific free
action; supernatural suppression recording is not treated as an activation.

Remaining boundaries: other class activations and concentration abilities,
automatic concentration interruption by all incompatible actions, detection's
precise start-phase ordering, independent extra actions, item activation,
restricted-action turns and longer casting completion. The implementation is
not a complete encounter action scheduler. No tests, compilation checks or
implementation audit were run.

### Unverified independent attack action continuation

Sources: [SRD Actions in Combat](https://www.d20srd.org/srd/combat/actionsInCombat.htm),
standard attacks and full attacks; [SRD Monk](https://www.d20srd.org/srd/classes/monk.htm),
Flurry of Blows' full-attack requirement; and the natural-weapon attack rules in
[SRD Special Abilities](https://www.d20srd.org/srd/specialAbilities.htm).
The ordinary native melee entry point now records a standard action before
its supported attack resolves, including misses. The Wild Shape natural-only
routine records one standard action for its single-attack option or one full
round for its full-attack option. Monk mixed flurry records one full round
before resolving its sequence; omitting available attacks still forfeits them
without refunding the action. These paths use the current actual own-turn
ledger and cannot follow another recorded standard/full-round expenditure or
use a full attack after a recorded move. Their internal attack loops do not
charge a separate action per strike. Invalid requests return no committed
state, including partially processed multi-strike input rejected later.

Ordinary melee resolution was separated from its internal caller-funded
resolver. Provoked melee opportunity attacks and Rogue Opportunist now use the
internal resolver after their existing opportunity budget is spent, avoiding
both a second standard-action cost and the earlier ordinary-action guard's
incorrect rejection after a recorded standard/full-round action. Opportunist
retains its once-per-round limit and triggering-hit requirements. Native charge
and Arcane Channeling continue through their existing internal weapon resolver
and do not inherit another attack action charge.

Remaining boundaries: restricted-action turns, separately granted extra
actions, ordinary manufactured-weapon full attacks outside existing class
routines, additional natural attack sources, five-foot-step geometry and
off-turn ready-action execution. Legacy untracked encounters still require
external action adjudication. Other class abilities and item activation action
costs remain unfinished. No tests, compilation checks or implementation audit
were run.

### Unverified ordinary casting and combined channel action continuation

Sources: [SRD Actions in Combat](https://www.d20srd.org/srd/combat/actionsInCombat.htm),
standard/full-round casting and spontaneous metamagic, and Player's Handbook II
printed p.20, Arcane Channeling
([original book](https://files.spawningpool.net/docs/Vault2.0.-.TTRPG-Gamebooks/Dungeons%20%26%20Dragons%20%5Bmulti%5D/D%26D%203.5/Core/Player%27s%20Handbook%20II.pdf)).
The ordinary native class casting preview checks supported standard/full-round
availability against a temporary copy of the actual-turn ledger. Committed
ordinary casting and quiescent weaving storage record the same cost alongside
spell resources. Derived full-round costs from spontaneous standard-action
metamagic use both ordinary action portions. Swift/immediate actions retain
their own ledger and remain available after a standard/full-round expenditure
when otherwise legal. Delayed target delivery does not spend the cost again.

Duskblade Arcane Channeling now supplies an internal combined action override:
standard channeling costs one standard action, full-attack channeling costs one
full-round action, and the weapon attacks do not separately charge the casting
cost. The override is unavailable in user casting requests and does not turn a
swift/immediate source spell into an additional swift/immediate expenditure.
In tracked encounters, full-attack continuation is bound to its exact casting
identity and original open own-turn number; completing or continuing that same
sequence does not spend another full round, reset attacks used or extend its
existing attack limit. Resuming a standard held channel through an ordinary
attack spends a new standard action. Independently provoked opportunity
delivery retains its reaction budget. Discharging the held spell clears its
combined-action provenance. English operation plans and turn UI describe the
new supported costs without claiming a complete encounter action budget.

Remaining boundaries include ordinary standalone melee/natural/flurry action
expenditure, other class activations, item casting, held-touch delivery's
casting-round free touch, separately granted extra actions, restricted-action
turns, five-foot-step geometry and longer/one-round casting completion and
interruption timelines. Unknown casting costs are not silently treated as
standard actions. Legacy untracked encounters still rely on external action
adjudication; legacy full channels lack the new provenance needed to resume
within an initialized native turn ledger. No tests, compilation checks or
implementation audit were run.

### Unverified stolen spell and SLA casting action continuation

Sources: Complete Adventurer printed pp.16-20
([original book](https://dtdnd.neocities.org/books/player/Complete%20Adventurer.pdf))
and [SRD Actions in Combat](https://www.d20srd.org/srd/combat/actionsInCombat.htm),
standard and full-round action budgets. Native stolen-spell casting, including
conversion of stolen energy into a known own Spellthief spell, and stolen-SLA
activation now commit their original standard/full-round costs to the actual
own-turn ledger. A full-round activation requires no previously recorded move,
then records the standard and one move-action portion. This consumes both
ordinary action portions without inventing another swift/immediate cost or
disallowing a normally legal five-foot step. Move counting also rejects a
third ordinary move after two recorded move actions replaced both portions.

These costs persist when an executed casting fails through ASF, deafness or
Concentration; invalid requests returning an error remain uncommitted. The
existing swift/immediate casting paths and Spellthief 20 immediate absorption
override remain separate. Ordinary stolen casting after willing theft, and
willing theft after ordinary stolen casting, cannot reuse the same standard
action. Native charge/run/SR-lowering guards and move counting also respect
the expenditure. Target saves, ray delivery, damage and ongoing effects do not
spend another casting action. English turn UI now describes a generic recorded
standard action rather than attributing every expenditure to willing theft.

Remaining boundaries: ordinary class spell commit costs outside stolen-energy
conversion, Arcane Channeling's combined action and resumed full-attack phases,
other class activations, separately granted extra actions, long/interrupted
casting timelines and five-foot-step geometry. Untracked legacy encounters
still depend on explicit available-action facts. A full-round cost entry is
not proof that a one-round spell's delayed completion timeline is implemented.
No tests, compilation checks or implementation audit were run.

### Unverified willing Spellthief transfer action continuation

Source: Complete Adventurer printed pp.16-20
([original book](https://dtdnd.neocities.org/books/player/Complete%20Adventurer.pdf)),
Steal Spell and the dependent theft abilities' willing-touch standard action.
All five willing transfer entry points (spell, spell effect, spell-like ability,
energy resistance and spell resistance) now spend a recorded actual-own-turn
standard action. The expenditure applies to both successful transfers and
executed attempts returning a normal unsuccessful result, including absent
eligible resources and rejected spell-effect caster-level/dispel eligibility.
Invalid input returning an error does not commit a state change. Hostile
Sneak Attack substitution continues through separate internal transfer calls
and is not charged a second standard action.

The new native optional `own_standard_action_turn` record prevents a second
willing transfer and is respected by the existing ordinary attack/spell/Warlock
activation guard, charge initiation, confusion running, SR lowering and move
action counting. A standard action plus one move is allowed in either order;
two recorded moves preclude willing theft, while swift/immediate/free actions
retain their own rules. Recorded action identity follows actual turn numbers,
not elapsed seconds. An initialized but closed own turn cannot execute these
ordinary theft actions. Legacy encounters without actual-turn tracking retain
explicit available-action adjudication; they do not gain an invented turn.
Nauseated/dazed actors cannot execute a willing standard-action transfer.

This is partial action-budget integration. Earlier unrecorded attacks/casts,
other class activations, independently granted extra actions and the remaining
source-specific theft limitations are not proved complete. No tests,
compilation checks or implementation audit were run.

### Unverified charge and spell activation continuation

Sources: [SRD Charge](https://www.d20srd.org/srd/combat/specialAttacks.htm#charge)
and Complete Arcane printed pp.7-8, 86
([book text](https://manuals.plus/m/4df1346131751b0af50f2a710941fcba0f88653149308b58b32273bc2d8d0078)).
The same-open-own-turn charge guard now covers ordinary spell previews and their
re-evaluated casting workflows, Warlock native invocation activation/dismissal,
native Shield dismissal, self Brimstone full-round extinguishing, class Detect
Magic activation/concentration, ordinary stolen-spell casting and stolen-SLA
activation. Explicit available-action facts cannot override a recorded charge.
Effective Quick Cast/Quicken and native swift/immediate casting remain subject
to their separate reactive-action ledger; Spellthief immediate absorption reuse
also retains its source-window requirement. Unknown/longer ordinary casting
times do not bypass the charge restriction. Delayed ray/blast delivery, saving
throws, ongoing damage, external recipients' actions and passive resolution do
not acquire a new activation cost. Fiendish Resilience remains a free action,
as specified in Complete Arcane p.8, and is not barred merely by charging.

This extends the prior attack-entry guard; it is not a complete action budget.
Other class activations, willing theft actions, held-touch delivery timing,
previous untracked expenditures, independently granted extra actions and precise
start/end-phase ordering still require integration. No tests, compilation checks
or implementation audit were run.

### Unverified charge attack-action continuation

Source: [SRD Charge](https://www.d20srd.org/srd/combat/specialAttacks.htm#charge),
full-round action and single melee attack restrictions. The native ordinary
melee, Monk mixed flurry, Wild Shape natural attack routine and non-opportunity
Duskblade Arcane Channeling entry points now reject an additional attack action
after a recorded native charge on the same open actual own turn. The internal
weapon resolver still executes the charge's one attack; independently recorded
opportunity attacks retain their separate reaction path. The guard does not
prohibit swift or immediate actions and does not use the persistent charge AC
penalty as evidence that an off-turn reaction is unavailable. This is partial
action-budget integration: other standard/full-round actions, charges following
previously untracked standard actions, extra actions granted by other rules,
limited-action charges and charge-specific attack substitutions remain pending.
No tests, compilation checks or implementation audit were run.

Unverified ordinary / Acrobatic Charge continuation: a native full-round land
charge now moves self before one equipped-weapon melee attack, applying +2 to
attack/confirmation and -2 to normal/touch/flat-footed AC until the next actual
own turn. It checks current land speed, ten-foot minimum, double-speed maximum,
positive reach, closer reachable nonoverlapping destination, current capability,
plane, actual own turn and competing recorded movement/run/SR-lowering actions.
Repeat charges and subsequent native move spending in the same turn are blocked.
Swashbuckler 7 permits declared difficult terrain and blocking allies; it does
not waive other route restrictions or impose a new armor/load gate. Ordinary
characters can charge only without those obstructions. English melee controls
expose the optional charge and its route/action facts. The attack uses existing
Lucky, smite, critical riders, physical DR and HP consumers exactly once.
Sources: [SRD Charge](https://www.d20srd.org/srd/combat/specialAttacks.htm#charge),
Complete Warrior p.12 Acrobatic Charge,
[primary book mirror](https://trowa.big-metto.net/CORE_-_Complete_Warrior.pdf).

Boundary: current execution requires a five-foot-space unmounted charger using
the existing equipped-weapon path. Closest-space/straight-route geometry, initial
visibility, successful traversal checks and prior movement/readied reactions
remain explicit facts. Failed traversal/falling, mounted/restricted-action
charges, natural-weapon selection, pounce, brace damage and a universal standard/
full-action ledger remain incomplete. Prior-position flank facts must be cleared
and future charge-flank inputs still need integration. No tests, compilation
checks or audits were run.

Unverified Lucky / Slippery Mind continuation: a due source-bound Slippery Mind
retry can now conditionally use Lucky if its first retry roll fails. The result
uses current native save bonuses, eligible Countersong substitution and ordinary
save natural-1/20 rules. One shared daily Lucky use is charged only on failure;
its second die is mandatory. All Slippery Mind records for the original casting
are closed after that single retry regardless of the Lucky result, so multiple
class grants or a reroll cannot create another Slippery Mind chance. A dead
recipient cannot retry. Final success ends the original recipient's source
conditions through the shared cleanup path, including temporary theft records,
without reversing earlier damage or altering other recipients. English retry
forms expose the optional Lucky queue; source, due time and current second bind
the replacement.
Sources: Complete Warrior p.12 Lucky and Slippery Mind,
[primary book mirror](https://trowa.big-metto.net/CORE_-_Complete_Warrior.pdf),
[SRD Bard Countersong](https://www.d20srd.org/srd/classes/bard.htm#countersong).
Boundary: nonspell Enchantment retries, independent blast saves, external breath,
disease, massive damage and other unsupported save consumers remain incomplete.
This does not add an after-commit rollback or certify full class implementation.
No tests, compilation checks or audits were run.

Unverified poison-source correction during Lucky integration: the SRD poison
table places Dragon Bile's 3d6 Strength damage in the initial stage and no damage
in the secondary stage. The native profile had these reversed and now follows
that ordering. Earlier committed exposure outcomes are not rewritten; subsequent
native stage resolutions use the corrected profile. Source:
[SRD Poison table](https://www.d20srd.org/srd/specialAbilities.htm#poison).
No tests, compilation checks or audits were run.

Unverified Swashbuckler Lucky poison continuation: the native initial/secondary
ability-damage poison resolver now applies a matching failed-self Fortitude
Lucky replacement before damage and Constitution/HP transitions. Source identity
includes exposure index, dose identity, exposure time and stage; queueing checks
that the self stage is unresolved and that the secondary stage is actually due.
Successful original saves and poison immunity do not spend Lucky. Final failure
retains the source profile's damage and the ordinary once-per-stage progression;
the shared daily use is charged atomically with the stage result. Other actors
cannot spend self's Lucky. The native save queue now names a general source,
with a serde alias preserving earlier casting-key records. English controls
expose the poison-stage choice and reuse the existing clear-save operation.
Sources: Complete Warrior p.12 Lucky,
[primary book mirror](https://trowa.big-metto.net/CORE_-_Complete_Warrior.pdf),
[SRD Poison](https://www.d20srd.org/srd/specialAbilities.htm#poison).
Boundary: only the existing native ability-damage toxin profiles are covered.
Other toxins, the poisoned-weapon accident Reflex save, disease, breath, massive
damage and independent blast saves still need their own save integration.
The current native breath action attacks outward from self and does not establish
incoming external-breath Lucky execution. No tests, compilation checks or audits
were run.

Unverified Swashbuckler Lucky spell-save continuation: a source/save-kind/second
bound conditional queue now enters the actual self-save branch of native spell
defense. It evaluates the original result with current conditional bonuses and
Countersong before deciding whether Lucky is needed. A failed matching save
spends the same daily use as attacks and skill/ability checks, mandates the new
die and applies ordinary save natural-1/20 rules. Final damage, conditions,
Evasion, natural-1 equipment notices, Absorb Spell eligibility and Slippery Mind
creation use the final save. Lucky expenditure is preserved when successful
Absorb Spell supplies the resulting state. SR rejection, immunity, waived saves
and nonmatching checks do not consume the use. English controls expose source,
save kind, replacement and clearing an unused queue.
Source: Complete Warrior p.12 Lucky,
[primary book mirror](https://trowa.big-metto.net/CORE_-_Complete_Warrior.pdf).
Boundary: this supports the main native spell saving throw, including catalog
SLA/eligible trap profiles. Independent blast-essence saves, breath/poison/disease,
massive damage, Slippery Mind retries and other save consumers still need their
own integration. Physical ranged weapons, simultaneous reroll-ordering and
after-commit replacement remain unfinished. No tests, compilation checks or
audits were run.

Unverified Swashbuckler Lucky ray continuation: the same conditional attack queue
now covers native single ranged-touch spells and Eldritch Blast, including their
failed critical confirmation rolls. The replacement is evaluated before hit,
threat and critical decisions; target defenses receive the resulting delivery.
Daily expenditure uses the same shared Lucky spender as melee and skill/ability
checks. A successful original roll spends no use. Concealment, incorporeal damage
ignore, spell resistance, saving throws and damage dice are not attack rolls and
are not rerolled by this operation. Pending ray/blast identity, current casting
second, original caster stats and resource costs remain unchanged; the operation
does not cast a second spell. English queue controls list the supported attacks.
Sources: Complete Warrior p.12 Lucky,
[primary book mirror](https://trowa.big-metto.net/CORE_-_Complete_Warrior.pdf),
[SRD spell criticals](https://www.d20srd.org/srd/combat/actionsInCombat.htm#spellsAndCriticalHits).
Boundary: physical ranged weapons, multiple rays/projectiles, saving throws,
after-commit replacement and per-strike full-attack Lucky choices remain pending.
Magic Missile has no attack roll and gains no Lucky attack reroll. No tests,
compilation checks or audits were run.

Unverified Swashbuckler Lucky check continuation: failed skill and ordinary
ability checks now have a native replacement operation with a unique actual
check identity, original/replacement dice, DC and durable result record. Skill
checks use the common native skill computation, including training, Rage and
relevant sensory restrictions. Ability checks use current derived ability
scores with negative-level and sickened/fear penalties; absent/zero scores do
not become valid rolled checks. Both dice use the same current context and
ordinary skill/ability rules, without natural-1/20 automatic outcomes. The
original must fail, and the second result is mandatory even when worse. One
central Lucky spender enforces the shared daily use across these operations
and native attack rerolls. Daily refresh does not erase completed check IDs.
English controls distinguish task result calculation from task execution.
Source: Complete Warrior p.12 Lucky,
[primary book mirror](https://trowa.big-metto.net/CORE_-_Complete_Warrior.pdf),
[SRD checks](https://www.d20srd.org/srd/theBasics.htm#checks).
Boundary: task timing, DC provenance and task consequences remain with their
native/external operation; this does not replay a committed trap or journey.
Situational ability-check bonuses, opposed/special checks, saves, ranged/ray
attacks and after-commit replacement still need integration. No tests,
compilation checks or audits were run.

Unverified Swashbuckler Lucky attack continuation: a typed conditional queue now
replaces a failed native melee weapon/natural or unwilling touch attack roll,
including a separately selected failed critical confirmation. Swashbuckler 11
and the single shared daily use are required. A successful original roll spends
nothing; a matching failed roll spends one use and must accept the replacement,
even if worse. Natural 1/20, threat/confirmation, poisoned-weapon natural-1
exposure, concealment, physical damage and touch delivery use the resulting roll
through the ordinary attack path. A concealment miss alone cannot trigger Lucky.
The next melee attack consumes the queue, including a different target or a
confirmation that never occurs; these unused cases spend no daily use. Target
and encounter-second binding prevent banking a reroll for later.

English controls expose the two roll phases and clearing an unused queue. This
is a conditional preauthorization before native attack commitment, not replaying
an already committed miss and spending its other resources twice. Source:
Complete Warrior p.12 Lucky,
[primary book mirror](https://trowa.big-metto.net/CORE_-_Complete_Warrior.pdf),
[SRD critical confirmation](https://www.d20srd.org/srd/combat/actionsInCombat.htm#criticalHits).
Boundary: ranged/ray attacks, skills, ability checks, saving throws, after-commit
rollback and per-strike full-attack Lucky choices still need integration. Daily
refresh uses the existing class-resource lifecycle; it does not reset unused
other resources. No tests, compilation checks or audits were run.

Unverified Swashbuckler Improved Flanking continuation: a typed next-melee flank
fact now feeds native weapon/natural attacks and unwilling held-touch delivery.
Ordinary flanking contributes +2; Swashbuckler 8 replaces it with +4 for self
without adding +4 on top of +2 or changing the partner. The same bonus enters
critical confirmation. An explicitly included 0/2/4 flanking contribution is
accounted for once; an already included greater contribution is preserved. The
queue is consumed on a miss or another melee target and grants no daily use or
additional action. Time, positions, occupied spaces, reach and plane must still
match the recorded facts. There is no additional armor/load gate in the printed
Improved Flanking rule. English controls expose queueing and clearing.
Sources: Complete Warrior p.12,
[primary book mirror](https://trowa.big-metto.net/CORE_-_Complete_Warrior.pdf),
[SRD Flanking](https://www.d20srd.org/srd/combat/combatModifiers.htm#flanking).
Boundary: partner threat/opposite-side geometry and anti-flanking qualification
remain explicit facts. This does not automatically qualify or roll Sneak Attack,
grant a ranged bonus, or supply per-attack flank inputs for a full-attack batch.
Custom flanking modifiers require their own source handling. Acrobatic Charge
and Lucky remain unfinished. No tests, compilation checks or audits were run.

Unverified Swashbuckler Dodge continuation: one native opponent designation now
persists independently of any Dodge feat selection. It is changed during an
explicitly recorded existing action, without an additional action/use. The
attack-specific defense operation applies the printed level tier only against
that opponent's melee attacks, including melee touch. Recorded light armor/load,
consciousness, Dexterity denial, running, helplessness and flat-footed/Uncanny
Dodge eligibility are checked at defense time. It does not add a universal AC
bonus or overwrite another dodge source. English controls expose selection and
the conditional result. Source: Complete Warrior p.12,
[primary book mirror](https://trowa.big-metto.net/CORE_-_Complete_Warrior.pdf),
[SRD dodge bonus](https://www.d20srd.org/srd/theBasics.htm#dodgeBonus).
Boundary: the result is a conditional AC contribution; external attack rolls
and already-confirmed incoming-hit records must include it once. The operation
does not yet decide their hit/miss result or rewrite scene AC totals. Actual
action timing and attack-specific Dexterity denial remain explicit facts;
alternative senses under blindness and full attack-aware AC provenance need
further integration. Acrobatic Charge, Improved Flanking and Lucky remain
unfinished. No tests, compilation checks or audits were run.

Unverified Swashbuckler Insightful Strike continuation: native melee and natural
weapon damage now adds positive Intelligence alongside Strength at class level
3 when recorded armor/load facts qualify. Catalog light weapons, the printed
finesse exceptions, unarmed strikes and natural weapons qualify; critical/
precision-immune body types and incorporeal targets do not. Native Living
Construct classification is preserved rather than rejected solely by the
construct creature-type label. The flat bonus enters ordinary critical and DR
calculation once; Strength's two-handed multiplier does not increase it.
Acrobatic Skill Mastery at class level 13 now allows stressed Jump/Tumble take
10 through the shared skill-check entry without creating Rogue mastery choices
or an armor/load restriction absent from its rule. Existing training, Rage and
other skill restrictions remain.
Sources: Complete Warrior p.12,
[primary book mirror](https://trowa.big-metto.net/CORE_-_Complete_Warrior.pdf),
[SRD critical damage](https://www.d20srd.org/srd/combat/actionsInCombat.htm#criticalHits).
Boundary: ranged attacks, custom finesse eligibility, unusual relative weapon
sizes and separate sneak-attack-only immunity provenance need further native
data. Selected Dodge Bonus, Acrobatic Charge, Improved Flanking and Lucky remain
unfinished. These are implementation additions, not verified completion. No
tests, compilation checks or audits were run.

Unverified CW Swashbuckler continuation: native class data now grants simple /
martial weapons and light armor, without shield proficiency. Grace enters typed
competence Reflex stacking at the printed tiers and requires recorded light-load
and light/no-armor eligibility; absent load facts produce an explicit rule gap
rather than an invented bonus. The level-dependent tier uses effective levels
under negative levels. Confirmed native melee criticals trigger Weakening
Critical at class level 14 and Wounding Critical at 19 through shared physical
ability-damage/Constitution-HP handling. These fixed riders do not multiply and
do not acquire an armor/load restriction absent from their own rules. Critical
and physical ability-damage immunities remain independent; DR alone does not
turn a confirmed critical into a miss.

Swashbuckler 17 Slippery Mind now shares the existing spell-source retry ledger
and English retry form with Rogue grants. Multiple class grants do not create
extra retries for the same casting. The source/DC, one-round delay, surviving
condition and one-use restrictions remain in force. Source metadata now points
to the primary book; Swashbuckler summaries use English paraphrases and no longer
embed reference-project prerequisite syntax. Source: Complete Warrior pp.11-12,
Table 1-4 and class feature text,
[primary book mirror](https://trowa.big-metto.net/CORE_-_Complete_Warrior.pdf).
Boundary: Insightful Strike, chosen-opponent Dodge, Acrobatic Charge, Improved
Flanking, Lucky, Acrobatic Skill Mastery, ranged critical delivery and nonspell
Enchantment retries remain unfinished. No class-wide completion is claimed.
No tests, compilation checks or audits were run.

Unverified continuing lowered-SR continuation: the actual own-turn start form
now optionally keeps already lowered resistance down across the boundary by
spending that new turn's standard action. The transaction validates the prior
lowered state, new unique turn, current resistance and ordinary action eligibility
before committing. An invalid choice does not advance the turn or restore/drop
resistance in a partially committed state. Keeping it down uses the common native
lowering implementation and prevents a restored-SR queue entry. Default turn
start retains automatic restoration and queuing. No spell resource is spent.

Shared move spending now permits only one move action after lowering/keeping SR
down, because the standard-action replacement has been used. Conversely, two
already recorded moves prevent lowering SR; a full-round confusion run is also
incompatible with that standard action. Source:
[SRD Spell Resistance](https://www.d20srd.org/srd/specialAbilities.htm#spellResistance)
and [SRD action types](https://www.d20srd.org/srd/combat/actionsInCombat.htm#actionTypes).
Boundary: this is not a universal standard/full-action budget. The one-step
keep-lowered turn entry rejects active confusion until start-of-turn behavior
ordering is integrated; other simultaneous turn-start effects and external
actors' turns remain pending. No tests, compilation checks or audits were run.

Unverified restored-SR turn queue: beginning an actual own turn now identifies
supported noninstantaneous conditions first encountered with lowered self SR,
checks current numeric/SR-style resistance and queues each eligible casting once.
The English tactical panel lists casting/recipient pairs beside the passive
later-check form. A completed later check removes its pending entry. Shared
action commits prune entries whose condition expired/ended, whose SR result was
already resolved through another path, or whose recipient lowered SR again.
Characters without lowered first exposures do not invoke additional SR derivation
at turn start. This is persistent rule execution state, not a test/audit runner.
Source: [SRD Spell Resistance](https://www.d20srd.org/srd/specialAbilities.htm#spellResistance).
Boundary: the list is advisory and does not yet enforce all start-of-turn action
ordering. Explicitly keeping SR down across the turn boundary, external actor
turn automation and unsupported effect representations retain their separately
documented boundaries. Legacy commits that bypass shared action finalization may
retain stale queue entries until the next native refresh. No tests, compilation
checks or audits were run.

Unverified restored-SR continuation: a native first exposure while resistance is
lowered now records a typed casting/recipient pair without prematurely caching
an SR result. Once resistance returns, a passive operation resolves its single
later chance against a remaining native condition from an explicitly
noninstantaneous spell. It uses original frozen CL/penetration, current SR or
SR-style immunity, and the same source-sensitive Duskblade Spell Power helper
as ordinary defense. A rejected casting loses remaining conditions only on that
recipient; prior HP damage and other recipients are preserved. Success/failure
enters the existing per-casting SR ledger, preventing further rerolls. No action,
second save, spell slot or item charge is spent. Self's actual turn record and
external recipients' explicit restored-resistance facts govern eligibility.
English controls expose the later check.
Source: [SRD Spell Resistance](https://www.d20srd.org/srd/specialAbilities.htm#spellResistance),
the special later chance following voluntary lowering. Boundary: borrowed spell
effects, trap events attributed to self, non-condition effect representations
and automatic queuing at turn start still need dedicated integration. Lasting
results of instantaneous spells are excluded. General external turn/action
automation remains unfinished. No tests, compilation checks or audits were run.

Unverified voluntary spell-resistance continuation: self can now lower current
numeric SR or SR-style immunity with an explicitly available standard action on
an actual open own turn. The operation rejects recorded incapacity, nausea,
incompatible confusion behavior, a prior full-round run and duplicate lowering.
The native record remains active through intervening turns and expires when the
next actual own turn begins; elapsed seconds and ending the turn do not restore
it early. Keeping resistance down requires a new standard action. Shared spell
defense automatically reads the record, including Monk Diamond Soul; a per-spell
checkbox alone can no longer lower self's SR. Other actors retain explicit
externally adjudicated lowering facts. Type and energy immunities remain intact.

The shared SR ledger now reuses an existing per-casting/target result even when
resistance is later lowered or its current numeric value changes. A lowered
first exposure does not consume the later check available once resistance is up.
Unbeatable SR-style immunity and blocked harmless spells record their rejection
for that casting. Paladin Remove Disease also exempts self's own ability from
self SR, while willing external recipients still require lowering applicable SR.
English controls expose the standard-action operation and clarify external facts.
Source: [SRD Spell Resistance](https://www.d20srd.org/srd/specialAbilities.htm#spellResistance),
including voluntary lowering, own-ability exemption and per-casting result reuse.
Boundary: complete standard/full-action budgeting and external actors' turn
ledgers remain unfinished. Existing ongoing non-recurring conditions do not yet
offer a separate late SR-check operation when resistance returns; recurring
damage uses the next native target resolution. These additions remain unverified.
No tests, compilation checks or audits were run.

Unverified external Magic Missile continuation: allocation now accepts one typed
path from the actual external caster to each distinct target. Paths from self's
viewpoint cannot substitute for these facts. Current original-caster position,
frozen CL/metamagic, force-spell planar reach, creature restrictions and pairwise
target separation remain enforced. The English form rejects duplicate path rows
and paths for unallocated targets. The same one-time allocation, combined target
damage, current native Shield and original SR ledger apply to materialized
successful external attempts. Allocation does not spend another prepared copy or
spontaneous slot. Source: [SRD Magic Missile](https://www.d20srd.org/srd/spells/magicMissile.htm).

Unverified source-sensitive SR correction: shared spell defense now exempts a
creature from its own spells by comparing actual caster identity with target,
rather than exempting every effect aimed at self. Incoming external spells and
SLAs therefore check self's native spell resistance / SR-style immunity, including
Monk Diamond Soul. External actors' own spells also retain the correct exemption.
Duskblade Spell Power now additionally requires self as the actual caster so an
external event cannot borrow self's conditional penetration. Source:
[SRD Spell Resistance](https://www.d20srd.org/srd/specialAbilities.htm#spellResistance).
Boundary: external visibility, path geometry, caster action eligibility and
additional caster-specific Edge/penetration modifiers still require supported
source data; old incorrectly attributed events are not rewritten. Full external
confusion turns and simultaneous cross-target reactions remain unfinished. No
tests, compilation checks or audits were run.

Unverified Shield lifecycle continuation: native Shield now resolves a personal
source-bound ongoing condition for one minute per frozen caster level, ordinary
Extend duration or a supported Persistent duration. Bound explicitly shared
recipients use their copied event binding. Current self AC takes the greater of
native Shield and equipped shield bonus; positive typed shield contributions
also avoid adding the same bonus type twice. Ordinary touch AC excludes Shield;
the attacker-aware native Knight AC query includes its +4 against an incorporeal
touch attacker. Shield grants no physical shield proficiency/Shield Block,
equipment use, armor check penalty, spell failure or cover.

Magic Missile defense now reads current native Shield conditions, so expiration,
Dispelling Touch and temporary Steal Spell Effect removal affect protection.
Externally supplied protection remains a separate scene fact. Original-caster
standard-action dismissal removes one Shield source, including its temporarily
withheld theft record so it cannot return later; other Shield sources survive.
External spell materialization and catalog SLA events bind Shield to their actual
caster. Catalog SLA events now also preserve that actor explicitly rather than
retaining the generic recorder's self identity. English dismissal and allocation
controls identify the supported paths.

Sources: [SRD Shield](https://www.d20srd.org/srd/spells/shield.htm),
[SRD bonus stacking](https://www.d20srd.org/srd/theBasics.htm#stacking),
Complete Adventurer pp.16-17 Steal Spell Effect. Boundary: scene actors' manually
included AC totals are not rewritten, generic attack consumers still need full
force-AC provenance, and universal antimagic suppression, shared-copy dismissal
propagation and complete action-budget enforcement remain unfinished. This does
not certify class completion. No tests, compilation checks or audits were run.

Unverified Magic Missile / Warmage Edge delivery continuation: new casting
records preserve every resolved projectile's bounds, including metamagic and
the first missile's once-per-casting Edge bonus. A separate one-time allocation
operation commits every missile target before SR or damage, checks native
caster range, native force-spell planar reach, creature-only targets, line of effect and the fifteen
foot pairwise target limit, and records visibility/Shield facts. Allocation
order chooses which missile receives Edge. All missiles assigned to one target
use a combined frozen damage range and one target defense/HP event; assigned
targets cannot be changed after commitment. Recorded Shield protection blocks
that target's missiles before SR/damage. All allocated targets resolving ends
the casting. No attack roll, critical hit or Entropic Warding roll is introduced.
New native profile data records no save, SR, force-spell HP damage classification,
components and target limits. English allocation and defense output expose
assigned targets and combined bounds.

Sources: [SRD Magic Missile](https://www.d20srd.org/srd/spells/magicMissile.htm),
[SRD Shield](https://www.d20srd.org/srd/spells/shield.htm), Complete Arcane
pp.13-14 Warmage Edge. Boundary: current allocation supports self-cast spells and
applicable items in their casting second; external casters need source-relative
path facts. Visibility, Shield's already-resolved protection and occupied scene
geometry remain supplied facts. Legacy casting records without frozen packet
data cannot fabricate it. Other multi-ray/multi-projectile spells, automatic
Shield lifecycle and simultaneous cross-target reaction ordering remain
unfinished. The new field's absence defaults to an empty packet list. No tests,
compilation checks or audits were run.

Unverified Warmage Edge continuation: ordinary Warmage casting and applicable
staff activation now use one native calculation. It retains the nonnegative
Intelligence modifier and adds the selected Extra Edge feat's +1 plus one per
four effective Warmage levels. Native Extra Edge data requires Warmage 4 and
uses the existing general-feat acquisition path; runtime also checks class
eligibility. Negative levels reduce the level-dependent calculation without
creating prestige-class or unrelated-track Warmage levels. The result continues
through existing first-packet/area/recurring damage and metamagic calculation,
so new casting bounds freeze the computed bonus. Wands retain zero Edge and
unrelated casting tracks gain no Extra Edge bonus.

Sources: Complete Arcane pp.13-14 (Warmage Edge, including staff eligibility)
and p.79 (Extra Edge), [primary book mirror](https://files.spawningpool.net/docs/Vault2.0.-.TTRPG-Gamebooks/Dungeons%20%26%20Dragons%20%5Bmulti%5D/D%26D%203.5/Complete%20Arcane.pdf).
Boundary: this does not establish full Warmage completion. Multiple missiles
have preview packets but still lack native allocation/HP delivery; damage
profiles, recurring behavior and item types need their own supported paths.
External caster ledgers and stolen spells do not yet carry independently
attributable Warmage Edge bonuses. Historical casting bounds are unchanged.
No tests, compilation checks or audits were run.

Unverified confusion fleeing continuation: Flee Caster now supports a full-round
run on a visible, clear straight land route. The actual current confusion source
and own turn identify the caster. Current derived speed and the existing native
armor/load/Run-feat multiplier determine the full escape distance without applying
armor/load speed reduction twice. The endpoint must be farther from the caster
and the path must not initially head toward it. Orthogonal and diagonal straight
grid paths are supported. Mounted movement, prohibited conditions, prior recorded
movement and repeat runs in the same actual turn are rejected.

A persistent actual-turn running-defense record removes positive Dexterity and
typed dodge AC unless the Run feat preserves them, through the next tracked own
turn boundary. Native Heroics dodge and Rogue Defensive Roll eligibility consume
the same denial; Sneak Attack and Sudden Strike eligibility recognize it. Shared
move spending rejects additional movement after the full-round run. Flee Caster
also blocks ordinary spell/SLA activation through the common confusion guard.
English controls expose the operation and its required scene facts. Sources:
[SRD Confusion](https://www.d20srd.org/srd/spells/confusion.htm),
[SRD Run action](https://www.d20srd.org/srd/combat/actionsInCombat.htm#run),
[SRD Run feat](https://www.d20srd.org/srd/feats.htm#run).

Boundary: full-round availability/no earlier five-foot step, fastest available
route, visible unobstructed path, running endurance/checks/rest and opportunity
resolution remain explicit scene facts. This operation does not implement
restricted-speed fleeing, bends, flight, alternate movement modes or a universal
standard/full/free-action ledger. It does not grant withdrawal protection. Other
standard-action entries still need full action-budget integration; supplied scene
AC totals are not rewritten automatically. No tests, compilation checks or audits
were run.

Unverified confusion closing movement: the Attack Caster behavior now has a
native ordinary-land approach action when no melee or ranged weapon attack is
possible. It identifies the caster from all active source events, requires the
actual open own turn, checks same-plane movement, derived land speed, bounded
grid displacement and decreasing distance, spends a recorded move action and
refreshes range-based auras. Missing casting provenance can no longer be silently
discarded when selecting a confusion caster. Two already recorded movement
actions block further use; the shared nausea limit remains one move action.
English controls record action availability, clear ordinary-cost path and
previously resolved/absent movement opportunity attacks. Source:
[SRD Confusion](https://www.d20srd.org/srd/spells/confusion.htm) and
[SRD move actions](https://www.d20srd.org/srd/combat/actionsInCombat.htm#moveActions).
Boundary: this is closing movement only; it grants no automatic attack and does
not calculate weapon availability, terrain geometry, occupied destinations or
opportunity attacks from a map. Those facts must be supplied. Flight, crawling,
restricted paths, Flee Caster at top possible speed and a universal standard/full
action ledger remain unfinished. No tests, compilation checks or audits ran.

Unverified shared confusion attack continuation: native single rays, Eldritch
Blast and unwilling held-touch attacks now apply the same current-source,
actual-turn nearest-creature and retaliation-target restrictions as weapon
attacks. The Attack Caster result still requires weapons rather than casting
or SLA activation. These attack paths record devotion even on misses, allowing
the existing source-bound opportunity and next-turn behavior logic to use the
actual latest attack. Materialized external ranged spell deliveries likewise
record attacks against a confused self even when their supplied hit result is
false. No extra resource expenditure is introduced.

Weapon attention, confusion targeting and the explicit devoted-target
opportunity exception now live in the common profile resolver, covering direct
Wild Shape natural attacks and other callers that bypass equipped-weapon setup.
The resolver no longer unconditionally reapplies the own-turn confusion gate
after an authorized opportunity attack passed its separate eligibility path.
Wild Shape's English activation result now points to the existing recorded
natural-weapon routine instead of claiming that every natural attack is pending.
Source: [SRD Confusion](https://www.d20srd.org/srd/spells/confusion.htm).
Boundary: familiar attribution and scene geometry still depend on recorded
facts; arbitrary nonattack actions, top-speed fleeing, offensive non-ray spells
and external actors' full confusion turns remain incomplete. No tests,
compilation checks or audits were run.

Unverified persistent-acid dispel integration: source-attributed Vitriolic acid
now participates in the native ongoing-effect candidate list at its original
caster level. A successful dispel removes that casting's remaining acid ticks;
other acid sources and prior HP damage remain unchanged. Expired acid sources
are excluded. This treats the explicitly round-bound continuation as an ongoing
invocation effect, rather than making initial instantaneous blast damage
reversible. Sources: Complete Arcane pp. 8 and 136 (invocations and Vitriolic
Blast), [SRD spell-like abilities](https://www.d20srd.org/srd/specialAbilities.htm)
and [Dispel Magic](https://www.d20srd.org/srd/spells/dispelMagic.htm).
Boundary: the existing touch-dispel consumer still ends at its first successful
candidate; this addition does not claim a general targeted Dispel Magic mode
that checks every effect. Area dispels, counterspelling, acid antimagic and
overlap behavior remain unfinished. No tests, compilation checks or audits ran.

Unverified Vitriolic dismissal continuation: native blast dismissal now includes
the source's unexpired persistent acid when determining whether an ongoing
effect exists and which targets must remain within the original range and plane.
Successful dismissal removes that source's future acid ticks alongside its
existing conditions and Brimstone burning. Other casting identities retain their
own effects. The English form identifies acid as a supported ongoing effect.
Sources: Complete Arcane p. 8, invocation dismissal, and p. 136, Vitriolic Blast
([primary book mirror](https://files.spawningpool.net/docs/Vault2.0.-.TTRPG-Gamebooks/Dungeons%20%26%20Dragons%20%5Bmulti%5D/D%26D%203.5/Complete%20Arcane.pdf)).
Boundary: this operation does not reverse already dealt HP damage or prior
forced movement/prone results. Timed energy-drain consequences remain outside
this dismissal path; their source-specific removal semantics still need an
explicit implementation decision. Acid overlap, dispelling and antimagic
behavior remain unfinished. No tests, compilation checks or audits were run.

Unverified external ranged geometry continuation: the external spell factory
now accepts a dedicated typed ranged-delivery record containing target, ordinary
hit result and actual source-to-target path. Native close/medium/long/fixed range
uses the original frozen CL and supported Enlarge multiplier, measured from the
external caster's occupied space. Solid and transparent-solid paths reject ray
delivery, while obscured line of effect remains valid. Source/target planes use
the shared spell-specific planar reach rule. The actor's ordinary path field is
not reused here because it describes self-to-target geometry. English input
makes the external path explicit. Map-derived obstacle geometry, attack rolls
and multi-ray delivery remain pending. No tests, compilation checks or audits
were run.

Unverified Warlock defense energy-drain scaling: acquired cold-iron DR keeps
its existing ability-access gate but now calculates its tier from current
effective Warlock level. Selected energy resistance's improved value likewise
uses effective level, and new Fiendish Resilience activations freeze their
healing tier from that level. The permanent two-energy selection is preserved.
Dark One's Own Luck's live positive-Charisma cap now uses current effective
Warlock level, flowing through the existing typed Luck/save synchronization.
Source: SRD effective-level energy-drain rule and Complete Arcane class ability
progressions cited below. Nonpositive effective-level behavior and additional
feat/prestige-class scaling remain pending; this does not erase actually
acquired class levels or replace already-frozen activation records. No tests,
compilation checks or audits were run.

Unverified invocation energy-drain scaling: native activation now separates
actual Warlock acquisition level from effective invocation level after current
permanent-check and unexpired timed negative levels. New blasts freeze their
CL and level-based damage dice from the effective level; ongoing Brimstone/
Vitriolic durations inherit that frozen CL. Sustained invocation dispel CL and
Entropic Warding's two inherited durations now use effective activation level.
Learning grade/access remains based on acquired class levels rather than erasing
learned choices. Existing already-cast source CL records are not retroactively
rewritten when drain expires. Source: SRD Energy Drain's effective-level rule,
linked below, and Complete Arcane invocation caster-level rules. Effective CL
zero blast delivery remains an explicit unsupported boundary; other level-based
Warlock defenses, Luck caps and prestige/feat CL modifiers still need integration.
No tests, compilation checks or audits were run.

Unverified external negative-level spell recovery: an explicit completed recovery
can now replace a registered external caster's supplied full recovered resources
once per unique event, after reusing native ledger validation. Every ongoing
negative level removes highest-level recovery capacity: prepared-copy ties need
victim choices, while spontaneous slots use bounded subtraction. Recovery cannot
switch resource models or change spontaneous known spell parameters, preserves
unexpired Steal Spell lockouts and leaves historical loss events intact. English
resource forms distinguish registration from completed recovery and expose the
choices. Source: SRD Energy Drain linked below. Full caster capacity derivation,
prepared spellbook membership, separate multitrack external casters and recovery
periods remain scene facts/unfinished boundaries. No tests, compilation checks
or audits were run.

Unverified multitrack timed-drain recovery: explicit spell recovery now computes
highest native slot level without reapplying the previous recovery's timed-loss
capacity flags. When multiple class tracks share that level, each ongoing timed
negative level requires an ordered victim choice rather than choosing by map
order. Single-track cases remain unambiguous. Invalid or unused choices reject
the atomic recovery before resource maps are cleared; queueing choices does not
itself recover spells. Source: SRD Energy Drain linked below. Prepared variant/
domain slots, separate class recovery schedules and permanent-drain parity
remain pending. No tests, compilation checks or audits were run.

Unverified self timed-drain resource continuation: self now immediately spends
one highest-available native spell slot per timed negative level, and a concrete
prepared class/spell copy when applicable. Highest-level ties require an ordered
victim choice; repeated prepared identities may name different available copies.
The existing consumed-resource maps persist through negative-level expiry or
Restoration, so those transitions no longer refund already-lost self spells.
A distinct after-refresh flag applies the continuing slot-capacity penalty only
after explicit spell recovery, avoiding immediate double charging. The existing
spell refresh computes a highest native slot track for those continuing losses.
Source: SRD Energy Drain linked below. Prepared variant/domain identities,
multitrack recovery tie choice, external recovery and permanent-drain parity
remain pending. No tests, compilation checks or audits were run.

Unverified external timed-drain spell loss: each timed negative level now
consumes one highest-available spell resource from a registered external caster
ledger. Prepared casters lose a concrete copy; ties require the victim's ordered
choice rather than silently choosing a spell. Spontaneous casters lose one
highest remaining slot per level. Source-labelled persistent loss events record
the affected level/copy. Missing ledgers are not invented. These already-lost
resources are not recreated by timed-level expiry or Restoration. English UI
queues victim choices, and invalid/unused choices reject the atomic drain event.
Source: [SRD Energy Drain](https://www.d20srd.org/srd/specialAbilities.htm#energyDrainAndNegativeLevels).
Remaining boundaries: self prepared identities, next-preparation capacity loss
and external daily resource recovery. No tests, compilation checks or audits
were run.

Unverified Enervation ray implementation: a native close-range single-ray
profile now delivers 1d4 temporary negative levels with no save and SR through
the shared attack/defense pipeline. The duration is frozen CL hours, capped at
15; there is no permanence save. Native undead targets instead receive five
temporary HP per rolled level for one hour. Energy-drain immunity prevents the
living-target aspect. Recorded Empower/Maximize modify the variable count, and
an eligible confirmed critical requires a 2d4 ordinary total rather than simply
doubling one d4 result. The shared timed-level HP/slot/expiry path handles living
victims. Source: [SRD Enervation](https://www.d20srd.org/srd/spells/enervation.htm).
Remaining boundaries include external spell-resource identity loss, complete
ray feat/precision damage and unusual creature affinities. No tests, compilation
checks or audits were run.

Unverified negative-energy incorporeal exception: native ray and Utterdark Blast
delivery now exclude NegativeEnergy packets from the corporeal-source 50%
damage-ignore check. The updated primary incorporeal subtype text explicitly
excepts positive energy, negative energy and force; this prevents a distinct
incorporeal percentile from incorrectly cancelling an undead-healing Utterdark
hit. Source: Monster Manual III, incorporeal subtype text, [primary mirror](https://files.spawningpool.net/docs/Vault2.0.-.TTRPG-Gamebooks/Dungeons%20%26%20Dragons%20%5Bmulti%5D/D%26D%203.5/Core/Monster%20Manual%20III.pdf).
Visual concealment and attack accuracy remain independent. No tests, compilation
checks or audits were run.

Unverified single-ray metamagic/incorporeality continuation: Ray of Enfeeblement
now applies recorded Empower/Maximize to its numeric Strength penalty, including
the capped caster-level addition. Maximize alone needs no effect die; the
combined modifiers add the maximum ordinary penalty plus half a separately
rolled ordinary result, rather than multiplying the maximum. Its duration still
uses the existing Extend multiplier. Generic single-ray incorporeal damage
ignore is now restricted to actual corporeal-source nonforce HP packets;
nondamaging ray effects do not request a damage-ignore percentile. Sources:
[SRD metamagic feats](https://www.d20srd.org/srd/feats.htm#maximizeSpell),
[SRD incorporeality](https://www.d20srd.org/srd/specialAbilities.htm#incorporeality)
and Ray of Enfeeblement linked below. Target-specific applicability and missing
ability scores remain separate gates. Other numeric non-HP spell impacts still
need source-specific metamagic integration. No tests, compilation checks or
audits were run.

Unverified Ray of Enfeeblement implementation: a source-backed native profile
now requires a close-range ranged touch attack, no save and SR, with one minute
per caster level of Strength penalty. Its typed impact uses one d6 plus one per
two frozen caster levels, capped at +5, and a dedicated source-family condition
keeps repeated copies from adding together. Other distinct Strength penalties
remain independent; this ray alone cannot reduce Strength below 1. Native
single-ray delivery exposes its effect die and does not request critical
confirmation for a non-HP penalty ray. Existing timed-effect dispelling handles
the condition. Source: [SRD Ray of Enfeeblement](https://www.d20srd.org/srd/spells/rayOfEnfeeblement.htm).
Remaining boundaries: broader ray feat interactions, external prepared-spell
resources and complete stacking semantics with all ability-affecting sources.
No tests, compilation checks or audits were run.

Unverified native single-ray delivery: ranged_touch profiles now create
attack-required events and same-second pending delivery records. A dedicated
typed request and English form resolve one self-cast ray with range, ranged
attack/touch AC, natural 1/20, melee interference/Precise Shot, concealment,
incorporeal ignore and eligible 20/x2 critical confirmation before shared
SR/save/HP processing. Misses end that ray; Walk Unseen ends on the attack.
Direct target-defense resolution cannot bypass this delivery. External spell
materialization that already supplies its attack result clears the native
pending flag and retains its separate frozen ward gate. Ray of Frost is the
initial explicit profile. Other rays, general ray feats, packet counts and
object delivery remain pending. No tests, compilation checks or audits were run.

Unverified intrinsic single-ray metadata: native SpellProfile now has an
explicit ranged_touch property. Ray of Frost receives a source-backed profile:
one ranged touch ray, close range, instantaneous 1d3 cold, no save, SR applies,
standard action and ordinary verbal/somatic components. The external spell
factory requires ranged delivery facts when this intrinsic property is true,
so its caller cannot classify this known ray as a nonattack area/distance effect.
Source: [SRD Ray of Frost](https://www.d20srd.org/srd/spells/rayOfFrost.htm).
Ray of Enfeeblement source research confirmed the same attack mode, but its
Strength-penalty native impact remains unimplemented and was not replaced by
an incomplete profile. Remaining boundaries: general self-cast single-ray
attack delivery, other ray profiles and multi-ray packets. No tests,
compilation checks or audits were run.

Unverified external ranged-delivery gating: external spell materialization now
accepts explicit single-target ranged-attack delivery facts, binds that target,
and freezes whether Entropic Warding applied at delivery. A declared miss writes
a zero-damage target outcome; an otherwise hit warded attack must pass its one
ward reaction before shared SR/save/damage resolution. Reaction checks use the
frozen ward fact, so later expiry cannot bypass the required roll or create a
new ward. Area damage profiles reject this classification. Materialization must
occur in the committed attempt's second rather than banking old external casts.
English creation inputs expose target and attack result. Automatic ray metadata,
multi-ray packet identity and ordinary external attack-roll computation remain
pending; the classification is a scene fact. No tests, compilation checks or
audits were run.

Unverified external spell resource/effect bridge: a successful committed
external caster attempt from the native theft-resource ledger can now create
exactly one catalogue-backed CastEffect, retaining original caster identity,
CL, DC and supported prepared metamagic. Native damage bounds are derived from
the spell profile without borrowing self's feats or spending the source spell
a second time. Failed or already materialized attempts are rejected. Shared
spell defense geometry now honors an explicitly recorded caster actor, with
legacy origin fallback. This gives the Entropic ranged-spell reaction a concrete
external event source. The English creation form reports its casting ID.
Boundaries: source casting components/actions/failure remain externally
adjudicated, attack-roll delivery classification and automatic ward gating are
not inferred, and external caster feat/ability modifiers absent from the source
record are not invented. No tests, compilation checks or audits were run.

Unverified Entropic incoming spell bridge: a registered external-caster spell
event can now resolve one Entropic Warding percentile for an otherwise hitting
ranged attack against self. Explicit attack-roll facts exclude pure area/range-
only effects. A deflection commits zero damage to that event/round/self outcome,
which the shared defense resolver refuses to resolve again; a passed attack
retains ordinary subsequent SR/save/damage resolution. A source/round ledger
prevents repeating the ward roll, and True Seeing does not bypass the ward.
Source: SRD Entropic Shield linked below. This remains a bridge: external spell
event creation and attack-roll classification are explicit facts, and generic
spell delivery cannot yet infer every ray automatically. Other miss-source
stacking and automatic reaction scheduling remain pending. No tests,
compilation checks or audits were run.

Unverified Entropic scent continuation: an English segment-record operation now
records journey segments traversed while the native invocation is active and
unsuppressed. Scent-tracking queries reject those segments even after duration
ends, because no trail was laid; they do not retroactively erase older trails.
Nearby scent detection preserves its ordinary scene result. This source-specific
consumer takes ordinary scent range/wind/check results as scene facts; it does
not claim to implement the entire Scent ability. The incoming miss-reaction UI
now names Entropic Warding alongside concealment. Source: Complete Arcane page
134, cited below. Automatic travel segment generation and complete scent checks
remain pending. No tests, compilation checks or audits were run.

Unverified Entropic Warding implementation: known Least invocation, equivalent
level 2, now uses the shared activation/concentration/armor-failure path. Its
inherited Entropic Shield component lasts one minute per frozen Warlock level;
the Pass Without Trace component lasts one hour per level, rather than assigning
24 hours to both. Trail presence consumes the latter component. Incoming native
ranged weapon hits freeze a 20% ward chance, require the shared miss reaction
before damage, and retain that chance despite True Seeing. The ward alone does
not mark the target concealed for precision-damage eligibility. Native
suppression/dismissal/dispel paths use the source record. Sources: Complete
Arcane printed page 134; [Entropic Shield](https://www.d20srd.org/srd/spells/entropicShield.htm)
and [Pass Without Trace](https://www.d20srd.org/srd/spells/passWithoutTrace.htm).
Remaining boundaries: scent-tracking queries versus scent detection, incoming
rays/nonweapon attacks, all overlapping miss-source interactions and UI reaction
terminology inherited from Ninja. No tests, compilation checks or audits were run.

Unverified Repelling follow-through lifecycle: the standing-up operation now
supports any registered capable prone actor, using that actor's own declared
move-action availability and already-resolved opportunity reactions. Self still
uses the shared tracked move counter; external action budgets remain explicit
scene facts. Stun also rejects external standing. Actor registration updates
that change body, creature type or occupied space invalidate the independent
size-category record, requiring a fresh fact before a later Repelling hit.
Position-only updates retain size. Source: SRD Prone and Complete Arcane
Repelling Blast cited below. Same-space transformations and unrecorded size
changes still require manual size updates; automatic transformation provenance
and external action ledgers remain pending. No tests, compilation checks or
audits were run.

Unverified prone execution continuation: native melee weapon and unwilling
held-touch attacks apply -4 to a prone attacker's attack roll and -4 to a prone
defender's AC. Native Eldritch Blast ranged touch uses +4 prone defender AC.
The state does not imply helplessness or Dexterity loss. An English standing-up
operation consumes a move action, including the nauseated one-move limit, and
clears self's encounter prone records without changing position. It requires
standing-up opportunity reactions already resolved while still prone, or an
explicit no-applicable-reactions fact. Source: [SRD Prone](https://www.d20srd.org/srd/conditionSummary.htm#prone).
Remaining boundaries: generic ranged weapons/crossbow exception, automatic
opportunity reaction scheduling, crawl movement, external actor standing and
persistent special effects that prevent standing. No tests, compilation checks
or audits were run.

Unverified Repelling Blast delivery: known Greater essence, equivalent level 6,
now uses explicit actual-size facts and adds an independent Reflex save for
surviving Medium-or-smaller hit targets after SR/negation. Failure resolves
1d6 times five feet of forced grid movement directly away, stops early only on
a declared solid collision, applies 1d6 collision damage per ten feet travelled,
and records prone. Target actions and opportunity budgets are not consumed.
English delivery inputs expose distance, endpoint, straight-away scene fact and
individual collision dice. Source: Complete Arcane printed page 135, cited below.
Remaining boundaries: automatic obstacle geometry, exact angled-path grid
rasterization (direct-away alignment is an explicit scene fact), altitude,
standing from prone, complete prone combat modifiers, creature-size change
synchronization and special knockback immunities. No tests, compilation checks
or audits were run.

Unverified Repelling prerequisite: external encounter actors now have an
explicit typed nine-category current size fact independent of occupied grid
space. English UI records that fact; self size remains derived from character
and active form data. Medium-or-smaller eligibility must use actual size, not
infer it from a creature's occupied space. Source: Complete Arcane printed page
135, Repelling Blast, limits the knockback aspect to Medium or smaller targets.
The essence, Reflex save, 1d6 times five-foot displacement, collision damage,
prone transition and nonprovoking movement remain unimplemented; this is only
the required encounter-data foundation. Size changes require updating external
facts. No tests, compilation checks or audits were run.

Unverified temporary-drain HP state continuation: timed energy-drain application
now uses checked current/maximum HP subtraction and updates living actors to
unconscious/unstable below zero, with death at -10; supported nonliving bodies
are destroyed at zero. Total-negative-level death remains an independent gate.
A dedicated cause marker records newly induced unconsciousness, so expiration
or recorded Restoration can clear that cause when HP returns to nonnegative,
without reviving a dead actor or clearing a separately recorded sleep/unconscious
condition. Actors already unconscious before drain are not claimed by this
marker. Source: existing SRD HP thresholds and energy-drain rules cited below.
Remaining boundaries include nonlethal damage, separately introduced unrecorded
unconsciousness and special creature death thresholds. This HP loss is not a
weapon-damage packet and does not consume temporary HP or demand massive-damage
saves. No tests, compilation checks or audits were run.

Unverified timed-level Restoration bridge: an explicit completed-effect record
can now remove a registered living target's timed negative levels after an
externally resolved Restoration or Greater Restoration. It requires an
attributed source event and completion fact, restores the associated five
current/maximum HP per record and removes slot-capacity penalties, and cannot
resurrect dead targets or restore an experience level. English UI states that
spell costs, delivery and the spell's other cures must already be resolved.
Source: [SRD Restoration](https://www.d20srd.org/srd/spells/restoration.htm).
This is an external-resolution bridge, not native Restoration spellcasting.
The existing Lich Transformation transition also clears the new timed records
when replacing living HP/state with its native undead form. Prepared-spell
identity loss/recovery, full native restorative delivery and permanent-level
rebuilding remain pending. No tests, compilation checks or audits were run.

Unverified Utterdark delivery integration: the native known-essence selector
now supports this Dark invocation at equivalent spell level 8. It freezes
NegativeEnergy classification, so native undead targets receive healing from
an otherwise applicable HP packet. A surviving eligible struck target makes a
separate Fortitude save after SR/negation; failure adds two source-labelled
one-hour TimedNegativeLevel records through the new temporary drain path.
Energy-drain and nonobject Fortitude immunities independently prevent the drain.
A successful save does not reduce the initial blast packet. English essence
selection is available. Source: Complete Arcane printed page 135, cited below.
The earlier unselectable notes are superseded by this integration. Remaining
boundaries include external spell-resource loss, prepared-spell identities,
removal/restoration and suppression interactions for the temporary levels,
negative-energy affinity outside native Undead bodies, and all legacy clock
paths. No tests, compilation checks or audits were run.

Unverified temporary energy-drain foundation: a distinct TimedNegativeLevel
record now stores source, victim, expiration and optional lost self spell slot.
The shared negative-level total includes unexpired timed entries, so existing
roll and effective-level penalties consume them. A native application helper
subtracts five current/maximum HP per level, selects available highest-level
self slot capacity per entry and marks death when total negative levels reach
Hit Dice. Shared combat expiry restores the timed HP/capacity penalties without
rolling permanence saves or resurrecting a dead victim. This is preparation for
Utterdark Blast, which remains unselectable until delivery integration. Source:
Complete Arcane printed page 135, cited below, and existing SRD energy-drain
rules. External spell-resource loss, prepared-spell identity handling and all
legacy clock mutation paths remain pending. No tests, compilation checks or
audits were run.

Unverified Utterdark prerequisite implementation: shared native spell-damage
resolution now converts an otherwise applicable NegativeEnergy HP packet against
an undead-body actor into native healing, capped by current maximum HP, rather
than applying damage. Negated, resisted, immune, evaded or absorbed packets do
not heal because their resolved amount is zero. The damage outcome remains zero
and healing facts are recorded; healing does not trigger damage concentration.
This is a prerequisite for Utterdark Blast, not a claim that the essence is
selectable or implemented. Complete Arcane printed page 135 specifies negative
energy healing for undead and two temporary negative levels fading after one
hour. Existing NegativeLevel records currently target 24-hour permanence saves;
they must not be reused without a distinct timed-expiry path. Source:
[primary book mirror](https://files.spawningpool.net/docs/Vault2.0.-.TTRPG-Gamebooks/Dungeons%20%26%20Dragons%20%5Bmulti%5D/D%26D%203.5/Complete%20Arcane.pdf).
Remaining boundaries include temporary negative-level state/expiry, slot loss,
death threshold and the essence's independent Fortitude save. No tests,
compilation checks or audits were run.

Unverified Vitriolic Blast implementation: Complete Arcane printed page 136,
Greater; equivalent spell level 6. A known typed essence freezes acid damage
and bypasses SR, retaining normal ray delivery. A surviving hit target receives
source-bound subsequent 2d6 acid ticks for one round per five frozen class
levels, with no separate save. Each explicit due tick uses current acid
immunity/resistance, resistance-theft overlays, native HP and continuous-damage
concentration handling; duplicate early ticks are rejected. Sources remain
separate rather than inheriting Brimstone's explicit shared burning cap.
Source: [primary book mirror](https://files.spawningpool.net/docs/Vault2.0.-.TTRPG-Gamebooks/Dungeons%20%26%20Dragons%20%5Bmulti%5D/D%26D%203.5/Complete%20Arcane.pdf).
English essence/tick forms are available. Remaining boundaries: automatic round
scheduling, skipped-tick recovery, neutralization/removal, precise interaction
with antimagic/dispelling of the conjured acid, stacking adjudication and other
blast shapes. This records independent source packets without certifying all
same-source stacking cases. No tests, compilation checks or audits were run.

Unverified nausea class-feature execution continuation: the generic acquired
feature executor now rejects nausea for its explicit Knight Challenge, Breath
Weapon, Vitality, Surprise Feint, Rage and Quick Cast action routes. Automatic
Fear Aura resolution is excluded from that attention guard; this operation
resolves eligible nearby targets rather than starting a new action. Dedicated
Paladin Remove Disease and Smite Evil declarations also reject nausea. Shared
aura refresh now applies the same nausea concentration shutdown used by feature
commits, so refresh-based time/position transitions cannot preserve those
concentration records. Source: SRD Nauseated linked below. Independent legacy
consumers and automatic external actor action handling remain pending. No tests,
compilation checks or audits were run.

Unverified nausea swift/immediate continuation: shared swift and immediate
expenditure now rejects nausea before mutating the turn ledger or immediate
reaction debt. Native Ninja Ki Dodge and ghost-power activation, Spellthief
Arcane Sight focus/activation/dismissal, Warlock Imbue Item attempts and Fiendish
Resilience activation also use the attention guard, including legacy activation
paths that do not yet require the reactive ledger. Existing passive resilience
healing, established sensory effects and nonaction concealment resolution are
not removed merely because the actor cannot activate a new ability. Source:
SRD Nauseated linked below. Independent legacy free/standard action consumers
still require integration; this does not certify every action entry. No tests,
compilation checks or audits were run.

Unverified nauseated movement budget: a shared move-action counter now keys
consumption to the actual open own-turn identity. Nauseated self cannot consume
a second move action, and elapsed seconds do not reset the counter. Native Ninja
ethereal horizontal movement consumes this counter atomically with its position
change. An English explicit record operation covers a move action resolved
outside a native movement consumer, without also moving the actor; do not use it
to double-record a native move. Tracked movement before nausea also counts when
nausea begins later in that turn. Ghost Strike activation is attention-requiring
and now rejects nausea despite costing a move action. Source: SRD Nauseated
linked below. Full ordinary movement geometry, every other move-action consumer,
standard/full-round expenditure and legacy untracked turns remain unfinished.
No tests, compilation checks or audits were run.

Unverified nausea concentration continuation: shared feature-state commits now
end original-self controlled spell concentration when self is nauseated. The
existing no-reassert transition starts any declared concentration tail once;
zero-tail spells end, while subsequent commits cannot reset a running tail.
Native Detect Magic sessions, Fascinate, Inspire Competence and Song of Freedom
concentration records are cleared without refunding spent resources. Explicit
Detect Magic and Bard performance action entries also reject nausea through the
shared attention guard. Source: SRD Nauseated linked below. Remaining boundaries:
nonstandard original-caster identifiers, seized concentration/control reactions,
legacy commits that bypass feature-state finish, automatic tail timing and
external actor concentration. Other existing performance ending/lingering rules
remain separate. No tests, compilation checks or audits were run.

Unverified Noxious Blast implementation: Complete Arcane printed page 135,
Greater; equivalent spell level 6. One known typed essence retains normal
untyped blast damage and adds a separate Fortitude save after hit/SR/negation.
Failure records source-bound Nauseated for sixty seconds; explicit nausea
immunity and nonobject Fortitude immunity prevent that aspect. Poison immunity
alone does not, because this invocation is not classified as poison. Existing
native timed-effect dispel and invocation dismissal paths handle its condition.
A shared attention guard now prevents nauseated self from native weapon/ray and
held-touch attacks, ordinary/stolen spell and item/SLA activation, supported
class actions, native Warlock actions, and explicit Concentration skill/Bard
checks. Movement is not globally blocked. English essence and body-immunity
forms expose the rule. Sources: [primary Complete Arcane mirror](https://files.spawningpool.net/docs/Vault2.0.-.TTRPG-Gamebooks/Dungeons%20%26%20Dragons%20%5Bmulti%5D/D%26D%203.5/Complete%20Arcane.pdf)
and [SRD Nauseated](https://www.d20srd.org/srd/conditionSummary.htm#nauseated).
Remaining boundaries: one-move-action-per-turn budget, automatic ending of
ongoing concentration, every independent attention-requiring action consumer,
external actor action execution and initiative-relative expiration. No tests,
compilation checks or audits were run.

Unverified confusion familiar grouping: a source-labelled encounter relationship
can now identify a registered familiar's master. The native Attack Nearest
consumer excludes self's familiar both as a selected victim and from nearest-
creature distance comparisons, following the SRD Confused rule that a familiar
counts as part of self for this behavior. This relationship does not grant
familiar abilities, replace animal-companion selections or assume every companion
is a familiar. English forms require both actors and the relationship source.
Remaining boundaries: familiar replacement/release lifecycle, automatic linking
to character familiar acquisition, transitive relationship validation and
confused external actors. No tests, compilation checks or audits were run.

Unverified confused opportunity execution: explicit/native self attack events
now retain the latest attacked target together with its active confusion source
IDs. Opportunity eligibility accepts that devoted target or a source-valid
retaliation target. The shared opportunity budget issues a one-attack target
permit; native melee execution consumes it even on a miss. This dedicated path
allows the permitted attack outside an own turn without relaxing spell or other
action eligibility. A temporary eligibility context excludes only confusion;
stun, materialization and other shared restrictions remain in force, while the
authoritative state retains confusion. Source: SRD Confused linked below.
Remaining boundaries include complete nonweapon event hooks, external actors,
familiar grouping and generic source-less confusion. No tests, compilation
checks or audits were run.

Unverified confusion behavior provenance continuation: committed own-turn
behavior now stores its active Confused effect IDs. Shared action and weapon
eligibility reject stale behavior when none of those sources remain active.
A genuinely new source after removal requires its own behavior record; surviving
overlapping sources still prevent rerolling. Source-tracked confusion is now
explicitly required by this committing operation. The opportunity expenditure
consumer also rejects confused attacks against creatures with neither an
active-source retaliation trigger nor a current retaliation target record.
Source: SRD Confused linked below. This opportunity predicate remains partial:
last chosen ordinary/forced attack targets need devotion records, and the shared
own-turn guard still prevents off-turn execution. No tests, compilation checks
or audits were run.

Unverified confusion retaliation source continuity: pending retaliation now
retains the exact active Confused effect IDs present when each attack occurred,
rather than only an expiration timestamp. The next own-turn commit requires at
least one of those same effects still to be active. Dispelling an old effect
and applying a new source cannot revive its pending retaliation; overlapping
surviving sources preserve it. The existing explicit Attack Event operation
now records retaliation even when the attack misses, independently of damage;
confirmed incoming weapon-hit recording remains an additional event hook.
Both routes merge attacker/source sets rather than adding duplicate reactions.
Source: SRD Confused linked below. Missing boundaries remain automatic hooks
for every external nonweapon attack, active-turn behavior continuity after
mid-turn reapplication, familiar grouping, external confused actors and
opportunity exceptions. No tests, compilation checks or audits were run.

Unverified confusion retaliation continuation: recording an incoming confirmed
weapon hit against self while a source-tracked Confused effect remains active
now records its attacker and that confusion's expiration. Committing self's
next own-turn confusion behavior consumes unexpired attacker records and forces
Attack Attackers instead of using the percentile result. Native melee weapon
target checks then restrict attacks to those recorded attackers. Multiple
attackers are retained; expired confusion cannot bank a later retaliation.
The existing impossible-behavior operation can resolve inability to retaliate
as Babble. Source: SRD Confused linked below. Remaining boundaries: missed
attacks and nonweapon attacks need source event hooks, generic encounter-only
confusion has no reliable expiration/source record, dispel-and-reapply source
continuity is not yet enforced, and external actors/retaliation spells and
opportunity exceptions remain pending. No tests, compilation checks or audits
were run.

Unverified confusion action-kind continuation: Attack Caster specifically
requires melee/ranged weapons or approaching its caster. Ordinary spell
previews, spell-trigger activation, stolen spell/SLA activation and native
Warlock invocation activation now reject this behavior through a shared guard.
An explicit scene-fact operation can commit Babble when the current forced
Attack Caster, Attack Nearest or Flee Caster behavior is impossible, preserving
the turn identity and preventing another behavior roll. It cannot change an
Act Normally result. English forms expose that resolution. Source: SRD Confused
linked below. Other action-kind constraints, forced retaliation, familiar
handling and off-turn opportunity behavior remain pending. No tests,
compilation checks or audits were run.

Unverified confusion weapon-target continuation: native melee weapon routines
now enforce the committed own-turn behavior. Normal action permits the ordinary
attack path; Babble and Flee Caster reject attacks. Attack Caster requires one
unambiguous caster identity from the active source-tracked Confused effects.
Attack Nearest compares the selected opponent against all registered nondead,
nonobject creatures on the actor's current plane, permits equal-distance ties,
and cannot bypass a nearer creature merely because it is inaccessible. Existing
weapon reach/path gates still apply; inability to make the mandated attack
requires babbling rather than choosing another target. Source: SRD Confused
linked below. Remaining boundaries include familiar-as-self grouping, creatures
not registered in the encounter, generic confusion sources lacking caster IDs,
retaliation overrides, movement toward the caster, ranged weapons, spell/action
kind constraints and opportunity exceptions. This is partial confusion execution,
not a completed shared condition system. No tests, compilation checks or audits
were run.

Unverified confusion turn continuation: self can now commit a typed confusion
behavior once per actual open own turn using the shared reactive-action turn
identity. The same turn cannot reroll, including after confusion ends and is
reapplied. Shared native action eligibility requires a current committed result
while confused and rejects actions on a Babble result. The record does not
impose a numeric AC penalty or mark the target helpless. English forms separate
committing self's behavior from the external-actor behavior-table query. Source:
[SRD Confused](https://www.d20srd.org/srd/conditionSummary.htm#confused).
Remaining boundaries: non-Babble results still need action-kind and target
constraints, forced retaliation and opportunity exceptions; some independent
legacy consumers do not use the shared action guard. Off-turn actions while
confused are currently rejected by that guard until a dedicated opportunity
consumer supports the condition. No tests, compilation checks or audits were run.

Unverified Bewitching Blast implementation: Complete Arcane printed page 132,
Greater; equivalent spell level 4. The native known-essence selector freezes
this equivalent level and leaves blast damage untyped. An eligible hit target
makes an independent Will save after SR/negation resolution; mind-affecting
immunity excludes confusion without changing otherwise applicable initial
damage. Failure records source-bound Confused for six seconds, available to
native condition, touch-dispel and invocation-dismissal consumers. A typed
ConfusionBehavior query and English form map a supplied start-of-turn percentile
to attack caster, normal action, babble, flee caster or attack nearest. Sources:
[primary Complete Arcane mirror](https://files.spawningpool.net/docs/Vault2.0.-.TTRPG-Gamebooks/Dungeons%20%26%20Dragons%20%5Bmulti%5D/D%26D%203.5/Complete%20Arcane.pdf)
and [SRD Confused](https://www.d20srd.org/srd/conditionSummary.htm#confused).
This remains partial: the behavior query does not constrain generic action
consumers, prevent rerolling within a turn, select the nearest creature/familiar,
execute flight, or enforce attacker retaliation and opportunity restrictions.
Those are missing shared confusion logic, not completed mechanics. Expiration
still uses encounter seconds. No tests, compilation checks or audits were run.

Unverified ongoing blast dismissal: an explicit standard-action, gesture-based
operation now dismisses a self-created native blast essence's ongoing timed
conditions or Brimstone burning by original casting ID. It requires a capable
caster and effects within the source's frozen range on the same plane; it cannot
reverse initial HP damage or remove another invocation source. The original
instantaneous event being ended does not prevent dismissing its still-active
native consequence. English forms expose the source ID and action/gesture
facts. Sources: Complete Arcane printed page 8, "Warlock Invocations," permits
dismissing any invocation as a standard action; [SRD dismissal](https://www.d20srd.org/srd/magicOverview/spellDescriptions.htm#duration)
requires range and a gesture when there is no verbal component. Suppressed
sources retain their records until dismissal; dismissal does not refund earlier
actions. Generic action-budget enforcement, alternate invocation sources and
non-native spell-effect consequences remain pending. No tests, compilation
checks or audits were run.

Unverified Brimstone dispelling continuation: the shared native touch-dispelling
candidate list now includes each unexpired Brimstone burning source on its
actual victim, using its original frozen caster level and casting ID. The
existing descending-caster-level checks can remove one source on success,
including its suppression record; other overlapping burns remain independent.
English dispel inputs expose these source IDs and target actors. Already-ended
instantaneous blast events do not hide their still-active burning consequence.
Other native timed blast conditions already enter this dispel path through
ActiveSpell records; their initial HP damage is not reversed. Source: Complete
Arcane's invocation spell-like classification and the SRD spell-like/dispel
rules cited elsewhere. This integrates the existing native Dispel touch impact,
not every generic targeted/area dispel consumer. Automatic area-antimagic
geometry and full initiative scheduling remain pending. No tests, compilation
checks or audits were run.

Unverified blindness precision trigger continuation: native blind/blinded target
conditions now count as denied Dexterity for Rogue/Spellthief Sneak Attack and
Ninja Sudden Strike, with all other feature eligibility gates preserved. An
invisible attacker against a natively blinded target no longer requires an
unrelated current invisibility observation record before computing zero extra
invisibility attack/AC advantages; shared blindness AC remains responsible for
its own contribution. This prevents an observation-input requirement from
blocking an otherwise supported attack against a source-tracked blinded target.
Source: the SRD Blinded and Invisible conditions and the existing cited class
precision rules. Defensive alternative senses, applicable Blind-Fight defenses
and dodge-bonus provenance remain explicit unfinished boundaries. No tests,
compilation checks or audits were run.

Dragon 353 research continuation: publisher archive search results identify a
March 6, 2007 discussion opened by Armitage with a reply by Magagumo. The body
and any author/editor attribution remain unavailable; this does not establish
an official correction. The D&D Tools issue page links to an Archive.org copy,
but the linked document was inaccessible through the current retrieval paths.
No variant mechanics were enabled from these discovery records.

Unverified Brimstone lifecycle continuation: source-specific suppression facts
now mute due burning packets without deleting their sources or extending their
expiration. Suppressed ticks are consumed without banked damage; an unsuppressed
overlapping due source can still supply the single shared packet. Source:
[SRD Antimagic](https://www.d20srd.org/srd/specialAbilities.htm#antimagic).
The explicit suppression control represents antimagic at the ongoing effect,
not suppression of its original caster after delivery. Expired and extinguished
sources drop their suppression records. Any registered capable burning actor
can now use its own explicitly available full-round action to extinguish its
flames; stunned, dazed and nauseated actors are also rejected. External actor
action budgets and automatic antimagic-area geometry remain pending. Expired
flames cannot justify an extinguishing action. The existing six-second damage
cap remains a clock-based approximation of initiative-relative rounds, and
missed tick recovery remains unimplemented. No tests, compilation checks or
audits were run.

Unverified Brimstone Blast implementation: Complete Arcane printed page 132
([primary book mirror](https://files.spawningpool.net/docs/Vault2.0.-.TTRPG-Gamebooks/Dungeons%20%26%20Dragons%20%5Bmulti%5D/D%26D%203.5/Complete%20Arcane.pdf)).
One known lesser essence uses equivalent level 3 and fire damage. Following a
hit and SR/negation resolution, a separate Reflex save determines ignition;
initial damage is independent of that save. Source-bound burns persist for one
round per five frozen class levels. Explicit due ticks apply one shared 2d6 fire
packet per victim per six-second interval, with current native energy immunity,
resistance, theft overlays, HP and continuous-damage concentration handling.
Overlapping sources cannot multiply that packet. A capable self actor may spend
an explicitly available full-round action to extinguish all such flames, without
another Reflex save. English forms expose essence, burning and extinguishing.
Pending boundaries: initiative-relative scheduling, skipped tick recovery,
full action-budget enforcement, extinguishing for externally controlled actors,
antimagic suppression of ongoing burns, and modifications to effective class
level. The clock requires explicit tick resolution; it does not automatically
apply missed damage or certify a complete recurring-effect scheduler. No tests,
compilation checks or audits were run.

Unverified precision-damage sensory continuation: a shared native Scout
blindsight predicate now checks the current recorded sensory context, range,
plane, line of effect and consciousness. Rogue/Spellthief Sneak Attack and Ninja
Sudden Strike use it to remove the visual-concealment exclusion, including an
Obscured path with line of effect. Blind attackers without functioning native
Scout blindsight cannot receive these precision dice or Scout Skirmish dice.
Explicit discernible-anatomy and reachable-vitals facts remain required, along
with each feature's independent positioning, equipment and immunity rules.
This also prevents a successful Blind-Fight reroll alone from granting precision
damage against an unseen target. Source: the SRD Blindsight/Blindsense section
linked below and each class's existing cited precision-damage text. Concealment
facts here represent visual concealment; separate nonvisual miss effects and
other blindsight sources remain unsupported. No tests, compilation checks or
audits were run.

Unverified Scout sensory attack integration: the native Scout perception form
now records target-specific sensory blockage and vacuum facts for the current
encounter second. Weapon and unwilling touch blindness concealment, and the
blindness minimum for Eldritch Blast concealment, consult these facts and rerun
the native Scout sense query against current positions, planes, consciousness,
class level and line of effect. Only functioning Scout 20 blindsight negates
this blindness concealment; Scout 10 blindsense and Warlock Voidsense do not.
Missing or stale sensory context grants no exception. Source:
[SRD Blindsight and Blindsense](https://www.d20srd.org/srd/specialAbilities.htm#blindsightAndBlindsense),
and Complete Adventurer Scout as cited in the existing Scout implementation.
Other blindsight sources, defensive Dexterity restoration, precise-damage
eligibility and other visual concealment sources still need integration; this
change does not infer those from a descriptive vision string. No tests,
compilation checks or audits were run.

Unverified blind melee continuation: native weapon and unwilling held-touch
attacks consume target-bound, current-second queued concealment percentiles.
After an otherwise successful attack by a blind actor, 50% concealment can miss;
weapon hit riders do not resolve and held charges remain held on this miss.
A matching native Blind-Fight feat grants one reroll of a failed concealment
percentile for these melee attacks. English forms expose both inputs. Source:
[SRD Blind-Fight](https://www.d20srd.org/srd/feats.htm#blindFight) and the Blinded
condition cited below. Roll queue consumption is committed with the attack,
including ordinary misses; invalid or missing required facts reject the action.
Alternative senses, general concealment unrelated to blindness, opportunity
attack restrictions and Blind-Fight darkness movement benefits remain pending.
No tests, compilation checks or audits were run.

Unverified shared blindness continuation: the native derived movement map now
halves each available speed after invocation movement grants. Derived Search and
Strength/Dexterity-based skill totals take -4; the explicit Spot check consumer
rejects checks while blind as automatic visual failures. These follow the
[SRD Blinded condition](https://www.d20srd.org/srd/conditionSummary.htm#blinded).
The default physical-skill penalty has no GM exception selector yet for the
SRD's "most" qualification or long-term adaptation. Native Eldritch Blast rays
now require 50% concealment resolution when their attacker is blind, regardless
of a lower supplied concealment chance; the existing percentile input is reused.
Alternative senses that remove concealment still need explicit support. Weapon
and held-touch outgoing concealment, vision-dependent non-Spot activities and
shared tactical movement consumers remain unfinished. These additions supersede
only the corresponding pending items in the earlier Beshadowed note. No tests,
compilation checks or audits were run.

Unverified Beshadowed Blast implementation: Complete Arcane, printed page 132
([primary book mirror](https://www.rpg.korliane.org/DnD/Supplements/d20/Complete%20Series/Complete%20Arcane.pdf)).
A known lesser essence uses equivalent spell level 4 and retains normal blast
damage. After an eligible living target is hit and SR/negation resolves, a
separate Fortitude save can create a source-bound Blinded condition for six
seconds. Native condition consumers recognize both blind and blinded names;
vision queries and native weapon, touch and blast AC now consume this state.
The AC contribution is -2 plus loss of positive Dexterity, with Dexterity loss
not duplicated when stunned. Native invisibility attack terms do not add sight-
based advantages against a blind observer. The condition remains partial:
automatic attack concealment, movement reduction, Search/other skill penalties,
dodge AC provenance and alternative-sense/Blind-Fight exceptions still require
shared implementation. Six-second expiry uses the existing encounter clock;
initiative-relative expiration is not certified. No tests, compilation checks
or audits were run for this addition.

Unverified Hellrime Blast update: one known typed lesser essence now converts
the blast's damage to cold and raises its equivalent spell level to 4, including
when combined with Eldritch Spear. Native cold resistance/immunity and SR resolve
through the existing energy-damage consumer. A surviving eligible hit target
makes a separate Fortitude save at the frozen DC; failure creates a source-bound
-4 Dexterity penalty lasting 600 seconds. This follows the full invocation text,
not the abbreviated list's conflicting -2. Cold resistance/immunity alone does
not eliminate the separate Dexterity aspect; nonobject Fortitude immunity does.

A distinct typed Hellrime condition prevents multiple copies from adding their
Dexterity penalties while retaining each expiration. It also avoids suppressing
unrelated ability penalties. The shared effective-score consumer projects the
current penalty into native character/encounter Dexterity-dependent calculations;
it is a penalty, not permanent ability damage or a critical damage multiplier.
English essence controls and existing conditional-save input expose the path.
Sources: CAr p.134 Hellrime Blast, pp.8-9 combination rules,
https://manuals.plus/m/4df1346131751b0af50f2a710941fcba0f88653149308b58b32273bc2d8d0078.pdf;
official CAr errata p.1 primary-text rule,
https://www.scribd.com/document/511430654/Complete-Arcane-Errata-03-16-2005.
Complete ability-zero incapacitation, generic specialized penalty immunity,
all external-stat-block updates and all-purpose essence dispelling remain
pending. No tests, compilation checks or audits were run; work is unverified.

Unverified Frightful Blast update: one typed known essence can now produce a
second-level-equivalent frightful ray, alone or with Eldritch Spear. After
ordinary damage/SR, a surviving eligible target makes a Will fear save at the
frozen DC. Failure adds one minute of source-bound Shaken; damage is unchanged
on either save result. Mind-affecting immunity, registered fear immunity,
mindlessness and native Aura of Courage are respected. An already shaken or
more severely frightened target does not receive refreshed/escalated fear from
this aspect. The shared fear-save consumer retains applicable morale defenses.

The native Shaken condition now participates in shared condition lookup and
fear penalties: derived skills/saves/initiative, effective encounter saves,
spell saves and supported melee/touch/blast attacks apply one fear penalty.
Different severity labels do not add multiple -2 fear penalties. Weapon damage
keeps Sickened's separate penalty; Shaken does not gain a weapon-damage penalty.
English essence selection and conditional save controls expose the feature.
Sources: CAr p.134 Frightful Blast, pp.8-9 essence combination,
https://manuals.plus/m/4df1346131751b0af50f2a710941fcba0f88653149308b58b32273bc2d8d0078.pdf;
SRD conditions, https://www.d20srd.org/srd/conditionSummary.htm#shaken.
Arbitrary ability checks, all externally entered bonus provenance, specialized
fear effects and other essence consumers remain pending. No tests, compilation
checks or audits were run; implementation remains partial/unverified.

Unverified sickness consumer correction: source inspection confirms native self
skills already subtract Sickened once through the derived condition pipeline;
the shared skill resolver must not subtract it again. Derived initiative now
also subtracts the existing condition/negative-level ability-check penalties,
so an active Sickening Blast affects this Dexterity check as required. Existing
weapon attack/damage and save consumers continue to use the shared condition.

A distinct typed Sickened immunity can now be registered through English scene
defense controls. Sickening Blast respects that immunity independently of Poison
immunity: its sickness is not automatically classified as poison. Ghoul Touch's
stench exposure discovery also respects Sickened immunity in addition to its
existing poison-immunity exclusion; obsolete pending exposures use the existing
refresh/cleanup path. This does not remove an unrelated prior condition when
recording an immunity. Sources: SRD Sickened,
https://www.d20srd.org/srd/conditionSummary.htm#sickened;
CAr p.135 Sickening Blast,
https://manuals.plus/m/4df1346131751b0af50f2a710941fcba0f88653149308b58b32273bc2d8d0078.pdf.
Arbitrary ability checks, automatic immunity grants from every class/creature,
and all generic condition-application paths remain pending. No tests, compilation
checks or audits were run; this remains partial/unverified implementation.

Unverified Sickening Blast update: the native blast activation now accepts one
typed essence choice, requiring the invocation to be known. Sickening Blast
raises the blast's equivalent level to 2, can combine with Eldritch Spear and
freezes the corresponding Charisma-based save DC. A specifically recognized
Ability Focus (Eldritch Blast) feat adds its +2; ordinary Spell Focus is not used.
After a ray hit, ordinary damage/SR resolution remains independent of the
sickening aspect. An eligible living surviving target makes Fortitude against
the frozen DC; success leaves damage unchanged, while failure creates a native
source-bound Sickened condition for 60 seconds and records the save outcome.
Resisted/immune, nonliving or already-sickened targets do not gain/refresh sickness.
Existing sickness durations are not extended by another sickening aspect.
Native condition consumers supply the usual sickness penalties without stacking
multiple copies. English controls expose essence choice and the conditional save.
Sources: CAr p.135 Sickening Blast, pp.8-9 essence/shape combination,
https://manuals.plus/m/4df1346131751b0af50f2a710941fcba0f88653149308b58b32273bc2d8d0078.pdf;
official CAr errata p.1,
https://www.scribd.com/document/511430654/Complete-Arcane-Errata-03-16-2005.
Other essences, generic parameterized Ability Focus selections, specialized
sickness immunity and complete essence dispelling remain pending. No tests,
compilation checks or audits were run; coverage remains partial/unverified.

Unverified Eldritch Spear update: a typed blast-shape choice now modifies native
Eldritch Blast activation. The shape must already be in the chronological known
invocation set and cannot be applied to a sustained invocation. It freezes a
250-foot range without range increments and equivalent spell level 2 in the
event's independent native blast parameters; the unmodified ray retains 60 feet
and level 1. Defensive Concentration therefore uses DC 17 and activation injury
checks use DC 12 + damage for the spear. Source CL and base blast damage are
unchanged. The same native ray delivery uses the frozen range rather than the
base catalog profile, preserving SR, concealment, critical and incorporeal rules.
English controls distinguish learning the shape from selecting it for one blast.
Sources: CAr p.133 Eldritch Spear,
https://manuals.plus/m/4df1346131751b0af50f2a710941fcba0f88653149308b58b32273bc2d8d0078.pdf;
official CAr errata p.1 (shape/essence equivalent level),
https://www.scribd.com/document/511430654/Complete-Arcane-Errata-03-16-2005.
Other shapes, essence combinations, SLA metamagic feats and complete ray action
scheduling remain pending. No tests, compilation checks or audits were run;
implementation remains partial/unverified.

Unverified Eldritch Blast incorporeality update: the unmodified ray now reads
registered actor incorporeal subtypes independently from visibility and plane.
A corporeal source hitting an incorporeal target must pass a separate 50%
damage-ignore check after the ordinary attack/concealment checks. The blast is
magical untyped damage, not a force effect; seeing the target does not remove
this defense. A source that is itself incorporeal does not make this check.
Incorporeal targets cannot take a critical hit even if their generic body
immunity entry omitted that subtype-based rule. An ignored hit commits zero
damage, ends the event, ends Walk Unseen and cannot be retried. English delivery
controls expose a distinct percentile so concealment is never reused for it.
Sources: SRD Incorporeality,
https://www.d20srd.org/srd/specialAbilities.htm#incorporeality;
CAr p.7 Eldritch Blast,
https://manuals.plus/m/4df1346131751b0af50f2a710941fcba0f88653149308b58b32273bc2d8d0078.pdf.
Automatic subtype projection from every transformation, incorporeal movement
inside objects and alternate force/essence exceptions remain pending. This is
the basic blast consumer; it does not generalize all spell damage. No tests,
compilation checks or audits were run; implementation remains unverified.

Unverified Eldritch Blast ray delivery update: a dedicated native consumer now
requires an unresolved activated blast in the same encounter second, another
registered nonobject target, same plane, a clear/visually obscured path and range
at most 60 feet. It resolves ranged touch attack, natural 1/20, declared shooting
into melee (-4 unless native Precise Shot), one concealment percentile, and
20/x2 critical confirmation where the target is not critical-immune. Current
observer facts supply invisible attack/Dexterity terms; Blind-Fight's melee-only
exception no longer cancels these terms for the ray.

A miss or concealment failure ends the event with zero damage. A hit binds the
single target, resolves the existing native SR and damage/HP consumer, and ends
the event. Both Spell Penetration feats contribute when frozen at activation.
Walk Unseen ends on the actual ray attack, including a miss. The pending-event
ledger and ended flag prevent reuse and cross-round storage. English controls
expose the complete unmodified creature-ray submission, including SR, rolled
damage and massive-damage saves. Sources: CAr pp.7-8 Eldritch Blast/Table 1-1,
https://manuals.plus/m/4df1346131751b0af50f2a710941fcba0f88653149308b58b32273bc2d8d0078.pdf;
official CAr errata p.1,
https://www.scribd.com/document/511430654/Complete-Arcane-Errata-03-16-2005.
Object half damage, blast shapes/essences, weaponlike-spell precision/feats,
full threat/cover/lighting inference, incorporeal ray miss chance, ranged tactical
variants and complete activation-to-delivery action scheduling remain pending.
Range/concealment/engagement are current scene facts, not an initiative proof.
No tests, compilation checks or audits were run; this is unverified partial work.

Unverified Eldritch Blast activation update: official CAr errata dated 2005-03-16
supersedes the original half-class-level equivalence and non-invocation wording.
The unmodified blast is now an at-will first-level-equivalent native invocation,
available at Warlock 1 without consuming a learned choice. Shared activation
applies somatic/ASF, defensive Concentration DC 16 and injury DC 11 + damage.
Successful activation freezes class-level CL, SLA origin and base damage dice
1/2/3/4/5/6/7/8/9 at levels 1/3/5/7/9/11/14/17/20, respectively. It creates
an instantaneous untyped 60-foot ray event, not a persistent skill effect or slot
spell. The native spell profile has no class spell-list entry. A dedicated event
guard prevents generic target-defense submission from bypassing ray delivery.
English activation controls expose the blast and report its frozen event ID.
Sources: CAr pp.7-8 and Table 1-1,
https://manuals.plus/m/4df1346131751b0af50f2a710941fcba0f88653149308b58b32273bc2d8d0078.pdf;
Wizards of the Coast Complete Arcane Errata p.1 (2005-03-16), mirrored at
https://www.scribd.com/document/511430654/Complete-Arcane-Errata-03-16-2005.
Ray attack delivery is the next required consumer and is not implemented by
registration. SR penetration, critical/concealment handling, object half damage,
blast shapes/essences, SLA feats and prestige advancement remain pending. This
does not certify a usable complete blast attack. No tests, compilation checks
or audits were run; implementation remains partial/unverified.

Unverified Walk Unseen spell-commit update: ordinary native spell casting now
offers an explicit perceived-foe classification in the English commit form. A
completed non-touch spell that targets/includes a perceived foe removes Walk
Unseen in the same committed casting transition, before target saves, SR or
damage outcomes. A later failed save/penetration/damage outcome cannot restore
invisibility. Without the declaration, ally-only/indirect actions retain it.
Invalid casting still rejects atomically. Held touch spells require actual
hostile touch delivery instead, and companion sharing/dormant weaving are not
misclassified as an immediately completed foe spell by this wrapper.

Source inspection also establishes that existing Flurry and native channel
attack loops feed each attack the previous attack's updated state: the first
creature attack removes Walk Unseen, so later attacks do not inherit this
source's invisible-melee benefits. This is implementation reasoning, not a
runtime verification claim. Sources: SRD Invisibility,
https://www.d20srd.org/srd/spells/invisibility.htm;
CAr p.136 Walk Unseen,
https://manuals.plus/m/4df1346131751b0af50f2a710941fcba0f88653149308b58b32273bc2d8d0078.pdf.
Automatic foe/area inference, other casting/item/SLA paths and quiescent release
still need integration; the existing explicit external-hostile-action consumer
remains available. No tests, compilation checks or audits were run.

Unverified Walk Unseen update: the learned lesser invocation now uses the native
second-level-equivalent sustained activation path for 24-hour self invisibility,
including suppression, standard dismissal and Dispelling Touch. Shared native
invisibility consumers recognize this source independently of Ninja ki. Current
observer facts control invisible melee +2 attack, Dexterity/dodge denial,
Blind-Fight and Uncanny Dodge; incoming invisibility concealment and supported
Sneak Attack/Sudden Strike qualification use the same source predicate.
Native weapon melee and unwilling held melee touch attacks end Walk Unseen on
the committed attack, even a miss, preserving that attack's invisibility benefit.
The held-touch path now also applies the shared invisible-melee terms. Attacks
on objects do not remove this source. Ninja's separate invisibility is preserved.

English controls expose Walk Unseen, current observer facts and an explicit
external direct-attack/foe-spell transition for unsupported hostile action paths.
Indirect harm, unattended-object actions and ally-only spells are not treated as
invisibility-breaking attacks. Sources: CAr p.136 Walk Unseen,
https://manuals.plus/m/4df1346131751b0af50f2a710941fcba0f88653149308b58b32273bc2d8d0078.pdf;
SRD Invisibility, https://www.d20srd.org/srd/spells/invisibility.htm.
Automatic hostile-spell/area classification, ranged attacks, full-attack timing,
gear visibility/Hide/Spot and all indirect-action classification remain pending.
Existing shared observer/storage names retain Ninja terminology for compatibility.
No tests, compilation checks or audits were run; coverage remains partial.

Unverified Spiderwalk update: the learned least invocation now activates for
24 hours through the native second-level-equivalent invocation path, including
ASF, defensive/injury Concentration, suppression, dismissal and Dispelling Touch.
Derived movement gains climb 20 without overwriting a faster existing climb
source. The derived skill pipeline adds the climb-speed +8 racial Climb bonus
using normal same-type stacking; the existing native skill consumer consequently
permits Climb take 10 under stress. Source expiry or suppression removes only
these contributions. English controls expose activation and a source profile.

The profile distinguishes free-hand, conscious/capable surface traversal from
the continuing protection against mundane/magical webs. It reports check-free
vertical/ceiling traversal, retained Dexterity, no special climbing attack bonus
and the prohibition on climbing runs. It does not turn a web exception into
immunity to all entanglement. Sources: CAr p.135 Spiderwalk,
https://manuals.plus/m/4df1346131751b0af50f2a710941fcba0f88653149308b58b32273bc2d8d0078.pdf;
SRD Spider Climb and Climb,
https://www.d20srd.org/srd/spells/spiderClimb.htm,
https://www.d20srd.org/srd/skills/climb.htm.
Native vertical/ceiling movement, wall position/falling, climbing-specific attack
context and source-bound web hazard removal remain pending. Web immunity is
reported by the source profile and does not automatically delete ambiguous
encounter conditions. No tests, compilation checks or audits were run;
implementation remains partial/unverified.

Unverified Fell Flight update: the native lesser invocation now activates for
24 hours, using equivalent spell level 3 for defensive Concentration DC 18 and
injury DC 13 + damage. Existing known-invocation, somatic/ASF, suppression,
standard dismissal and Dispelling Touch rules apply. While active, derived
movement gains a fly speed equal to current resolved land speed. Another faster
flight source is preserved rather than overwritten. Suppression, expiry or
dispelling removes only this source on recalculation; unrelated flight remains.
An English source-profile query reports Fell Flight's own current speed and
good maneuverability without assigning that maneuverability to a different,
faster source. Source: CAr p.134 Fell Flight,
https://manuals.plus/m/4df1346131751b0af50f2a710941fcba0f88653149308b58b32273bc2d8d0078.pdf.
This implements activation and speed/profile projection. Native altitude,
three-dimensional movement/turning, load restrictions, flight-source selection
and falling after flight ends remain pending. Derived fly speed alone is not
claimed as a complete flight action resolver. No tests, compilation checks or
audits were run; implementation remains partial/unverified.

Unverified Voidsense update: the learned lesser invocation now activates for
24 hours and contributes 30-foot blindsense to derived vision. Its native
location query requires a conscious observer, a registered other target,
same plane, distance at most 30 feet, line of effect and explicit suitable
nonvisual sensory conditions. Visual obscurity alone does not block it; a
transparent solid barrier still blocks line of effect. Successful location
reports the target square without a Spot/Listen roll, while retaining concealment
miss chance and unseen-attack Dexterity rules rather than claiming visual sight.
The shared activation path now obtains equivalent spell level per invocation:
Voidsense uses fourth-level defensive DC 19 and injury DC 14 + damage, while
the earlier second-level invocations retain DC 17 and 12 + damage. Suppression,
expiration, standard dismissal and Dispelling Touch also consume Voidsense's
native record. English controls expose activation and location separately.
Sources: CAr p.136 Voidsense,
https://manuals.plus/m/4df1346131751b0af50f2a710941fcba0f88653149308b58b32273bc2d8d0078.pdf;
SRD Blindsight and Blindsense,
https://www.d20srd.org/srd/specialAbilities.htm#blindsightAndBlindsense.
This is a location consumer; automatic hidden-square attack selection and full
sensory scene inference remain pending. The generic body/HP system still limits
supported observer states. No tests, compilation checks or audits were run;
coverage remains partial and unverified.

Unverified Warlock vision-invocation update: Devil's Sight and See the Unseen
now use native known-invocation activation with 24-hour duration, somatic/ASF,
defensive and injury Concentration, suppression, dismissal and Dispelling Touch.
Derived vision lists the active modes. A native visibility query resolves
Devil's Sight as normal vision through ordinary or magical darkness within
30 feet. See the Unseen permits invisible/ethereal perception as See Invisibility
and ordinary-darkness darkvision to 60 feet; it does not defeat magical darkness.
The two active effects can cooperate without conflating darkness and invisibility.

The query retains consciousness, blindness, path, range and plane constraints.
An otherwise-visible scene fact is required for hiding/other obstructions. A
transparent physical barrier can permit sight without granting an attack path;
perceiving an Ethereal target from Material does not grant cross-plane attacks.
English activation, vision-query and dispel controls expose the native paths.
Sources: CAr p.133 Devil's Sight and p.135 See the Unseen,
https://manuals.plus/m/4df1346131751b0af50f2a710941fcba0f88653149308b58b32273bc2d8d0078.pdf;
SRD See Invisibility, https://www.d20srd.org/srd/spells/seeInvisibility.htm.
This query does not automatically rewrite all attack concealment/targeting facts.
Other vision sources, complete Spot/Hide and lighting scene inference, and aura
discovery remain pending. The existing skill-invocation record name is retained
for serialized compatibility; these vision effects grant no skill bonus.
No tests, compilation checks or audits were run; coverage remains partial.

Unverified Warlock Detect Magic update: a class-specific at-will activation now
uses the native source-bound Detect Magic session. Warlock 2 qualifies, caster
level equals Warlock class level, and concentration lasts up to one minute per
level. No Spellthief daily use is spent on success or failure. Spellthief's
separate activation retains its Charisma-based daily expenditure. A session
records the actual source class; multiclass characters select one activation
source and cannot overlap detection sessions or combine resource pools.
Shared consumers preserve staged six-second studies, area changes, barriers,
residual auras, Spellcraft checks and activation/ongoing damage Concentration.
English controls expose both sources and shared session resolution. This class
SLA has no components or invocation armor failure; paralysis alone does not stop
its mental activation/concentration. Rage explicitly blocks concentration.
Sources: Complete Arcane p.8 Detect Magic,
https://manuals.plus/m/4df1346131751b0af50f2a710941fcba0f88653149308b58b32273bc2d8d0078.pdf;
SRD Detect Magic and Spell-Like Abilities,
https://www.d20srd.org/srd/spells/detectMagic.htm,
https://www.d20srd.org/srd/specialAbilities.htm#spellLikeAbilities.
Scene aura facts and SLA suppression are explicitly supplied. Automatic scene
discovery, all action/concentration interruptions and general detection across
other class sources remain pending. Existing session/API storage names remain
compatible with earlier Spellthief records; absent source class means Spellthief.
No tests, compilation checks or audits were run; implementation is unverified.

Unverified Dark One's Own Luck live-save update: native spell-defense lookup and
the shared Engine effective-save/effective-save-bonus consumers now refresh the
invocation contribution in a temporary read-only context. Once initial provenance
is explicitly established, these consumers handle current Charisma, selected
save, expiry, suppression and dispelling automatically. The calculation subtracts
the prior included increment and adds the currently stacked derived difference;
registered base totals are preserved, and no revision/action/resource transition
is created merely to query or resolve a save. Existing consumers include native
breath saves, supported poison, Defensive Roll and Slippery Mind paths.
An active invocation without initialized provenance rejects the self-save query
instead of silently omitting or double-counting a bonus. New manual self-save
entry still resets provenance. Source: CAr p.133 Dark One's Own Luck,
https://manuals.plus/m/4df1346131751b0af50f2a710941fcba0f88653149308b58b32273bc2d8d0078.pdf.
This supersedes the prior manual-refresh requirement for the named consumers.
Direct low-level save helpers and external stat blocks are not all routed through
the Engine context; unmodeled external Luck bonuses still require an accurate
initial character/provenance basis. Full save-system integration remains pending.
No tests, compilation checks or audits were run; work remains unverified.

Unverified Dark One's Own Luck encounter-save synchronization update: an explicit
native transition now compares current derived saves with the same character
without this invocation. The difference includes typed Luck stacking rather than
blindly adding the full Charisma bonus. It replaces the previously synchronized
Fortitude/Reflex/Will increments in registered self saves, preserving unrelated
encounter adjustments. Repeated synchronization does not add the bonus again.
Choice changes, expiration, suppression, dispelling and Charisma changes can be
reconciled through the same transition; zero current contribution removes the
old synchronized bonus. Re-entering manual self saves clears the provenance.
English controls require an initial declaration that entered saves exclude this
invocation and all competing Luck sources are represented in the character.
Source: CAr p.133 Dark One's Own Luck,
https://manuals.plus/m/4df1346131751b0af50f2a710941fcba0f88653149308b58b32273bc2d8d0078.pdf.
This is explicit synchronization, not automatic live refresh. Call it after the
listed changes before resolving another encounter save. Unmodeled external Luck
bonuses cannot be inferred from an opaque manually entered total. Full automatic
provenance-aware saving throw integration remains pending. No tests, compilation
checks or audits were run; changes are partial/unverified.

Unverified Dark One's Own Luck update: the native invocation activation path now
requires one Fortitude, Reflex or Will choice. A successful activation replaces
the previous choice for 24 hours; failure leaves the previous choice and duration
intact. The derived save pipeline applies a Luck bonus equal to positive current
Charisma modifier, capped by current Warlock class level. Existing Luck bonuses
use ordinary typed stacking rather than addition; negative Charisma grants no
penalty. Recasting cannot benefit two save categories simultaneously.
The existing somatic/armor failure, defensive/injury Concentration, suppression,
standard-action dismissal and Dispelling Touch consumers also handle this
second-level-equivalent invocation. English forms expose its save choice and
dispel check. Source: CAr p.133 Dark One's Own Luck and p.7 Invocations,
https://manuals.plus/m/4df1346131751b0af50f2a710941fcba0f88653149308b58b32273bc2d8d0078.pdf.
The derived character saves include the bonus, but manually registered encounter
save values are not automatically rewritten or presumed to exclude it. Automatic
encounter save synchronization with explicit already-included Luck provenance
remains pending, along with general Dispel Magic and aura discovery. Do not
interpret this derived-save consumer as complete automatic save execution.
No tests, compilation checks or audits were run; coverage remains partial.

Unverified skill-invocation dispel integration: native Dispelling Touch now
includes unexpired Beguiling Influence and Leaps and Bounds on self in its
existing highest-CL-first candidate sequence. Stable native effect IDs distinguish
these records from spell-condition castings. Each dispel check uses the retained
activation CL for DC 11 + CL and the dispelling event's own capped CL; natural
1/20 do not override this check. Its first successful dispel removes that single
invocation record and ends its derived skill bonuses, without touching other
effects or carried items. Failed checks retain the effect. Existing frozen
spell-event resolution prevents resubmitting the same resolved target event.
English spell-defense, ordinary held-touch and channeling forms expose the
required per-effect dice. Suppression does not change original CL or expiration,
and ending suppression cannot restore an invocation that was dispelled.
Sources: CAr p.7 Invocations (spell-like abilities are dispellable),
https://manuals.plus/m/4df1346131751b0af50f2a710941fcba0f88653149308b58b32273bc2d8d0078.pdf;
SRD Dispel Magic, https://www.d20srd.org/srd/spells/dispelMagic.htm.
This extends the existing Dispelling Touch consumer only; general targeted/area
Dispel Magic, external skill-invocation recipients and aura discovery remain
pending. No tests, compilation checks or audits were run; work is unverified.

Unverified Warlock invocation interruption update: Beguiling Influence and
Leaps and Bounds activation now accept typed injury checks tied to resolved
current-second weapon hits on self. Each distinct damaging hit requires its
own Concentration check at DC 10 + actual damage + 2 (the invocation's equivalent
spell level). Duplicate, cancelled, stale, non-self and zero-damage hits are
rejected. Any failed check commits an unsuccessful activation without refreshing
an older effect. Existing damage is never applied twice. The native API accepts
100 injury checks; English controls expose four. Source: CAr p.7 Invocations,
pp.132/134 named invocation descriptions,
https://manuals.plus/m/4df1346131751b0af50f2a710941fcba0f88653149308b58b32273bc2d8d0078.pdf;
SRD Concentration, https://www.d20srd.org/srd/skills/concentration.htm.
Opportunity attack generation, association of a hit with the activation window,
incapacitating interruptions and nonweapon damage remain pending. No tests,
compilation checks or audits were run; changes remain partial/unverified.

Unverified Warlock skill-invocation execution update: learned Beguiling Influence
and Leaps and Bounds now activate natively as at-will standard actions. Both
retain their original class-level CL and 24-hour expiration. The first adds +6
to Bluff/Diplomacy/Intimidate and the second +6 to Balance/Jump/Tumble through
the derived typed-bonus pipeline, with source keys preventing repeated-activation
stacking. Successful reactivation refreshes its duration; failed activation leaves
the prior effect unchanged. Standard-action dismissal removes the native record.

Somatic availability/restraint, consciousness, Rage concentration restrictions,
known invocation ownership, optional defensive Concentration DC 17 and declared
armor/shield failure are checked. Light armor is exempt, shields are not. The
attempt ends Detect Magic concentration and discharges a held touch. Spell-like
invocation suppression has a separate persisted flag and English control from
Warlock supernatural-only suppression; durations run while suppressed. English
activation and dismissal controls expose the native consumers.
Sources: CAr p.7 Invocations, p.132 Beguiling Influence, p.134 Leaps and Bounds,
https://manuals.plus/m/4df1346131751b0af50f2a710941fcba0f88653149308b58b32273bc2d8d0078.pdf.
Armor/component availability remain scene facts. Opportunity attack generation,
injury interruption, native dispelling and original-source aura detection for
these records, metamagic SLA feats and other invocations remain pending. No tests,
compilation checks or audits were run; this is partial/unverified implementation.

Unverified Warlock invocation acquisition update: a native typed catalogue
records CAr invocation names and grades independently of spell preparation or
compatibility-project choice strings. A chronological acquisition ledger enforces
one new choice at Warlock levels 1/2/4/6/8/10/11/13/15/16/18/20. Grade access is
least initially, lesser at 6, greater at 11 and dark at 16. Late data entry still
uses the original acquisition level's grade; gaps, duplicate known invocations
and excess choices are rejected. Each learning event can optionally replace one
previously known invocation with a different unknown one of the same/lower
grade. Replacement is recorded atomically with learning and cannot be repeated
by resaving that level. English forms persist the history; the engine projects
the current known set by replaying it, including losses from replacements.
Sources: Complete Arcane p.7 Invocations, p.8 Table 1-1 and p.131 grade catalogue,
https://manuals.plus/m/4df1346131751b0af50f2a710941fcba0f88653149308b58b32273bc2d8d0078.pdf.
Acquisition records do not activate invocations or imply executable effects.
Individual equivalent spell levels, blast shapes/essences, activation, dismissal,
extra-invocation feats, prestige advancement, materialized build history and
official errata integration remain pending. No tests, compilation checks or
audits were run; coverage remains partial/unverified.

Unverified Warlock Imbue Item update: a native independent crafting-prerequisite
ledger now records project, corresponding creation feat, canonical spell ID,
arcane/divine classification, required level, UMD total/DC and outcome. Warlock
12 and unsuppressed power are required. The corresponding acquired core creation
feat is retained as a prerequisite. Native UMD checks use DC 15 + spell level for
arcane or 25 + spell level for divine requirements, including Deceive Item take
10. Failure locks the canonical spell across all projects until a higher total
character level, not merely a Warlock level, is acquired. Successful substitutions
cannot be rerolled within the same project; project feat identity cannot change.
English forms persist successes and failures without creating items or charging
gp/XP, matching the failed-check pause rather than a consumed crafting attempt.
Source: Complete Arcane p.8, Imbue Item,
https://manuals.plus/m/4df1346131751b0af50f2a710941fcba0f88653149308b58b32273bc2d8d0078.pdf.
The item recipe's required spell level and arcane/divine type remain explicit
facts. Complete recipes, other prerequisites, bonus-granted creation feats not
recognized by native feat matching, time/material/XP completion transactions,
level-loss/regain chronology and all-purpose crafting integration remain pending.
A prerequisite success is not an automatically completed item. No tests,
compilation checks or audits were run; coverage remains partial/unverified.

Unverified Fiendish Resilience update: Warlock 8 now activates a native free-action
state on a tracked own turn, spending the daily use and retaining a 120-second
expiration. Fast healing is 1, increasing to 2 at 13 and 5 at 18, frozen at
activation. English controls resolve each subsequent actual own-turn start once;
activation gives no immediate healing and skipped turns are not retrospectively
healed. Healing uses the shared HP/stability consumer and cannot resurrect a
dead/destroyed actor or exceed maximum HP. Existing unconsciousness does not stop
an already-active ability's healing. Suppression prevents that turn's healing
but does not pause expiration, refund use or erase the state.
Sources: Complete Arcane p.8, Fiendish Resilience,
https://manuals.plus/m/4df1346131751b0af50f2a710941fcba0f88653149308b58b32273bc2d8d0078.pdf;
SRD Fast Healing, https://www.d20srd.org/srd/specialAbilities.htm#fastHealing.
Eligible missing HP is an explicit bounded scene fact, excluding starvation,
thirst and suffocation. This consumer supports living/undead lethal HP only;
nonlethal-first healing, body-part restoration restrictions beyond no regrowth,
living constructs, other fast-healing overlap and exact start-of-turn phase
ordering remain pending. Turn IDs are factual initiative evidence; a complete
initiative scheduler is not claimed. No tests, compilation checks or audits
were run; feature coverage remains partial and unverified.

Unverified Warlock Energy Resistance update: the character now stores two
distinct permanent energy types, selected at Warlock 10 or later from acid,
cold, electricity, fire and sonic. The native acquisition API rejects reselection.
English controls save the choice to the character rather than the temporary
encounter protection editor. Encounter protection resolution contributes 5 for
each selected type, increasing to 10 at Warlock 20, using the higher existing
resistance rather than adding values. Native spell and breath damage consumers
receive this contribution before energy damage is deducted. Supernatural
suppression removes this class contribution without deleting the saved choices
or unrelated protection; restoring power restores the class resistance.
Source: Complete Arcane p.8, Energy Resistance,
https://manuals.plus/m/4df1346131751b0af50f2a710941fcba0f88653149308b58b32273bc2d8d0078.pdf.
Historical acquisition/retraining enforcement, generic draft-editor bypasses,
derived-sheet display and environmental/item damage consumers remain pending.
Missing selection is not interpreted as automatic energy immunity or invented
types. Other Warlock abilities remain in scope. No tests, compilation checks or
audits were run; this is partial unverified implementation work.

Unverified CAr Warlock update: an independent default-loaded native module now
records the twenty-level base progression, class skills, simple weapons/light
armor proficiency and chaotic-or-evil entry requirement. No spell-slot track is
invented for invocations. Shared physical damage resolution now includes
1/2/3/4/5 cold-iron DR at levels 3/7/11/15/19, with independent supernatural
suppression exposed through an English encounter control. Existing DR selection
continues to resolve alternatives instead of adding separate reductions.
Deceive Item at Warlock 4 permits trained Use Magic Device take 10 under stress
through the native skill total consumer; Rage and training restrictions remain.
Extraordinary Deceive Item is not removed by supernatural suppression.
Source: Complete Arcane printed pp.7-9, Table 1-1,
https://manuals.plus/m/4df1346131751b0af50f2a710941fcba0f88653149308b58b32273bc2d8d0078.pdf.
Invocation acquisition/replacement/activation, eldritch blast, Detect Magic,
Fiendish Resilience, permanent two-energy selection, Imbue Item, prestige
advancement and official errata integration remain pending. Listed feature rows
are explicitly partial/not implemented; this module does not certify Warlock
completion. Warmage retains its existing independent implementation; Wu Jen and
remaining CAr classes still require native work. No tests, compilation checks
or audits were run.

Unverified stolen SLA activation update: an independent typed injury request
now accepts resolved current-second weapon hits on self, with unique hit IDs and
Concentration DC 10 + actual damage + original SLA level. Every supplied injury
is checked; any failed injury or defensive activation check consumes the stolen
use, releases the owner's temporary lockout and creates no spell event. Damage
is never applied twice. The engine accepts up to 100 injury checks; English web
controls expose four. Rage blocks activation before consumption because SLA use
requires concentration. No verbal/somatic components or armor failure are added.

The generated event now preserves the original possessor as caster_actor as well
as SLA origin/type, CL and DC, following CAd's explicit all-purposes original-user
rule. This corrects the preceding note that included stolen SLAs among new-self
caster events; ordinary and stolen spell casting still record self. Source:
Complete Adventurer, Steal Spell-Like Ability, printed p.17,
https://dtdnd.neocities.org/books/player/Complete%20Adventurer.pdf;
SRD Spell-Like Abilities and Concentration,
https://www.d20srd.org/srd/specialAbilities.htm#spellLikeAbilities,
https://www.d20srd.org/srd/skills/concentration.htm.
Opportunity attack generation, incapacitating interruptions, nonweapon injury,
long activation sequences and other original-owner modifiers remain pending.
Current-second hit identity is supplied timing evidence, not proof that an
opportunity attack was caused by this activation. No tests, compilation checks
or audits were run; changes remain partial and unverified.

Unverified Steal Energy Resistance repeated-use correction: source selection now
uses the target's current protection after active theft overlays, rather than
its unreduced base resistance. A fully drained type is no longer a valid random
candidate unless the target is immune; immunity remains intact. Repeated theft
is allowed if that type still has resistance or immunity, with independent
one-minute/source-capped expirations. Existing maximum-value overlays ensure
same-energy gains and same-target losses do not stack or accumulate; ending one
overlap does not erase another still-active theft. An attempt against a target
with no remaining eligible protection commits without transfer and does not
roll back its qualifying hit or Sneak Attack die cost. This differs from Steal
Spell Resistance, whose explicit same-creature reuse prohibition is retained.
Source: Complete Adventurer, Steal Energy Resistance, printed pp.16-17,
https://dtdnd.neocities.org/books/player/Complete%20Adventurer.pdf.
Source identity and temporary-source expiry remain supplied encounter facts;
automatic source removal/dispel inference and ranged/nonlethal consumers remain
pending. No tests, compilation checks or audits were run; changes are unverified.

Unverified stench pending-save lifecycle correction: aura discovery now requires
both an unexpired aura and an unexpired source paralysis condition. Exposure
resolution refreshes current source, range, living/poison immunity and caster
exclusion facts first. An obsolete unresolved exposure is removed in a committed
transition without requiring a roll or applying sickness. Already-resolved saves
are not rerolled, and this cleanup does not remove an existing sickened condition
merely because a creature leaves the aura. This also covers aura relocation by
native Steal Spell Effect. Source: SRD Ghoul Touch,
https://www.d20srd.org/srd/spells/ghoulTouch.htm.
General event scheduling and other spell aura types remain outside this consumer.
No tests, compilation checks or audits were run; the changes remain unverified.

Unverified source-caster identity update: frozen spell events now have an optional
native caster_actor identity. Ordinary native casting, stolen-spell recasting
and stolen SLA activation record self as the new casting actor. Missing legacy
identities retain the previous self interpretation. Ghoul Touch aura exposure
excludes that source actor rather than unconditionally excluding self. Stealing
an existing spell effect preserves its casting identity, so it grants no new
caster immunity to the thief. A restored/externally supplied event can identify
its original actor without altering CL, DC or the current effect recipient.
Source: SRD Ghoul Touch (caster excluded from the stench),
https://www.d20srd.org/srd/spells/ghoulTouch.htm;
Complete Adventurer, Steal Spell Effect, printed pp.15-16,
https://dtdnd.neocities.org/books/player/Complete%20Adventurer.pdf.
This supersedes the earlier self-only aura immunity boundary. A general native
external-caster registration/activation flow remains pending; the identity field
does not establish that an externally supplied spell was legally cast. Other
spell consumers have not been generalized to external casting actors. No tests,
compilation checks or audits were run; this remains partial, unverified work.

Unverified Ghoul Touch spell-effect theft update: the source-bound stench aura
now travels with its paralysis condition, or is suppressed with it when the
thief cannot gain the spell. Original CL, save DC, radius and expiration remain
unchanged; the borrowed lifetime cannot exceed the theft interval. Aura identity
is retained during borrowing, preserving already-recorded exposure saves.
Suppressed exposure records are backed up and restored only if the original
unexpired aura and paralysis survive to return. Dispelled borrowed auras or
removed paralysis are not recreated, and explicit original-recipient source
termination removes the aura backup as well. Existing affected creatures' poison
conditions continue under their own duration rather than being transferred.
Sources: Complete Adventurer, Steal Spell Effect, printed pp.15-16,
https://dtdnd.neocities.org/books/player/Complete%20Adventurer.pdf;
SRD Ghoul Touch, https://www.d20srd.org/srd/spells/ghoulTouch.htm.
This is the native Ghoul Touch aura consumer, not a general area-spell transfer
implementation. Numeric buffs and general suppression/antimagic remain pending.
The existing aura exposure consumer still treats self as the original caster;
external-caster immunity identity and its transfer need separate native support.
No tests, compilation checks or audits were run; implementation is unverified.

Unverified shared-spell/theft lifecycle update: when an animal companion's
range-limited shared spell ends because its continuing distance or plane
requirement breaks, native condition theft now ends with that original
recipient's effect. Both the borrowed conditions and their return backup are
removed, so the expired share cannot reappear on the companion after the theft
interval. Other recipients of the same casting are preserved. Source termination
is explicit: CastEffect.ended alone is not used, because exhausting a held touch
charge does not end the duration of conditions already delivered by that charge.
Sources: SRD Druid, Share Spells,
https://www.d20srd.org/srd/classes/druid.htm#shareSpells;
Complete Adventurer, Steal Spell Effect, printed pp.15-16,
https://dtdnd.neocities.org/books/player/Complete%20Adventurer.pdf.
This handles native persistent conditions and the companion range-break consumer;
numeric buffs, other source-termination consumers and general antimagic/dispel
integration remain pending. No tests, compilation checks or audits were run.

Unverified Steal Spell Effect attempt-resolution correction: random selection
now includes only unexpired conditions with an available, actual Spell-origin
source casting. SLA and orphaned condition records cannot be selected as spells.
A selected spell that exceeds the class-level-plus-Charisma cap or is immune to
Dispel Magic now produces a committed unsuccessful attempt, preserving a native
melee hit and its forgone Sneak Attack die instead of rolling back the entire
attack. Invalid roll/input and unavailable character evaluation still reject the
transaction. No transfer or suppression occurs on these failed attempts.
Source: Complete Adventurer, Steal Spell Effect, printed pp.15-16,
https://dtdnd.neocities.org/books/player/Complete%20Adventurer.pdf.
Numeric buffs, automatic dispel immunity/target legality inference, ranged and
nonlethal attack consumers, and complete suppression lifecycle remain pending.
No tests, compilation checks or audits were run; this is unverified partial work.

Unverified hostile Steal Spell Effect update: Spellthief 2 can now queue native
condition-based effect theft for the next qualified melee Sneak Attack, forgoing
one distinct d6 after other supported theft substitutions. It shares willing
transfer's original CL cap, dispel vulnerability, gain/suppress eligibility,
original duration and eventual return rules. Attack resolution supplies reach
and plane permission; no separate action, save or post-DR damage requirement is
added. A miss, different target or encounter end consumes/clears the declaration.
English controls expose queue/cancel and the source legality facts. Source:
Complete Adventurer printed pp.15-16, Steal Spell Effect,
https://dtdnd.neocities.org/books/player/Complete%20Adventurer.pdf.
Numeric buffs, full legality inference, ranged/nonlethal attacks and complete
suppression/dispel lifecycle remain pending. No tests, compilation checks or
audits have been run; this is partial, unverified implementation work.

Unverified CAd Steal Spell Effect update: native Spellthief 2 now supports
willing standard-action touch of source-bound ongoing spell conditions. A present
casting may be selected or GM-randomly chosen; original CL cannot exceed class
level plus current Charisma modifier. Spell origin and vulnerability to Dispel
Magic are required; known Bestow Curse is rejected. Original-caster legality on
self is explicit, with personal-range spells independently excluded from gain.
Ineligible gain still suppresses the original target's effect as printed.

Actual source conditions move temporarily to self or remain suppressed. Original
CL/source duration is retained; borrowing lasts at most one minute per class level.
Shared spell expiration returns surviving unexpired conditions to the original
target. Removed/dispelled borrowed conditions are not recreated on return, and
original duration is never reset. English forms display source, suppression and
return timing. Source: CAd printed pp.15-16, Steal Spell Effect,
https://dtdnd.neocities.org/books/player/Complete%20Adventurer.pdf.
This first consumer covers the native persistent condition map. Numeric buff
applications, suppression-only dispel/antimagic integration, full targeting
legality inference and hostile Sneak Attack substitution remain pending. No tests,
compilation checks or audits were run; implementation remains partial/unverified.

Unverified hostile Steal Spell-Like Ability update: Spellthief 5 now declares a
next-melee Sneak Attack substitution for one source SLA use. A qualifying hit
forgoes one separate d6 after spell/energy/SR substitutions; insufficient total
dice reject the transaction rather than reusing a die. Native target eligibility,
currently usable SLA, one-third-class-level maximum, remaining charges, random
fallback, one-minute transfer and owner lockout remain shared with willing touch.
The successful attack supplies reach and planar permission; no separate action
or save and no post-DR damage gate are introduced. Misses, other targets and
encounter end consume/clear declarations. English controls expose queue/cancel.
Source: CAd printed p.17, Steal Spell-Like Ability,
https://dtdnd.neocities.org/books/player/Complete%20Adventurer.pdf.
Ranged/nonlethal execution, unique non-spell-backed SLAs, source refresh rules and
complete original-owner modifiers remain pending. No tests, compilation checks
or audits have been run; implementation remains partial and unverified.

Unverified CAd Steal Spell-Like Ability update: native Spellthief 5 supports
willing standard-action touch of a registered external spell-backed SLA. Eligible
level is floor(class level/3); the source must currently be usable and have an
unspent daily use if limited. A selected or explicitly GM-random eligible use is
transferred, with one source charge spent for limited abilities. It expires in
one minute, uses no stolen-spell capacity and blocks that owner/ability until
attempted or expired. The external source-use consumer enforces the same lockout
and one-time attempt IDs. At-will sources retain unlimited count but are locked.

One stolen activation preserves original CL/DC/action and frozen owner creature
type, registers SLA origin for conditional defenses, and arms applicable touch
charges. It requires no components/ASF/spell slots, supports defensive
Concentration and native swift/immediate bookkeeping, and consumes the use on
failed activation as well. English forms expose source, transfer and use.
Source: CAd printed p.17, Steal Spell-Like Ability,
https://dtdnd.neocities.org/books/player/Complete%20Adventurer.pdf.
Hostile Sneak Attack substitution, non-spell-backed unique abilities, original
owner-specific modifiers beyond recorded parameters, rest/availability updates,
damage interruptions and full external activation/effect resolution remain pending.
No tests, compilation checks or audits were run; implementation remains partial.

Unverified shared casting action integration: ordinary native casting previews
now distinguish original immediate-action spells from quickened/Quick Cast
swift spells. An immediate preview requires initialized actual turn tracking
and checks flat-footed/debt restrictions without mutating state. A tracked swift
preview checks the current own turn and one-swift limit. Committed casting and
quiescent storage consume the same shared resource together with ordinary costs,
preventing an alternate casting entry from bypassing Ninja/Spellthief use.
Casting also ends active Spellthief Detect Magic concentration. Absorb Spell's
level-20 own-spell conversion explicitly overrides the preview's native action
type, so an originally swift spell may still use its permitted off-turn immediate
casting rather than incorrectly requiring an open own turn. Source:
https://www.d20srd.org/srd/combat/actionsInCombat.htm, Swift/Immediate Actions.
Other item/SLA/action entry points, full standard/move budgets and general
concentration interruption remain pending. Uninitialized legacy swift casting
retains its previous behavior; immediate casting requires explicit initialization.
No tests, compilation checks or audits were run; implementation remains unverified.

Unverified native swift/immediate turn ledger update: actual own-turn identities
now track whether a swift action is spent and whether an off-turn immediate
action blocks use through the next own turn. Own-turn immediate use spends that
turn's swift action; off-turn use ignores an already-spent prior-turn swift but
blocks further swift/immediate use until after the following own turn. Flat-footed
creatures cannot use immediate actions, including with Combat Reflexes. Advancing
seconds and encounter cleanup do not silently clear the debt. Unique turn IDs
and explicit begin/end records prevent repeating a recorded turn.

Spellthief absorption recasting and stolen native immediate spells require this
ledger. Arcane Sight, Ninja Ghost Step and Ki Dodge consume its swift resource
when initialized, superseding their older six-second approximation. Characters
without the new ledger retain legacy swift behavior until explicitly initialized;
immediate use requires initialization before the triggering absorption event.
English controls show current turn/debt and permit boundary recording. Source:
https://www.d20srd.org/srd/combat/actionsInCombat.htm, Immediate Actions.
Other class/general casting entry points, complete initiative scheduling and
synchronization with separate Ninja/Scout feature-turn ledgers remain pending.
No tests, compilation checks or audits were run; this is unverified implementation.

Unverified Spellthief 20 immediate Absorb Spell reuse: successful absorption now
records the newly stored energy and the immediately following committed revision.
Only that energy may use the immediate reuse option, while the source event's
reaction window remains unchanged. Ordinary hour-stored stolen spells do not
become immediate castings. The option bypasses ordinary subsequent-turn and
original casting-time requirements, retaining component, ASF/deafness/defensive
checks and energy consumption even on failure. It also works through the native
own-known-spell energy conversion entry. Successful or failed committed reuse
consumes the window and energy. English controls display this event-specific
option and its window. Source: Complete Adventurer printed p.17, Absorb Spell,
https://dtdnd.neocities.org/books/player/Complete%20Adventurer.pdf.
The current class swift-window approximation and explicit action-availability
fact remain; full off-turn immediate/next-turn swift debt and finer initiative
ordering are not yet modeled. Metadata transitions also close this strict
one-revision window. No tests, compilation checks or audits have been run; this
is partial, unverified implementation, not complete immediate-action support.

Unverified CAd Absorb Spell update: source-bound spell defense now optionally
attempts absorption after an actual successful self save and before impact.
Spellthief 7, supernatural availability, current Steal Spell maximum level and
targeted-spell qualification apply; SLA and known area profiles reject. The
class-level check is d20 + Spellthief level vs 10 + original caster level, with
no automatic natural-one/twenty result. Failure keeps the normal successful-save
outcome; success prevents self damage and touch/ongoing impacts while storing
the energy under normal half-level capacity and one-hour expiration rules.
Other recipients are unaffected. Explicit discards handle storage overflow.

Cast records now preserve native prepared metamagic for absorbed energy. CL/DC
remain frozen; original spell level, arcane/divine classification and targeted
versus effect geometry are explicit source facts in the English defense form.
No target caster slot is consumed a second time. Source: Complete Adventurer
printed p.17, Absorb Spell,
https://dtdnd.neocities.org/books/player/Complete%20Adventurer.pdf.
Level-20 immediate recasting, automatic source-level/geometry binding, legacy
metamagic migration and complete spell-family coverage remain pending. No tests,
compilation checks or audits have been run; implementation remains partial.

Unverified hostile Steal Spell Resistance update: native Spellthief 15 can now
declare the feature on an already-qualified next melee Sneak Attack, replacing
three distinct d6. Existing spell/energy substitutions reserve their own dice;
SR theft consumes the next three, so combined requests cannot reuse dice or
partially commit when insufficient dice remain. A qualifying hit uses the same
original-SR cap, target loss, Charisma duration and return lockout as willing
touch, without a separate action or save. Misses, other targets and encounter
end consume/clear the declaration. Range and planar permission come from the
attack; physical DR does not negate the qualifying hit. English controls expose
declaration and cancellation. Source: CAd printed p.17, Steal Spell Resistance,
https://dtdnd.neocities.org/books/player/Complete%20Adventurer.pdf.
Ranged/nonlethal attack execution, static sheet projection, temporary source
binding and other theft abilities remain pending. No tests, compilation checks
or audits have been run; this is unverified implementation work.

Unverified CAd Steal Spell Resistance update: Spellthief 15 now supports native
willing standard-action touch. The source target loses five SR toward zero; the
thief gains min(original target SR, 5 + class level). Native effective spell
defenses apply this timed overlay after independently derived SR sources, taking
the highest SR rather than adding. The original underlying defense is preserved.
Duration is positive Charisma modifier rounds (minimum one), capped by declared
temporary-source lifetime; the same target cannot be reused until the theft ends.
Touch reach/path/plane, action, suppression and conscious actor gates apply.
English controls expose source and return timing. Source: Complete Adventurer
printed p.17, Steal Spell Resistance,
https://dtdnd.neocities.org/books/player/Complete%20Adventurer.pdf.
Hostile 3d6 Sneak Attack substitution, static sheet projection, temporary-source
spell binding and nonnative SR consumers remain pending. Ending the underlying
source itself is separate from ending the borrowing overlay. No tests,
compilation checks or audits have been run; implementation remains partial.

Unverified hostile Steal Energy Resistance update: the native next-melee queue
now supports this ability on a qualified Rogue/Spellthief Sneak Attack. A hit
forgoes one distinct supplied Sneak Attack d6 and applies the existing timed
resistance transfer, with no separate action or save. Range and plane permission
come from the attack; a miss, wrong target or encounter end consumes/clears the
declaration. Sudden Strike alone remains insufficient. Spell theft and energy
theft on the same target allocate separate dice; insufficient dice are rejected
without partially committing the attack. A die is never spent twice. Physical DR
does not erase the qualifying hit. Source: CAd pp.16-17, Steal Energy Resistance,
https://dtdnd.neocities.org/books/player/Complete%20Adventurer.pdf.
English controls expose declaration/cancellation. Ranged/nonlethal attacks,
other theft substitutions, full source expiration binding and same-source refresh
semantics remain pending. No tests, compilation checks or audits have been run;
the additions remain unverified.

Unverified CAd Steal Energy Resistance update: Spellthief 3/11/19 now supports
willing standard-action touch for resistance 10/20/30, with native action, reach,
path, plane and supernatural suppression gates. Resistance or immunity qualifies
an energy type; a missing requested type uses explicit GM random selection.
Timed typed overlays reduce the source target's resistance toward zero and grant
the thief the printed resistance, without changing energy immunity. Benefits
for the same energy use the highest value rather than adding. An overlapping
second reduction of the same target/type is rejected. Duration is one minute,
capped by a declared temporary source expiration; underlying protections are
preserved and return as overlays expire. Native spell-energy and breath-energy
damage now consume the overlay view. English controls expose source and timing.
Source: Complete Adventurer printed pp.16-17, Steal Energy Resistance,
https://dtdnd.neocities.org/books/player/Complete%20Adventurer.pdf.
Hostile Sneak Attack substitution, same-source refresh semantics, automatic
source-spell binding/expiration and other energy-damage consumers remain pending.
Temporary-source lifetime and exact protection source remain GM facts. No tests,
compilation checks or audits were run; implementation remains partial/unverified.

Unverified stolen-energy conversion update: Spellthief 4 can now use one
unexpired stored spell to cast an actually known own Spellthief spell of the
same level or lower. An internal native preview payment context bypasses only
ordinary-slot sufficiency for this one-energy payment; class/list/knowledge,
Charisma, native CL/DC and spell-rule checks remain. Ordinary spell-slot counters
are unchanged, including when all ordinary slots were already spent. The
stored energy is consumed on a committed casting attempt, including supported
casting failure, and cannot be reused.

Own casting parameters and own-spell light-armor policy replace the original
owner's parameters for this conversion. Shared component checks, ASF/deafness/
defensive checks, recorded expenditures, effects and touch-charge registration
remain active. English controls expose an optional own spell and actual armor
category. Source: Complete Adventurer printed pp.14-15, Steal Spell,
https://dtdnd.neocities.org/books/player/Complete%20Adventurer.pdf.
This conversion entry currently accepts unmodified own spells; metamagic and
additional class-feature payments, full component balances, longer casting and
complete action/interruption histories remain pending. No tests, compilation
checks or audits were run; implementation remains partial and unverified.

Unverified Spellthief own-spell acquisition update: the current-level selection
API now uses native catalog access, known-spell limits, Charisma 10 + spell level
and actual daily slot capacity. Zero-base-slot entry levels require the Charisma
bonus slot described by Table 1-4's footnote. New choices do not gain preparations
or copy spells automatically. At class levels 12/15/18, one optional replacement
may exchange an actually known Spellthief spell for a different same-level spell,
provided its level is at least two below the highest currently castable own spell.
Structured replacement history prevents repeating that level's exchange and
preserves other casting tracks' known spells. English controls expose acquisition
and replacement with an explicit level-acquisition timing fact. Source: CAd
printed pp.16-17, Spells and Table 1-4,
https://dtdnd.neocities.org/books/player/Complete%20Adventurer.pdf.
Build-history characters are rejected by this current-level API until historical
choice integration exists. Complete enforcement across generic draft editors,
closing acquisition windows and retrospective ability scores remain pending.
No tests, compilation checks or audits were run; implementation remains unverified.

Unverified CAd Spellthief own-spellcasting update: Tables 1-3 and 1-4 now supply
native daily slots and spells-known rows for levels 4-20, without inventing
cantrips. Casting is spontaneous arcane with Charisma, first spell level one,
and caster level floor(casting level/2). The native armored-casting policy grants
light-armor tolerance to this class's own spells; medium/heavy armor and shields
do not receive that exemption. Existing stolen-spell casting remains separate.
Source: Complete Adventurer printed pp.16-17, Spells and Tables 1-3/1-4,
https://dtdnd.neocities.org/books/player/Complete%20Adventurer.pdf.

Native list access now supports an explicit school filter. Spellthief receives
only Sorcerer/Wizard Abjuration, Divination, Enchantment, Illusion and Transmutation
spells through fourth level after class level four. This grants catalog access,
not automatic knowledge. Other classes' unrestricted list-access records retain
their existing behavior. Source replacement at levels 12/15/18, historical known
spell choices, the table's bonus-slot-dependent first-known-spell footnotes,
conversion of stolen energy and full end-to-end casting remain pending.
No tests, compilation checks or audits have been run; data and logic are unverified.

Unverified source-caster resource consumer update: externally adjudicated casting
attempts now have a native one-time consumption entry tied to the same prepared/
spontaneous ledgers used by Steal Spell. Theft-lost prepared copies cannot cast;
spontaneous depleted slots cannot cast; the selected known spell cannot cast
before its sixty-second lockout expires. A prevented declaration spends nothing,
while a committed failed attempt still spends its copy/slot. Unique attempt IDs
prevent replaying a consumption event. Lockout expiration permits spending a
remaining slot but never restores the slot already stolen. English GM forms show
current resources and lockout timestamps. Source: CAd Steal Spell, pp.14-15,
https://dtdnd.neocities.org/books/player/Complete%20Adventurer.pdf.
This consumer records resource consequences only. External action/component/
ASF/interruption adjudication, actual external caster spell effects, other casting
entry points and rest/slot recovery remain separate integration boundaries. It
does not pretend that bookkeeping alone resolves a spell. No tests, compilation
checks or audits have been run.

Unverified stolen-spell casting update: an unexpired stored spell may now be
attempted on a declared subsequent turn with its original action/components.
Original caster level/save DC and supported prepared metamagic feed native spell
damage bounds and effect registration. No new thief metamagic, ordinary spell
slot or minimum ability-score gate is introduced. Touch spells arm the shared
held-charge lifecycle. Native subsequent targeting/save/damage execution remains
the ordinary source-bound spell-defense path.

Arcane somatic stolen spells use declared actual armor plus shield ASF without
Spellthief's own-spell light-armor exemption. Silent/Still prepared variants affect
components; verbal silence, restraint, deafness failure and optional defensive
Concentration are handled. Failed casting consumes stored energy. Declared costly
components/XP are recorded in cumulative native expenditure counters, not invented
inventory balances. Casting ends Detect Magic concentration and older touch
charges. Swift/immediate supported casts use the existing class swift window.
Source: CAd printed pp.14-15, Steal Spell,
https://dtdnd.neocities.org/books/player/Complete%20Adventurer.pdf.
Longer castings reject until an uninterrupted workflow exists. Actual inventory/
XP balances, complete initiative timing and casting injury interruptions, original
owner feats/other numeric modifiers not represented by CL/DC/prepared variant,
unknown spell profiles and conversion to known Spellthief spells remain pending.
No tests, compilation checks or audits were run; implementation is partial.

Unverified CAd hostile Steal Spell / Discover Spells update: a native next-melee
declaration now binds theft to an already-qualified Rogue/Spellthief Sneak Attack.
The next attack consumes it on miss or a different target. A qualifying hit
forgoes the first supplied Sneak Attack d6 and invokes the same prepared-copy/
spontaneous-slot transfer and storage rules as willing touch, with no extra
standard action or saving throw. Weapon reach and planar permission come from
the successful attack rather than imposing willing-touch range on a reach weapon.
DR does not retroactively negate the hit-based theft. Native Crippling Strike
retains the original Sneak Attack qualification but still requires actual physical
damage. Suppressed theft does not replace a damage die; Sudden Strike alone is
not used as Sneak Attack for this substitution. Encounter end clears declarations.

Spellthief 13 Discover Spells now reports other prepared/known spell names of the
stolen spell's level after successful theft, without replenishing them or revealing
other levels. English controls expose attack declaration and cancellation. Source:
Complete Adventurer printed pp.14-17, Steal Spell and Discover Spells,
https://dtdnd.neocities.org/books/player/Complete%20Adventurer.pdf.
Ranged/nonlethal theft, full external caster consumers, stolen-spell casting and
other theft abilities remain pending. Invalid random/discard/resource inputs
reject the transaction rather than partially committing attack damage. No tests,
compilation checks or audits have been run; these additions remain unverified.

Unverified CAd Steal Spell resource-transfer update: independent typed external
caster ledgers now distinguish prepared copies from known spontaneous spells
and remaining slots. Source records are registered once without silent resource
refills; duplicate spontaneous aliases cannot bypass lockouts. Native willing
standard-action touch checks consciousness, reach/path/plane, willingness and
supernatural suppression. Maximum stolen level follows Spellthief progression;
unavailable requested resources require explicit uniform GM random selection
among eligible entries. Prepared copies are removed; spontaneous slots are spent
and the selected known spell is blocked for sixty seconds in that ledger.

Stored spells freeze source spell/variant, level, caster level and save DC, expire
after one hour and use integer half-level capacity units (cantrips cost one unit,
other spells twice their level; capacity twice class level). Overflow requires
explicitly losing enough existing stored spells. English forms expose eight
source entries, slot counts, willing transfer and stored energy. Source: Complete
Adventurer printed pp.14-15, Steal Spell,
https://dtdnd.neocities.org/books/player/Complete%20Adventurer.pdf.
Hostile sneak-attack substitution, actual stolen-spell casting/components/ASF,
conversion to known Spellthief spells, Discover Spells, automatic external caster
casting/rest refresh and consuming spontaneous lockouts in all external casting
paths remain pending. These ledgers do not claim to implement those consumers.
No tests, compilation checks or audits were run; implementation is partial.

Unverified Arcane Sight creature-focus update: active Spellthief Arcane Sight
now supports standard-action focus on an actually visible registered creature
within 120 feet. Native range, sight path, active duration, suppression and
observer consciousness checks apply. GM source facts distinguish capability
from currently remaining spell/SLA resources. The resulting report merges SLA
capability into the arcane signature, preserves the divine signature and reports
the strongest currently available aura power. It does not disclose an independent
SLA identity, spell list or exact spell names, and does not restore exhausted
resources. English forms expose capability and availability separately. Source:
https://www.d20srd.org/srd/spells/arcaneSight.htm, specific-creature focus.
External spell/slot ledgers and exceptional sensory access remain declared scene
facts; full action budgets and automatic creature resource discovery are pending.
No tests, compilation checks or audits were run; implementation remains unverified.

Unverified CAd Arcane Sight update: Spellthief 9 now has an independent daily
pool equal to Charisma modifier (minimum one), own-turn swift SLA activation,
frozen class-level caster level and one-minute/level duration without continuing
concentration. The Ninja/Spellthief native swift windows block each other.
Visible registered auras within 120 feet reveal power/location immediately;
Spellcraft school checks use inherited DCs and are stored once per aura/use.
Recorded lingering auras appear dim until expiration. The native English forms
share aura inputs with Detect Magic; cone/depth study is not required for sight.
Early dismissal requires a standard action. Sources: Complete Adventurer printed
p.17, https://dtdnd.neocities.org/books/player/Complete%20Adventurer.pdf and
https://www.d20srd.org/srd/spells/arcaneSight.htm.
Specific-creature standard-action focus (available arcane/divine/SLA capability),
complete swift/immediate initiative budgeting, source discovery and all sensory
exceptions remain pending. Exact spell identification is not granted. No tests,
compilation checks or audits were run; the feature remains partial/unverified.

Unverified continuing-damage concentration update: new native cast records now
freeze whether their source profile actually deals recurring same-target damage.
Initial impact is interrupting damage; subsequent recurring rounds use half the
last damage, rounded down, for the concentration DC basis. Merely having several
duration rounds no longer makes an initial hit continuous. Shared HP application
accepts that origin distinction without changing HP damage. Detect Magic's pending
checks preserve it, and the existing controlled-spell concentration handler now
uses the same classification. English pending-injury text displays the resulting
DC basis. Source:
https://www.d20srd.org/srd/skills/concentration.htm, continuous damage.
Weapon/blow callers retain the ordinary full-damage default. Old serialized cast
records without the new flag default to nonrecurring; complete migration and
other recurring environmental or nonspell sources remain pending. This does not
automatically implement missing periodic-damage spell profiles. No tests,
compilation checks or audits have been run; implementation remains unverified.

Unverified ongoing Detect Magic concentration update: shared native damage
application now queues a separate recorded-damage Concentration check when self
is maintaining Spellthief Detect Magic. Pending checks prevent further study;
each resolves once at DC 10 plus the recorded damage using the native skill
resolver. Failure ends detection without refund or a second HP deduction.
Success preserves the original duration and study depth. Damage that leaves the
caster dead or unconscious ends detection immediately. The English interface
lists pending injuries and their individual rolls. Source:
https://www.d20srd.org/srd/skills/concentration.htm, damage while concentrating.
This hook covers damage paths that actually call shared encounter HP handling;
direct HP edits and separate non-HP condition handlers are not automatically
covered. Continuous damage uses a different DC rule and still requires a typed
damage-origin distinction before this hook can handle it correctly. Automatic
interruption by other actions, stunning and environmental events remains pending.
No tests, compilation checks or audits were run; this remains unverified.

Unverified Spellthief Detect Magic activation update: an optional defensive
Concentration check now uses DC 15 for this zero-level SLA. Ordinary activation
still provokes opportunity attacks; the activation request can bind each separate
interrupting weapon injury to a distinct already-resolved incoming hit on self
at the current encounter second. Concentration DC is 10 plus actual recorded
damage. Damage is not applied again. A failed check spends one daily use without
creating the detection session; invalid/missing event or die inputs remain errors.
Successful activation freezes the normal class-level duration. English forms
now expose defensive and individual injury rolls. Sources:
https://www.d20srd.org/srd/skills/concentration.htm and
https://www.d20srd.org/srd/combat/actionsInCombat.htm, Using a Spell-Like Ability.
The earlier no-check API remains the ordinary activation path where disruptions
have already been accounted for. Full initiative ordering, incapacitating hits
during activation, nonweapon/continuous/environmental distractions and damage
interruptions during later concentration remain pending. The system does not
infer that all current-second damage necessarily occurred during activation.
No tests, compilation checks or audits have been run; implementation is unverified.

Unverified Detect Magic residual-aura update: ended spell/destroyed item aura
identities now have persistent original strength, actual ending time, one frozen
duration d6 and expiration. Original faint/moderate/strong/overwhelming strength
sets d6 rounds/minutes/ten-minute units/days. Reusing the identity in a native
study yields dim until expiration, then excludes the residual from presence,
count and strongest-aura reports. Dim ranks below faint; an empty study still
reports no aura rather than dim. Residual records never recreate an active spell
or item and cannot be rerolled. English GM forms expose the original source,
ending time and die. Source:
https://www.d20srd.org/srd/spells/detectMagic.htm, Lingering Aura.
Automatic creation from every ending source, residual school identification,
distortion and complete source/geometry binding remain pending. Existing study
school checks explicitly reject residuals instead of treating them as functioning
spells. No tests, compilation checks or audits have been run.

Unverified CAd Detect Magic update: Spellthief 2 gains a native successful SLA
activation with daily uses equal to Charisma modifier (minimum one), frozen
caster level equal to Spellthief level, and concentration up to one minute per
level. Standard-action studies at six-second boundaries reveal presence, then
count/strongest aura, then individual strength/location. Changing area resets
depth. Native aura strength uses spell level or item caster level, taking the
stronger category; sixty-foot cone and stone/metal/lead/wood barrier facts gate
registration. Round-three school identification uses trained Spellcraft, line
of sight and the spell/nonspell DC formula. Source: CAd printed p.15,
https://dtdnd.neocities.org/books/player/Complete%20Adventurer.pdf and
https://www.d20srd.org/srd/spells/detectMagic.htm.
The English GM form provides eight aura slots; the engine accepts up to 1000.
Spell-like suppression is separate from Spellgrace supernatural suppression.
Components/slots are not charged. Opportunity/defensive activation, disruption,
intervening concentration-breaking actions, lingering dim auras, distortion and
automatic geometry/source discovery remain pending. Activation currently commits
the successful activation path only; failed/disrupted attempts need a separate
expenditure path. Ordinary creature type alone is not treated as a magic aura.
No tests, compilation checks or audits have been run; this remains partial.

Unverified CAd Spellgrace update: Spellthief 2/11/20 now contributes +1/+2/+3
competence on saves against actual spell-origin castings on self. A private
conditional evaluation inserts the native typed bonus into the existing stacking
pipeline, then returns only its increase above ordinary saves. This handles other
competence sources, including Scout Battle Fortitude, without adding both at full
value. Ordinary character saves retain no unconditional Spellgrace contribution.
Build-history materialization preserves this conditional context. Source-bound
native spell defenses and Slippery Mind retries include the resulting delta;
spell-like origins do not qualify. Explicit supernatural suppression disables
the benefit. The English interface records suppression and shows increments for
an actual registered casting. Source: Complete Adventurer printed p.15, Spellgrace,
https://dtdnd.neocities.org/books/player/Complete%20Adventurer.pdf.
External rolls, unregistered effects and other Spellthief powers remain separate
integration work; recording suppression does not pretend to implement them.
No tests, compilation checks or audits have been run. This remains partial and
unverified source-specific implementation.

Unverified CAd Spellthief registration and first native features: Complete
Adventurer printed pp.13-20, Table 1-3 and named features now supply an independent
native class definition: d6 HD, three-quarter BAB, poor Fortitude/Reflex, good
Will, six skill points, printed class skills, simple weapons and light armor
without shield proficiency. All twenty table rows are recorded with explicit
partial/not-implemented execution boundaries. Trapfinding now reaches native
Search/Disable Device/Bypass. Native lethal melee Sneak Attack adds Spellthief
1/5/9/13/17 dice to Rogue dice and shares the same target qualifications, one-attack
queue, DR/HP resolution and non-multiplied extra damage. Source:
https://dtdnd.neocities.org/books/player/Complete%20Adventurer.pdf.
No spell-theft substitution is inferred from this combined queue. Spellgrace,
Detect Magic, Arcane Sight, steal/absorb/discover mechanics, native spellcasting,
the light-armor casting exception, ranged/nonlethal Sneak Attack and other
classes' dice remain pending. The runtime API retains its earlier Rogue-oriented
method identity for compatibility; the English form names both sources.
No tests, compilation checks or audits have been run.

Unverified PHB Slippery Mind update: native failed Enchantment saves now create
one retry per casting on self only when that casting actually left an ongoing
self condition. Resisted/negated/immune/evaded outcomes and instantaneous effects
do not create a rollback opportunity. The retry retains its original save kind,
DC and one-round delay. Repeated defense events from the same casting cannot
grant additional attempts. Retry resolution checks the source's Enchantment
school and ongoing condition, then uses the current effective save bonuses.
If the condition already ended, the unused retry closes without restoring or
rolling back damage. One attempted retry closes all same-source legacy retry
records; success removes only that casting's conditions on self and preserves
other recipients' effects. Source:
https://www.d20srd.org/srd/classes/rogue.htm#specialAbilities, Slippery Mind.
Unmodeled enchantments, nonspell enchantment effects and conditions stored outside
the native source-bound spell-condition map remain pending. No tests, compilation
checks or audits were run; the feature remains partial and unverified.

Unverified trap-task context update: an optional native work request now models
available improvised/ordinary/masterwork thieves' tools (-2/0/+2), subtracting
the declared tool contribution already included in the skill total. Leaving no
trace raises Disable Device DC by five. Search uses one full round per local
five-foot search unit; simple devices use one round, tricky devices 1d4 rounds,
and difficult/wicked devices 2d4 rounds. Individual duration dice are validated.
Confirmed uninterrupted work advances the existing ability clock and resolves
the skill at completion; errors preserve the original draft. Source:
https://www.d20srd.org/srd/skills/disableDevice.htm,
https://www.d20srd.org/srd/skills/search.htm and
https://www.d20srd.org/srd/equipment/goodsAndServices.htm#thievesTools.
Ninja ethereal effects now prevent time advancement beyond their return boundary.
Tools, published device complexity, search proximity/area and uninterrupted work
remain explicit scene facts. Separate class-resource clocks, interruptions and
triggered trap damage are not silently resolved. Legacy total-only trap calls
still exist for externally accounted work. These additions remain unverified;
no tests, compilation checks or audits were run.

Unverified PHB Skill Mastery / trap-task update: each acquired Skill Mastery
selection is now immutable through the selection API. Recording uses current
Intelligence at acquisition; later changes do not permit replacing the selected
skills. Earlier selections remain independent when the repeatable ability is
acquired again. Historical acquisition scores are not reconstructed by this API.

Native trap Search, Disable Device and party Bypass now use the shared skill
check resolver, with either an explicit d20 or declared take 10. Matching Skill
Mastery allows taking 10 under stress; training, Trapfinding and skill-specific
restrictions remain enforced. Rage and fascination also reach trap skill checks.
The existing explicit-d20 API remains available. Trap work additionally checks
action availability and a conscious, nondead, nonparalyzed actor using the
effective source-bound Scout Free Movement context. English forms expose the
take-10/stress choice and explain immutable acquisition records. Source:
https://www.d20srd.org/srd/classes/rogue.htm#specialAbilities, Skill Mastery,
and the Trapfinding feature on the same page. Search/work time, tools and the
specific triggered trap effects still require their own resolution. No tests,
compilation checks or audits were run; this is unverified implementation work.

Unverified PHB Rogue Opportunist update: acquired Opportunist can now execute a
native melee attack after another registered character's incoming melee hit has
resolved positive damage. The triggering target must match, must not be self,
and the event must remain the latest eligible damage event in the same encounter
second, with an explicit immediate-response fact. A native attack or a later
incoming damage resolution clears/replaces that event. The reaction spends the
shared opportunity-attack budget, respects cover/total concealment, flat-footed
Combat Reflexes requirements, weapon threat and normal melee reach/plane/path
gates, and uses the full attack bonus. A separate once-per-round marker prevents
Combat Reflexes from increasing Opportunist frequency. Misses consume both uses;
errors leave the original draft unchanged. Source:
https://www.d20srd.org/srd/classes/rogue.htm#specialAbilities, Opportunist.
English forms now expose the trigger and attack rolls. Round identity follows
the existing encounter-seconds/6 opportunity ledger. Full initiative ordering,
automatic nonattack-event invalidation and natural-weapon threat setups remain
integration boundaries; immediate timing is not inferred from coordinates.
No tests, compilation checks or audits have been run; this remains unverified.

Unverified PHB Rogue Sneak Attack / Crippling Strike update: a native one-attack
melee queue now supplies Rogue 1..19 progression of 1..10 individual d6 rolls.
It requires denied Dexterity (including native invisible-melee facts and feint)
or a declared qualifying flank, visible reachable anatomy, no concealment and
a susceptible living target. Native critical immunity and relevant creature
types/subtypes prevent the extra damage. The next melee consumes the queue on
a miss or a different target; accepted dice combine with independently qualified
Sudden Strike and Skirmish before the single DR calculation, without critical
multiplication. Encounter end clears pending Sneak Attack.

Acquired Crippling Strike now applies 2 Strength damage when that Rogue Sneak
Attack actually deals positive damage after DR. It does not trigger from Sudden
Strike alone, a miss or a fully absorbed attack. Physical ability-damage immunity
and zero-score consequences use the extracted shared native ability-damage
helper, which is also used by poison stages. Source:
https://www.d20srd.org/srd/classes/rogue.htm, Sneak Attack and Crippling Strike.
Current boundaries: native Rogue progression only; other classes' extra-dice
stacking, ranged attacks, nonlethal Sneak Attack, full automatic flank geometry
and Improved Uncanny Dodge qualification remain pending. The explicit flank fact
must already account for target defenses. These are implementation additions,
not verification evidence; no tests, compilation checks or audits were run.

Unverified PHB Rogue Defensive Roll integration: the existing acquired-feature
and once-per-day logic now has a shared reduction helper. Direct pending weapon
hits against self may request Defensive Roll after concealment, extras and DR,
before temporary HP and actual HP loss. The helper checks whether damage would
reduce HP to zero or below, awareness, retained Dexterity, consciousness and
helpless/paralyzed/stunned/immobilized/bound conditions. A Reflex save against
actual damage halves that damage on success; the daily use is spent on either
result and Evasion does not apply. Damage and the pending hit close in one
transaction, so the integrated reaction does not create a second HP event.
Source: https://www.d20srd.org/srd/classes/rogue.htm#specialAbilities,
Defensive Roll. Shield Ally split/redirected damage is deliberately rejected
pending its interaction ruling; the older standalone blow resolver still requires
the caller to avoid submitting damage already applied by another action.

Incoming separate Sneak Attack/Sudden Strike components now also respect native
living-body, Critical Hits immunity, undead/construct/ooze/plant/elemental type
and incorporeal-subtype facts. Favored Enemy retains its separate rules: ordinary
critical immunity does not by itself suppress it, but native incorporeal facts do.
Sources: Rogue Sneak Attack above and
https://www.d20srd.org/srd/specialAbilities.htm#incorporeality.
Feature-specific exceptions, complete external anatomy/range/qualification and
unseparated legacy payloads remain boundaries. These changes are partial and
unverified. No tests, compilation checks or audits have been run.

Unverified incoming extra-damage update: native incoming weapon damage now
accepts separate typed Sneak Attack, Sudden Strike and Favored Enemy components.
Each component has independently bounded dice and flat damage and can appear
once. Base dice/flat damage exclude these extras. The Ninja concealment reaction
records actual remaining concealment and unseen status after attacker senses;
concealment blocks the two precision-strike components, while remaining Ninja
invisibility blocks Favored Enemy damage. A passed miss-chance roll does not
remove this protection. Accepted extras are added once before shared DR, Shield
Ally absorption and HP resolution. Sneak Attack/Sudden Strike dice are not
critical-multiplied; Favored Enemy uses flat damage only and its input includes
any confirmed critical contribution. Source:
https://www.d20srd.org/srd/specialAbilities.htm#invisibility and CAd pp.6-8
Sudden Strike (https://dtdnd.neocities.org/books/player/Complete%20Adventurer.pdf).
Attacker feature ownership and other qualifications, non-Ninja concealment with
no Ninja reaction, and older unseparated damage payloads remain external facts
or integration boundaries. This is not a complete general precision-damage
engine. The English form now separates the three extras from base weapon damage.
No tests, compilation checks or audits have been run.

Unverified native Ghost Step invisibility combat update: incoming confirmed hits
now freeze the active Ninja invisibility and Ki Dodge chances at registration.
Their single pending concealment check must resolve before damage, even if the
effect later expires. The maximum remaining chance is used once: invisible Step
50%, Ki Dodge 20%/50%, and supplied other concealment up to 50%. Effective True
Seeing bypasses these two Ninja sources; See Invisibility or another qualified
precise sense bypasses invisibility alone. Melee Blind-Fight permits one reroll
after the first concealment miss; ranged attacks do not receive that reroll.

Native invisible melee now requires sourced current opponent perception/defense
facts. It adds +2 to attacks against sighted opponents unable to see the ninja,
removes positive Dexterity and included dodge AC when denied, and makes that
denial available to native Sudden Strike. Blind-Fight cancels these melee attack
advantages; Uncanny Dodge preserves Dexterity separately. Existing stun removal
does not subtract the same Dexterity twice. Facts expire when encounter seconds
advance and clear on ghost-effect transitions or encounter end. Sources:
https://www.d20srd.org/srd/specialAbilities.htm#invisibility and
https://www.d20srd.org/srd/feats.htm#blindFight.
External creature senses, feats and included dodge AC remain explicit scene
facts. Native ranged attacks, hidden-square guessing/pinpointing, automatic
external precision-damage rejection and general spell invisibility integration
remain pending. Ghost Step remains partial and unverified; no tests, compilation
checks or audits have been run.

Unverified CAd Ghost Step / Ghost Walk update: Complete Adventurer printed pp.6-8
now supplies independent typed invisible-step, ethereal-step and Ghost Walk state.
Ninja 2/10/20 gates, one/one/two ki costs, unarmored/light-load qualification,
supernatural suppression and shared daily ki expenditure are enforced. Step uses
a swift action for one round; Walk uses the supernatural default standard action
and lasts one round per Ninja level. Walk inherits Ethereal Jaunt dismissal with
a standard action. Entry does not provoke opportunity attacks. Ethereal entry
requires Material origin and respects recorded Dimensional Anchor. Source:
https://dtdnd.neocities.org/books/player/Complete%20Adventurer.pdf.

Ethereal state feeds shared planar interaction and aura consumers. Expired or
suppressed ethereal effects require an explicit return before another action;
walls/terrain use supplied open-space facts, occupied actor spaces are rejected,
and obstructed returns require nearest-space confirmation plus one individual d6
per five feet shunted. Damage uses shared HP/massive-damage handling. Returning
does not refund ki or alter the underlying scene plane. Source for Walk's spell
inheritance: https://www.d20srd.org/srd/spells/etherealJaunt.htm.
Invisible Step feeds the shared invisible-condition query without changing plane;
its text does not import an unsupported attack-cancels-invisibility rule.
Native horizontal ethereal moves now update scene coordinates, enforce half
normal land speed for a declared move action and require a path without ethereal
force/abjuration barriers. Material solids and creatures do not block these moves.
Separate ethereal perception queries enforce the sixty-foot Material sight/hearing
limit while retaining supplied ordinary detection facts and blind/deaf/silence
conditions. Neither perception nor movement grants cross-plane attacks.
Vertical travel, complete invisibility attack/defense consumers and shared action
budgeting remain pending. Ninja and Monk ethereal activations cannot silently overwrite
each other. These additions remain partial and unverified. No tests, compilation
checks or audits have been run.

Unverified CAd Ghost Strike update: Complete Adventurer printed p.8, Ghost Strike,
now has native one-ki expenditure, Ninja 8 qualification, unsuppressed/unarmored/
light-load gates and a declared available move action without opportunity attacks.
Actual own-turn begin/end records delimit its next-attack window through the end
of the next turn; no six-second approximation replaces that boundary. The next
native melee attack consumes it even on a miss or against an ordinary target.
Physical Material/Ethereal attacks are permitted in both directions while active;
the attack treats incorporeal/ethereal foes as corporeal without granting magic,
ignoring DR or removing separate creature immunities. An external-attack entry
consumes the same pending use but does not resolve ranged/spell attack rolls or
their defenses. Encounter end clears the window and retains daily expenditure.
Source PDF: https://dtdnd.neocities.org/books/player/Complete%20Adventurer.pdf.
Full initiative/action budgeting, native ranged attacks, ordinary incorporeal miss
chance outside Ghost Strike and all spell-delivery interactions remain pending.
The feature remains partial and unverified; no tests, compilation or audits run.

Unverified native poison ability-damage update: eleven SRD profiles now support
separate initial and secondary Fortitude saves, one-minute secondary timing,
once-only stage resolution, individual damage dice, ability-score damage and
Constitution-related HP changes. Profiles: black adder venom, small centipede
poison, greenblood oil, medium spider venom, wyvern poison, large scorpion venom,
giant wasp poison, deathblade, purple worm poison, dragon bile and terinav root.
Source: https://www.d20srd.org/srd/specialAbilities.htm#poison, Poison table and
initial/secondary damage paragraphs. Exposure delivery must match the profile.
Successful initial saves do not cancel secondary saves. Existing body/class
poison immunities close both stages; structured living-body damage is required.
The English interface displays each exposure and its stage progress. This is
an implementation note, not verification evidence. No tests, compilation checks
or audits were run. Ability drain, HP poisons, sleep/paralysis toxins, mixed-score
stages, neutralization, delayed poison, automatic racial save modifiers and
living-construct damage exceptions remain outside this implementation.

Unverified CAd Poison Use / Improved Poison Use update: typed whole-dose records
now bind sourced contact/injury poison to an owned, available weapon. A dose ID
cannot be applied twice or overwrite an existing coating. Ninja 3 removes the
ordinary 5% application self-exposure risk; Ninja 9 changes the application from
standard to move action. Neither feature grants general poison immunity or
waives the separate DC 15 Reflex save on a natural-1 poisoned weapon attack.
A per-next-attack Reflex fact supports that native check and is consumed even
when the next attack does not need it. Failed accident checks assign the one
dose to a self-exposure event rather than also exposing a second target.

The first native manufactured weapon hit expends its coating. Contact poison
records exposure even if DR prevents weapon damage; injury poison records it
only after positive post-DR damage. Exposures retain poison source, dose, target,
time and circumstance. Initial/secondary toxin saves, immunity, ability damage,
delays, double-weapon ends, custom weapon identities, inventory dose acquisition
and complete application/action budgeting still need integration. The UI does
not pretend that recording an exposure has already applied toxin effects.
Sources: CAd p.7, Poison Use/Improved Poison Use; SRD Special Abilities, Poison
and Perils of Using Poison. No tests, compilation checks or audit were run.

Unverified CAd Sudden Strike melee update: native Ninja damage scales from 1d6
at level 1 to 10d6 at 19, increasing every two levels. A typed one-attack queue
records individual dice, target, denied-Dexterity/anatomy/vital-reach/concealment
facts and lethal attack mode. Native feints, stun/paralysis/helplessness and
unconsciousness also establish denial for this check. Flanking alone does not.
Targets with no positive Dexterity modifier can still qualify when denied it.
Concealment, nonlethal delivery, unreachable/indiscernible vitals and the current
native critical-immunity/body exclusions prevent extra damage.

Manufactured, unarmed and natural melee routines consume the next queued attack
even on a miss or different target. Nonlethal-only weapon tags suppress the
extra dice. Dice combine with ordinary damage and other eligible precision dice
before the minimum-damage floor and one DR/HP event; critical hits do not
multiply them. The UI requires per-attack facts and encounter end clears the
queue. Ranged 30-foot execution, per-attack batch inputs, complete nonlethal
weapon modes, living-construct exceptions, automatic perception/denial inference,
full Sneak Attack execution and qualification equivalence to sneak-attack dice
remain pending. Source: CAd p.7, Sudden Strike and its qualification sidebar.
No tests, compilation checks or audit were run.

Unverified CAd Ghost Sight update: unsuppressed Ninja 16 now has a native sheet
capability and per-target visual query for invisible/ethereal creatures. It
requires a conscious, nonblind observer, ordinary visual detection conditions
and no opaque solid barrier. Material observers can perceive ethereal targets;
arbitrary cross-plane vision is not granted. A transparent solid barrier can
permit sight while still blocking effect, unlike the line-of-effect requirement
of Blindsight. No unprinted 30-foot range, ki cost or armor/load gate is added.

This does not treat Ghost Sight as True Seeing: Ki Dodge concealment, unrelated
illusions, darkness, hiding and ordinary sight limits retain their own rules.
Seeing a creature does not authorize cross-plane weapon/spell interaction.
Automatic attack/concealment and hidden-target detection consumers, complete
ethereal-observer vision and other counters remain pending. Source: CAd p.8,
Ghost Sight. No tests, compilation checks or audit were run.

Unverified CAd Ghost Mind update: unsuppressed Ninja 14 can resolve a scrying
subschool caster-level check against DC 20 + Ninja level. The native operation
requires an actual registered casting, resolves its spell subschool from the
catalog and uses its frozen caster level. Natural 1/20 are not automatic results;
spell resistance/penetration modifiers are not substituted for this distinct
class check. The typed casting record retains die, level, DC, targeted/area
classification and outcome, preventing repeated rolls for the same casting.
No ki use, armor or load restriction is invented for this passive feature.

A failed targeted attempt is reported as failing against the ninja; an area
scan continues without detecting the ninja. Native per-recipient spell defense
requires the check before scrying detection of self and consumes the recorded
failure without applying it to other recipients. This does not implement full
remote sensor rendering, every scrying spell profile, independent external
casting workflows, later reacquisition after suppression changes or every
targeted-spell lifecycle transition. Those boundaries remain partial. Source:
CAd p.8, Ghost Mind. No tests, compilation checks or audit were run.

Unverified CAd Ninja Speed Climb update: a typed traversal request requires
Ninja 7, no worn armor, light load, one free hand and a climbable wall/slope.
One move action can cover current land speed without the ordinary accelerated
climb penalty. Shared Climb totals include Acrobatics. The interface records
the actual round-start horizontal surface and final movement of the round;
intermediate multi-action wall positioning is deliberately not resolved as an
end-of-round fall. A failed check by four or less makes no progress; failure
by five or more, or successful movement ending off a horizontal surface,
requires a fall.

Hard-ground falls use the supplied actual attained height and existing native
fall dice, Slow Fall, HP and massive-damage transitions. Unused fall dice are
rejected. Water/soft-surface falls require their own resolver. The class ability
does not grant a climb speed, remove ordinary climbing defense restrictions,
or waive environmental DCs. Scene movement, full action budgeting, multi-action
vertical paths, catching falls and other climb hazards remain pending. Sources:
CAd p.7, Speed Climb; https://www.d20srd.org/srd/skills/climb.htm . No tests,
compilation checks or audit were run.

Unverified CAd Ninja ki / Ki Dodge update: native daily capacity is half Ninja
level (minimum one) plus positive current Wisdom modifier. A separate daily
expenditure ledger feeds the native +2 Will bonus only while at least one use
remains and the supernatural source is not suppressed. The printed passive
condition is remaining ki; armor/load restrictions are enforced on power
activation. Calendar day refresh uses the existing daily-resource boundary.

Ki Dodge requires Ninja 6, no worn armor, light load, consciousness, unsuppressed
power and an available swift action during the ninja's own action. It spends one
ki use and creates a six-second 20% miss chance, upgraded to 50% at Ninja 18.
Activation provokes no opportunity attack. A registered pending weapon hit
against self must resolve the active concealment check before damage; one
percentile roll takes the higher of Ki Dodge and other remaining concealment.
True Seeing bypasses Ki Dodge, See Invisibility alone does not. The hit stores
the completed check, rejects rerolls, and cancellation blocks native HP damage.
Suppression preserves spent uses and original expiration; it also suppresses
Great Leap through the recorded class fact.

Other ki powers, complete shared swift/immediate budgeting, initiative-based
round boundaries, automatic attacker senses/other concealment inference, nonweapon
attacks and scene-save synchronization of the remaining-ki Will component still
need integration. Existing effects can outlast the final ki expenditure; no use
is refunded. Sources: CAd pp.6-8, Ki Power, Ki Dodge and Greater Ki Dodge. No
tests, compilation checks or audit were run.

Unverified CAd Ninja AC / shared-feature update: native Ninja AC now contributes
positive Wisdom plus one per five Ninja levels through level 20 to normal,
touch and flat-footed defenses. The printed nonstacking clause with Monk AC is
implemented by selecting the greater complete class contribution, without
combining class levels or adding Wisdom twice. The shared eligibility requires
no worn armor/used shield, light load and no recorded helplessness or
immobilization; nonlawful Monks retain their existing class contribution.
Imported Ninja AC direct modifiers are suppressed when native Ninja levels
supply the feature, preventing duplicate application.

Ninja 1 now qualifies the existing Trapfinding skill workflow. Ninja 12 Evasion
joins spell/breath protection resolution only without armor and with light load,
as explicitly required by its CAd text. This stricter condition is attached to
the Ninja source; it does not disable a separate qualifying Monk/Rogue/Scout or
explicit external Evasion source. Great Leap shares the no-armor/light-load
equipment predicate while retaining its own supernatural suppression input.
Full source replacement/prerequisite history, nonspell Reflex-half attacks and
other Ninja features remain pending. Sources: CAd pp.6-8, AC Bonus, Trapfinding,
Evasion and Great Leap. No tests, compilation checks or audit were run.

Unverified CAd Ninja registration / movement-skill update: the independent CAd
module now registers Ninja's d6, three-quarter BAB, good Reflex, poor Fortitude/
Will, six skill points, source-listed skills and weapon proficiencies. No armor
or shield proficiency is granted. All 20 table rows explicitly retain partial/
not-implemented status rather than treating registration as executable coverage.

Native Acrobatics adds +2/+4/+6 at Ninja 6/12/18 to derived Climb, Jump and
Tumble totals. No unprinted armor/load restriction is added to Acrobatics.
Great Leap has a Jump-check interface: Ninja 4, no worn armor, light load and
no supernatural suppression allows running-start DC treatment and one +4
Run-equivalent bonus. Actual running with Run can receive the same single bonus;
the two sources do not double it. Without a qualifying start, the supplied
running-start-sensitive DC doubles. This does not grant training, movement,
free jumps or an automatic landing. Speed-derived skill modifiers, complete
failed-jump consequences, movement paths, other Ninja features and automatic
antimagic-area detection remain pending. Sources: CAd pp.5-10, Table 1-1,
Great Leap and Acrobatics. No tests, compilation checks or audit were run.

Unverified Scout Free Movement save-consumer update: native spell defense
resolution now computes affliction save deltas from the read-only effective
context, so source-bound suppressed magical paralysis does not still reduce
Dexterity-based Reflex saves. The real encounter state remains the commit target;
neither original effects nor other recipients are deleted. Shared Engine save
helpers expose the same projection to native breath/challenge saves and Rogue
Slippery Mind, trap defense and Defensive Roll calculations. Defensive Roll's
paralysis eligibility gate now reads effective state as well; unrelated explicit
helplessness or denied-Dexterity facts remain authoritative.

Outgoing native melee attack totals already consume the projected derived sheet;
this change addresses separate raw-state save paths rather than adding a second
ability correction. Remaining raw-state consumers, bare or nonmagical paralysis,
slow/web/fog, full grappling/underwater actions and condition-source inference
remain pending. Sources: CAd p.13 and SRD Freedom of Movement. No tests,
compilation checks or audit were run.

Unverified Scout Free Movement effective-state update: eligible Scout 18 now
derives character values from a read-only context that suppresses active native
Paralyzed spell conditions bound to a recorded casting. Raw encounter effects
are retained, so changing armor/load to lose Free Movement can restore their
ordinary mechanical influence without recreating a spell. Current customized
equipment and native load facts establish eligibility without recursively
evaluating the character. Derived ability scores, AC and other sheet consumers
use this effective context rather than blindly applying magical paralysis.

Spell and breath Evasion consumers use the same context when checking paralysis.
Unrelated explicit helpless/bound/unconscious protection facts remain in force;
they are not assumed to come from a suppressed spell. Bare condition names,
poison/nonmagical paralysis, save-delta consumers outside the derived sheet,
action handlers that still read raw state, grapple state, slow/web/fog and
underwater attack execution still need integration. No original effect is
dispelled or deleted by a read-only query. Sources: CAd p.13 and SRD Freedom of
Movement. No tests, compilation checks or audit were run.

Unverified CAd Scout Free Movement update: a typed consequence query now checks
native Scout 18 and current light/no armor plus light load, without a duration
or daily resource cost. Named cases cover magical paralysis/slow, Solid Fog,
Web, resisting grapples, escaping grapples/pins and underwater hand-held weapon
use. The grapple cases distinguish defensive/escape checks from initiating an
offensive grapple; automatic success does not grant an extra escape action.
The underwater clause does not extend to hurled weapons, grant swim speed or
allow water breathing. The query does not infer blanket automatic rope escape
or general nonmagical paralysis immunity from the referenced spell.

The interface reports these consequences without deleting an ongoing effect or
silently clearing unrelated restraints. Effective-condition handling in existing
action guards, paralysis ability-score/AC calculations, complete grapple state,
underwater attack calculations and every magical movement impediment remain
pending. Therefore this row remains partial, not complete execution. Sources:
CAd p.13, Free Movement; https://www.d20srd.org/srd/spells/freedomOfMovement.htm .
No tests, compilation checks or audit were run.

Unverified CAd Scout senses update: Scout 10/20 now supplies nominal 30-foot
Blindsense/Blindsight in the sheet and a typed per-target perception query.
Current scene positions, occupied spaces, plane and line of effect determine
range/eligibility; unconsciousness/death, blocked sensory channels and solid or
transparent-solid barriers prevent the queried perception. Blindsense locates
creatures without removing concealment or unseen-attacker Dexterity denial.
Blindsight can discern creatures/objects and negate visual concealment within
range, but cannot read, distinguish color or cross into another plane. Its
vacuum limitation is explicit; a blocked Blindsight query does not invent a
fallback sensory channel. No armor/load restriction is added to these features.

The UI reports these distinctions without automatically overriding attack miss
chances or granting precision damage. Attacks, gaze effects, movement visibility,
other senses' fallback interactions and sensory-channel-specific counters still
need integration. The nominal sheet entry is not proof of perception through
barriers. Sources: CAd p.13, Blindsense/Blindsight; SRD Special Abilities,
Blindsight and Blindsense. No tests, compilation checks or audit were run.

Unverified Scout Rapid Reload binding update: the native class choice model now
distinguishes hand, light and heavy crossbows. Acquiring Rapid Reload requires
proficiency with that selected type; different acquired Scout slots may select
different types, but the same type cannot be selected twice. Imported choice
bindings receive the specific native crossbow names without widening the grant
to every crossbow. Existing other-source acquisitions remain outside this
selector's mixed-target support.

An explicit action query rechecks current proficiency and the acquired class
slot. With the native feat, hand/light reloads take a free action and heavy
reloads take a move action. Without its applicable benefit, the standard move/
full-round action remains. All these reloads still provoke opportunity attacks;
the feat allows bow-rate full attacks only for hand/light crossbows. The query
does not add ammunition, reload a tracked weapon, grant free actions or execute
an attack. Full ammunition/action-state integration and other acquisition-source
target reconciliation remain pending. Sources: CAd p.13 and
https://www.d20srd.org/srd/feats.htm#rapidReload . No tests, compilation checks
or audit were run.

Unverified Scout Skill Focus binding update: class feat acquisition records now
carry an optional typed skill target. Skill Focus requires a real catalog skill
and stores its canonical name. Different acquired Scout slots may select it for
different skills; repeating the same skill is rejected. Each acquired record
adds a native +3 skill component, including skills with no previously recorded
ranks, without granting training. Imported Skill Focus choice/modifier execution
is suppressed for the native-only case so multiple slots do not collapse into
one shared imported choice or receive duplicate bonuses. The UI records and
displays each selected skill.

Existing Skill Focus from another acquisition source is rejected at Scout
selection until a unified multi-source target model exists. Later additions
through other editors still need cross-source duplicate reconciliation; their
imported effects are not silently suppressed. Rapid Reload and other target-choice
feats, prerequisite loss and full historical reconstruction remain pending.
Sources: CAd p.13, Bonus Feats; SRD Feats, Skill Focus. No tests, compilation
checks or audit were run.

Unverified CAd Scout bonus feat update: independent acquired slots at Scout
4/8/12/16/20 enforce the printed 27-feat list and normal prerequisites. Selections
store the catalog feat identity, name, recording-time character level, scores,
BAB, ranks and held abilities. Existing slots cannot be overwritten through this
operation, duplicate active feats are rejected, and ordinary feat slots are not
spent. Native effect activation includes only acquired Scout slots, so retained
records do not grant a feat after its qualifying class level is lost.

The UI supports recording and displaying each slot. Missing catalog feats,
unresolved prerequisites and feats with target-choice effects are explicitly
rejected. Target binding (including Skill Focus/Rapid Reload), repeatable target
choices, historical reconstruction for backfilled characters, changed
prerequisites and complete execution of every allowed feat remain pending.
Acquisition evidence is not a claim that all feat actions are implemented.
Source: CAd p.13, Bonus Feats. No tests, compilation checks or audit were run.

Unverified CAd Scout proficiency update: the independent ProficiencyGrant model
now supports named weapons alongside weapon groups. Existing modules default to
an empty named list. Scout's level-1 grant supplies Simple, Handaxe, Throwing
Axe, Short Sword and Shortbow, plus light armor and no shields. The effect
pipeline seeds the named proficiencies into the same set consumed by native
weapon attacks, avoiding an erroneous nonproficiency penalty for those weapons.
No shield grant is added, and independently acquired proficiencies are retained.
This adds source-specific weapon names without widening Scout to all martial
weapons or reusing reference-project list syntax. Alternate catalog spellings,
variant replacements, complete armor skill-penalty consumers and other classes'
named weapon grants remain pending. Source: CAd p.12, Weapon and Armor
Proficiency. No tests, compilation checks or audit were run.

Unverified CAd Skirmish melee-damage update: native Scout extra damage is
1d6 at 1, increasing at 5/9/13/17. A typed queue supplies individual d6 results,
one target and explicit visible-anatomy/reachable-vital-spot facts for the next
native melee attack. Queueing and hit resolution check current turn qualification,
own-turn timing, plane, armor/load and riding status. Undead, constructs, oozes,
plants, incorporeal creatures and critical-hit-immune targets receive no extra
damage. The native target must be living. A miss or different target consumes
the queue without Skirmish damage; new/closed turns and encounter end clear it.

The extra dice join ordinary damage before the final minimum-damage floor and
the shared physical DR pass. They are not multiplied by critical hits, and do
not produce a second HP event or separate DR application. Native manufactured,
unarmed and natural melee attack consumers share the hook. Separate queued
facts are needed for each attack; ranged attacks, all attacks in a pre-submitted
batch, visibility/anatomy inference, source-specific target exceptions, other
Skirmish classes/feats and full movement/initiative scheduling remain pending.
The current queue applies only to the melee pipeline; it does not claim complete
Skirmish execution. Sources: CAd p.12 and official Errata p.1. No tests,
compilation checks or audit were run.

Unverified CAd Skirmish turn/AC update: native Scout turn records capture the
actual turn ID, starting grid position and plane before movement. A separate
movement operation requires current scene displacement of at least 10 feet from
that starting position, an explicit actual-movement fact, an open own turn,
light/no armor, light load and no recorded riding relationship. Distance uses
the scene's five-foot diagonal grid convention and position anchors rather than
occupied-space edge distance, so creature size cannot erase actual displacement.
Path length alone is insufficient. Once qualifying movement occurs, returning
closer to the start does not retroactively undo it.

Native AC contributes +1 competence at Scout 3, increasing at 7/11/15/19. It
competes with other competence AC bonuses and applies to normal/touch/flat-footed
AC. Closing the own turn preserves this AC until the next turn, while marking
off-turn damage ineligible. A new recorded turn clears qualification; six seconds
is the fallback expiration and encounter end clears the turn state. Armor/load,
riding and plane are rechecked when deriving AC. Full initiative scheduling,
legal movement paths, independent movement-source adjudication, extra damage
and target/attack restrictions remain pending. This does not claim complete
Skirmish execution. Sources: CAd p.12 and official Errata p.1. No tests,
compilation checks or audit were run.

Unverified CAd Scout terrain/stealth update: Scout 3 Trackless Step now records
no physical trail in natural surroundings unless the scout deliberately leaves
one; no extra armor/load condition is invented for that feature. Scout 8
Camouflage and Scout 14 Hide in Plain Sight now feed natural-terrain Hide
eligibility only with light/no armor and light load. Camouflage removes the
cover/concealment gate; Hide in Plain Sight separately removes the observation
gate. Neither automatically succeeds on an opposed Hide/Spot check.

Scout 6 Flawless Stride has a terrain query and joins existing undergrowth
passage resolution. With the printed armor/load conditions it negates qualifying
terrain slowing, terrain-caused damage and terrain impairments. Climb/Swim-check
terrain and magically manipulated movement impediments do not qualify. Separate
traps, spells and unrelated hazards remain; the query does not automatically
move an actor or post HP damage. This follows the full printed paragraph,
including its damage/impairment clause. The Hide form also no longer reads a
Favored Enemy field from a Hide eligibility result: Favored Enemy does not grant
a Hide bonus. Complete movement-path execution, stealth check resolution and
other sourcebooks' replacements remain pending. Source: CAd pp.12-13, named
Scout features. No tests, compilation checks or audit were run.

Unverified CAd Scout shared-feature update: native Scout 1 now qualifies the
existing Trapfinding Search/Disable Device/bypass workflow. Native Rogue 1 also
qualifies independently of imported IDs; other-source grants remain recognized.
Scout 2 contributes Uncanny Dodge to derived flat-footed Dexterity retention.
The PHB/CAd multiclass flanking query now counts acquired Scout/Barbarian/Rogue
sources and their contributing levels, including the second-source upgrade to
Improved Uncanny Dodge. Scout alone does not gain that upgrade merely by reaching
a higher Scout level. These are qualification/query integrations, not complete
automatic trap or attack resolution.

Scout 5 Evasion now feeds the existing shared protections used by spell and
breath Reflex-half damage. The referenced Monk Evasion rule restricts armor to
light/none and disallows use while helpless; it does not independently require
light carried load. The armor check now distinguishes worn armor from carried/
not-carried equipment and respects an explicit effective armor classification.
Other explicit encounter protection restrictions remain intact. This avoids
applying Battle Fortitude's stricter load gate to an unrelated class feature.
Alternative replacements, every nonspell/nonbreath Reflex-half effect and full
other-source Uncanny Dodge stacking remain pending. Sources: CAd pp.12-13,
Trapfinding/Uncanny Dodge/Evasion and their PHB class-feature references. No
tests, compilation checks or audit were run.

Unverified CAd Scout registration and conditional bonuses: the new independent
Complete Adventurer module registers Scout's d8, three-quarter BAB, good Reflex,
poor Fortitude/Will, eight skill points and source-listed class skills. Official
errata adds Disable Device. All 20 table rows retain source locators and explicit
partial/not-implemented execution status; catalog registration is not completion.
The module is included by the default rule database.

Native Battle Fortitude contributes a competence bonus to derived Fortitude and
initiative (+1 at 2, +2 at 11, +3 at 20), only with light/no armor and light load.
Native Fast Movement contributes a land-speed enhancement (+10 at 3, +20 at 11)
under the same armor/load restrictions. Effective armor overrides are respected;
carried/not-carried armor does not count as worn. Initiative modifiers retain
their type and stack by the shared bonus policy. Scout's enhancement competes
with Monk/other enhancement speed instead of adding to it. The load form also
serves Scout. A missing load record still assumes light load.

Proficiencies, native Scout Uncanny Dodge, Trapfinding, Skirmish, bonus-feat slots,
Evasion, movement/stealth features, senses, encounter defense synchronization,
alternative replacements and prestige advancement remain pending. Skirmish
implementation must use the errata: displacement from the turn-start position,
damage only after qualifying movement and no mounted use. Sources: CAd printed
pp.11-13 and official Errata p.1, linked in complete-adventurer.rules.json. The
source PDFs are local research cache files, not copied into the rule database.
No tests, compilation checks or audit were run.

Unverified Core I Paladin turning-source update: native Paladin 4 contributes
an effective turning level of Paladin level minus three only while native
standing is active and alignment is lawful good. The compatibility Paladin
TurnLevelBase/TurnDamagePlusBase modifiers are suppressed at their owning entity
instead of subtracting an assumed amount from the final mixed total. Other
classes' imported/native contributions remain intact. The generic native class
turning pass excludes Paladin to prevent double counting if its class profile
also declares turning. With no other contribution, a fallen Paladin has no
turning snapshot; independent Cleric or other retained contributions can still
produce one. Already spent attempts are not reset by falling or atonement.

This retains the existing shared turning pool and resolution model. Fully
independent turn/rebuke pools, mixed-mode source selection, source-specific
turning feats/items, every prestige-class advancement and resource spending
outside native turn/rebuke resolution remain pending. This is not a blanket
suppression of all turning on any character with a Paladin fall record. Source:
https://www.d20srd.org/srd/classes/paladin.htm#turnUndead and Ex-Paladins.
No tests, compilation checks or audit were run.

Unverified Core I Divine Health / Aura of Courage update: Paladin 3's disease
immunity now derives directly from native level and active standing, including
magical/supernatural disease origins. A recorded fall or loss of lawful-good
alignment suppresses that Paladin source without removing independent disease
immunities. Aura of Courage requires the active Paladin to be conscious and
alive. Native fear immunity applies to self; allied recipients within 10 feet
on the same plane receive +4 morale against fear. Charm alone receives no bonus
from this aura. Existing morale already included in scene saves is accounted for
and competing courage sources take the greater bonus rather than stacking.

Fear spell resolution, native Fear Aura and Daunting Challenge now consume these
rules. A shared fear-save path also applies Inspire Courage to those nonspell
fear saves. This does not retroactively remove an existing fear condition or
automatically update external immunity flags/other scene actors' class sheets.
Every other fear-producing channel, imported passive display grants, supernatural
suppression and complete ex-paladin source separation remain pending. Source:
https://www.d20srd.org/srd/classes/paladin.htm#divineHealth and #auraOfCourage.
No tests, compilation checks or audit were run.

Unverified ex-paladin spell-access update: the casting preview resolves the
actual casting class and rejects Paladin-source spellcasting when native standing
is fallen or alignment is not lawful good. Spell preparation likewise rejects
that Paladin track. The shared preview gates subsequent ordinary cast recording;
it does not deny spellcasting from an independent class merely because the same
character has Paladin levels. Existing preparations and spent slots remain as
history, so atonement cannot manufacture a resource refresh. Already-created
spell effects are not retroactively dispelled by this entry-point restriction.
Derived slot displays, every specialized casting/item activation route, imported
passive grants, turning contribution separation and special mount service remain
pending. Source: https://www.d20srd.org/srd/classes/paladin.htm#exPaladins .
No tests, compilation checks or audit were run.

Unverified Core I Paladin standing update: typed persistent fall records now
distinguish willful evil, a gross code violation and loss of lawful-good
alignment, retaining an event/source note and encounter timestamp. Native Divine
Grace, Smite Evil declaration/delivery, Remove Disease and the generic Paladin
feature action dispatcher require lawful-good alignment and no unresolved fall.
Recording a fall cancels a pending Smite declaration without refunding spent
resources. Merely returning to lawful-good alignment does not clear a recorded
fall. Completed appropriate atonement requires an explicit GM-resolution fact
and note; restoration archives the original fall and does not replenish uses.
The UI records these events rather than granting a free casting or deciding
whether behavior was evil/grossly against the code.

Alignment changes that have not been explicitly recorded as a fall are still
only dynamically suppressed; intermediate unsaved history is not reconstructed.
Imported passive grants, general Paladin spellcasting/turning paths, mount
service, advancement prohibition and atonement ritual execution still need
integration. Armor, weapon and shield proficiency must remain intact when that
broader suppression is added. Source:
https://www.d20srd.org/srd/classes/paladin.htm#exPaladins . No tests, compilation
checks or audit were run.

Unverified Core I Divine Grace update: native Paladin 2 adds the current positive
Charisma modifier to Fortitude, Reflex and Will in the derived character sheet.
Negative Charisma does not impose a penalty through this feature. The component
has no armor/load restriction and uses the current post-spell Charisma score.
Non-lawful-good alignment suppresses the native component. The imported Divine
Grace SAVE effect is suppressed when native Paladin levels supply the feature,
preventing duplicate application while preserving imported entity identities.

Encounter defense totals remain separately recorded facts: they must be updated
when synchronizing the sheet, rather than receiving Divine Grace a second time.
Automatic sheet-to-scene save synchronization and a persistent model for willful
evil/gross code violations and atonement remain pending. Lawful-good alignment
alone does not prove that no violation has occurred; this addition does not
claim full ex-paladin enforcement. Alternative class replacements, prestige
advancement and other Charisma-to-save features require source-specific rules.
Source: https://www.d20srd.org/srd/classes/paladin.htm#divineGrace and Ex-Paladins.
No tests, compilation checks or audit were run.

Unverified native Core I class DR update: Barbarian 7/10/13/16/19 supplies
DR 1/2/3/4/5 with no bypass, and Monk 20 supplies DR 10/magic. Independent typed
PhysicalReduction values feed self's physical mitigation directly; the existing
sheet receives a compatibility display projection. Neither feature depends on
an imported ability ID or formula variable. Armor, carried load and becoming a
lawful ex-barbarian/nonlawful ex-monk do not remove these retained benefits.
Identical imported/display/scene entries cannot add their amounts together:
the native physical resolver selects the highest applicable DR for each hit,
with zero as the minimum resulting damage. Magic bypasses the Monk reduction
but not the Barbarian reduction, so the latter can still apply to a magic hit.

This integrates the existing native physical weapon channels, including incoming
hits and Shield Ally's explicitly selected DR-ordering ruling. Spell, energy and
falling damage do not acquire weapon DR merely from this class change. Other
sourcebooks' DR progressions, special stacking permissions and unmodeled damage
channels remain pending. Sources:
https://www.d20srd.org/srd/classes/barbarian.htm#damageReduction and
https://www.d20srd.org/srd/classes/monk.htm#perfectSelf . No tests, compilation
checks or audit were run.

Unverified Core I Uncanny Dodge update: native Barbarian 2 and Rogue 4 now
establish Dexterity retention for flat-footed AC without depending on an imported
class ability ID. Existing other-source retention grants remain recognized.
Explicit immobilization, helplessness, paralysis, binding, stun, unconsciousness
or death prevents retaining a positive Dexterity contribution through this rule.
A negative Dexterity modifier remains a penalty, and armor's maximum Dexterity
cap remains in force. Lawful ex-barbarians retain Uncanny Dodge. This update
changes the derived flat-footed defense; it does not make immobilized creatures
retain Dexterity merely because a class grant remains active.

An explicit Core I Improved Uncanny Dodge query recognizes Barbarian 5, Rogue 8
or acquired Uncanny Dodge from both classes. Contributing class levels add; an
attacking rogue needs at least four more levels to use the printed exception.
The interface reports the threshold and flanking restriction without claiming
blanket sneak-attack immunity. Classes whose Uncanny Dodge has not yet been
acquired do not contribute to this Core I stacking query.

Normal/touch AC condition transitions, invisible-attacker attack selection,
automatic attack-path consumption of the flanking result, complete other-source
grant/replacement qualification and automatic scene-defense synchronization
still require integration. The combined bound-or-squeezing scene flag is not
alone treated as proof of immobilization. Sources:
https://www.d20srd.org/srd/classes/barbarian.htm#uncannyDodge and
https://www.d20srd.org/srd/classes/rogue.htm#uncannyDodge . No tests, compilation
checks or audit were run.

Unverified Core I Trap Sense update: native Barbarian and Rogue progression
supplies one bonus per three class levels through level 20, calculated separately
then added. It does not floor the combined class level. Spell-trap Reflex
resolution now uses this native progression instead of the compatibility
TrapSenseBonus variable. A registered trap defense form exposes the conditional
dodge AC bonus and an optional Reflex save, using current save modifiers and
Impetuous Endurance. Denial of Dexterity, explicit helplessness, unconsciousness,
paralysis, stun or immobilization suppresses the dodge AC component; the Reflex
component is separate. Search/Disable Device receive no bonus from this feature.

The defense query does not apply trap damage, automatically identify attacks as
traps, or resolve Evasion outside the existing spell damage pipeline. Other
sourcebooks' Trap Sense progressions/replacements and automatic trap attack AC
consumers remain pending; this Core I helper does not claim to include them.
Sources: https://www.d20srd.org/srd/classes/barbarian.htm#trapSense and
https://www.d20srd.org/srd/classes/rogue.htm#trapSense . No tests, compilation
checks or audit were run.

Unverified Core I Rage eligibility update: entering Rage now requires the
explicit own-action initiative fact in FeatureRequest and rejects lawful
ex-barbarians. The encounter's existing once-per-encounter ledger, daily budget,
active-Rage and fatigue/exhaustion checks remain in force. The form supplies the
new fact; old saved requests default to false rather than silently authorizing
a reaction. This is an initiative fact, not a complete turn scheduler.

Shared skill checks now reject Concentration and Charisma-, Dexterity- or
Intelligence-based skills while raging, except Balance, Escape Artist,
Intimidate and Ride. Skill definitions supply the governing ability; missing
metadata, alternate skill resolvers and other actions requiring patience or
concentration still need integration. Existing casting/item restrictions are
separate. Ending Rage preserves an already-dead actor rather than overwriting
death from another effect based only on remaining HP. Constitution HP increases
remain actual HP rather than a temporary-HP buffer. Alignment changes during an
already active Rage, complete feat-use restrictions and generic action economy
remain pending. Source: https://www.d20srd.org/srd/classes/barbarian.htm#rage
and Ex-Barbarians. No tests, compilation checks or audit were run.

Unverified Core I Barbarian Fast Movement update: native Barbarian levels now
supply +10 feet to land speed with no armor, light armor or medium armor, and
no more than medium load. Heavy armor or Heavy/Overloaded load suppresses it;
shields do not suppress this feature. An explicit effective armor classification
is respected for material/rule exceptions. Merely ignoring armor/load slowing
does not change eligibility. The bonus is separate from the Monk enhancement
bonus and is applied before armor/load speed reduction and movement cloning.
The imported Barbarian Fast Movement MOVEADD is suppressed when the native
class rule supplies the feature. Lawful ex-barbarians retain Fast Movement.

The shared load form is available for Barbarian as well as Monk characters.
Recording a new load derives the preview using that load, so a now-ineligible
class bonus cannot leak into its reported reduced speed. Actual weight-to-load
calculation, alternative class replacements and complete movement actions remain
pending. Source: https://www.d20srd.org/srd/classes/barbarian.htm#fastMovement
and Ex-Barbarians. No tests, compilation checks or audit were run.

Unverified Core I Monk AC update: the native class rule adds positive Wisdom
modifier plus one AC per five Monk levels through Monk 20. An untyped native
component applies equally to normal, touch and flat-footed AC; merely becoming
flat-footed does not remove it. Worn/used armor or shields, recorded Medium/Heavy/
Overloaded load, unconsciousness, explicit helplessness, paralysis, binding or
immobilization suppress it. A single ambiguous bound-or-squeezing flag is not
treated as proof of immobilization. The imported Monk AC entity's direct AC
modifier is suppressed when native Monk levels supply the component, preventing
double counting. Current Wisdom is used; a negative Wisdom modifier does not
become a penalty through this class feature. Nonlawful ex-monks retain it.

A Monk load form now records the shared native land-movement load category and
preserves other recorded movement constraints. This supplies one consistent
load fact to Monk AC, Fast Movement and Flurry. Actual carried weight is not
calculated automatically; without a load record the prior light-load assumption
remains. Alternative class replacements, prestige/epic advancement and effects
that immobilize actors without recording a corresponding condition remain
outside this implementation. Other scene actors' AC facts are not overwritten.
Source: https://www.d20srd.org/srd/classes/monk.htm#ACBonus and Weapon and Armor
Proficiency. No tests, compilation checks or audit were run.

Unverified Core I Fast Movement update: native Monk levels now supply the Core I
land-speed enhancement bonus, +10 feet per three levels through Monk 20. Worn
armor, a used shield or a recorded Medium/Heavy/Overloaded load suppresses that
bonus. Carried/not-carried armor or shields do not count as worn/used. Ignoring
armor/load slowing does not waive the Monk eligibility restriction. A missing
native load record retains the existing light-load assumption; automatic carried
weight/load calculation is not claimed.

Movement additions now preserve their bonus type in the typed effect pipeline
and combine by target mode before movement cloning and armor/load speed caps.
The Monk enhancement therefore competes with other enhancement bonuses instead
of stacking with them, while unrelated bonuses remain. The imported Monk Fast
Movement entity's MOVEADD effect is suppressed when native Monk levels supply
the progression, preventing double counting; imported identities and unrelated
variable definitions remain available for compatibility. Alternative class
features, prestige/epic advancement, non-land Monk speed bonuses and complete
movement-action execution still require explicit native rules. Source:
https://www.d20srd.org/srd/classes/monk.htm#fastMovement and Weapon and Armor
Proficiency. No tests, compilation checks or audit were run.

Unverified Core I Slow Fall update: the damage-distance progression now derives
directly from native Monk class levels, without requiring the compatibility
ability ID or SlowFallLVL variable. Monk 4 reduces effective fall distance by
20 feet, with another 10 feet at each even level through Monk 18; Monk 20 takes
no fall damage when the wall condition is met. Nonlawful ex-monks retain this
ability. The existing accidental hard-surface fall operation requires the wall
within reach and a physically capable character, validates exactly the remaining
d6 results (maximum 20 dice), bypasses weapon DR and applies shared HP/massive
damage rules. This changes damage distance, not actual movement or landing
position. Deliberate jumps, yielding surfaces, water and Jump/Tumble mitigation
remain outside that event type; prestige-class advancement of Slow Fall requires
an explicit native advancement rule rather than a legacy variable. Source:
https://www.d20srd.org/srd/classes/monk.htm#slowFall . No tests, compilation checks
or audit were run.

Unverified Monk load consistency update: a recorded Medium, Heavy or Overloaded
land-movement load now prevents Flurry of Blows even if the request separately
claims a light load. Ignoring a load's movement-speed reduction does not change
the load category and therefore does not waive this restriction. With no native
load record, the existing explicit light-load fact is still required. Native
Fast Movement enhancement-bonus attribution and load suppression are now
implemented as described above; automatic weight-to-load calculation remains
pending. Unrelated speed bonuses remain separate.
Source: SRD Monk, Weapon and Armor Proficiency / Flurry of Blows. No tests,
compilation checks or audit were run.

Unverified ex-knight update and correction: PHB II p.30 explicitly states that a
nonlawful ex-knight loses Knight's Challenge benefits and cannot use abilities
that spend its uses, but no longer takes Knight's Code penalties. The previous
implementation note treating a nonlawful ex-knight as an exhausted lawful knight
was incorrect and is superseded here. Shared challenge resolution and Bond of
Loyalty reject nonlawful characters. Existing Fighting Challenge attack/damage
and Will bonuses stop contributing while nonlawful, as do defeat-related
challenge gains/losses. The code-violation operation rejects ex-knight penalties,
and recorded code penalties do not contribute while nonlawful. Other Knight
features, including bonus feats, Shield Ally, Armor Mastery and Impetuous
Endurance, remain available; no blanket class-feature lock is applied.

Eligibility returns when alignment becomes lawful; spent daily uses are not
refunded. Recorded encounter history is retained rather than erased by a derived
query. Already applied effects on other actors retain their recorded durations;
this change does not invent retroactive dispelling. Intermediate alignment
changes that are never saved/observed are not reconstructed. Source: PHB II
p.30, Ex-Knights. No tests, compilation checks or audit were run.

Unverified Knight's Code update: typed violation events cover claiming a
flanking bonus, attacking a flat-footed opponent and dealing lethal damage to
a helpless opponent. Each distinct recorded violation loses one available daily
Knight's Challenge use; if unavailable, a fixed -2 attack/save penalty remains
for the rest of the day. Repeated violations do not stack that fixed penalty.
Duplicate event IDs are rejected. Calendar day refresh clears violation IDs and
the penalty along with the daily resource ledger; gaining challenge uses during
the day does not remove the penalty. Nonlawful ex-knights are exempt from these
penalties and cannot be charged through this operation (PHB II p.30).

The penalty is consumed by native manufactured/natural melee attacks, melee
touch charges, class vitality touch attacks, shared feature saves, spell-defense
saves, environmental saves, disease/negative-level saves and massive-damage
saves. Skill/ability checks receive no such penalty. Violation facts still
require explicit recording; flanking, flat-footed targeting and nonlethal attack
classification are not yet automatic event producers. Standalone attack/save
calculators without character context still require integration. These changes
do not certify full code enforcement or other ex-knight transitions. Source:
PHB II p.27, The Knight's Code. No tests, compilation checks or audit were run.

Unverified Bond of Loyalty update: Knight 16 can spend one shared daily Knight's
Challenge use for an additional save, once per six-second interval. Both success
and failure consume the use. The operation deliberately bypasses the ordinary
control-effect action guard, as the printed ability remains usable while an
opponent controls the knight; a dead or unconscious knight is still rejected.
Nonlawful ex-knights cannot spend the challenge resource through this operation.
Native spell retries require the catalog mind-affecting descriptor, an original
save/DC and an ongoing condition on self. Successful retries remove only that
casting's conditions on self, preserving the casting and other recipients.
Native retries currently require a save-negates outcome; partial-save condition
transitions are rejected rather than silently treated as full negation.
School/origin/courage conditional spell bonuses and Impetuous Endurance apply.

External mind-affecting abilities have separate typed records with source,
original save/DC, expiration and ended status. Successful retries end only the
selected record; external consequences must be synchronized in their own
tracker. Their source-specific bonuses must be included in scene defense facts.
No original save type/DC is invented for effects with no original saving throw.
Exact initiative round resets, generic free-action scheduling, automatic binding
of nonspell consequences, external partial-save outcomes and mind-affecting
effects stored outside native spell conditions remain pending. Source: PHB II
p.27, Bond of Loyalty. No tests, compilation checks or audit were run.

Unverified Impetuous Endurance update: a shared saving-throw predicate removes
natural-1 automatic failure for the active character at Knight 17. The die plus
bonus must still meet the DC; natural 20 remains automatic success. Other scene
actors do not inherit the active character's ability. Native feature saves,
spell defenses, environmental saves, monk effects, rogue retries/Defensive Roll,
bard saves, companion saves and disease/negative-level saves now use the shared
predicate. The shared HP damage function receives character context so massive
damage uses the same exception, including transferred Shield Ally damage.
Attack rolls, critical confirmations and environmental ability checks retain
their own rules. Separate fact-only incarnum save routines still lack character
recipient context; this is not a claim that every save consumer is integrated.
The spell natural-1 equipment exposure notice is independent of whether the
creature ultimately succeeds on its save. Source: PHB II p.28, Impetuous
Endurance. No tests, compilation checks or audit were run.

Unverified Core I declared-strike update: Quivering Palm and Stunning Fist now
consume their pending declaration on the next resolved native weapon attack,
including an attack against a different target. Changing targets forfeits the
declared delivery without refunding its spent weekly/daily use. A later attack
cannot reuse the old declaration. Misses and hits dealing no physical damage
also fail delivery. Quivering Palm's SRD text does not explicitly impose an
unarmed-only weapon restriction; no such restriction has been invented here.
The existing Stunning Fist unarmed check remains specific to that feat. Manual
external Quivering Palm blow resolution still depends on supplied damage and
incorporeality facts. Other attack channels, generic action scheduling and
antimagic/death-protection interactions still need integration. Source:
https://www.d20srd.org/srd/classes/monk.htm#quiveringPalm and
https://www.d20srd.org/srd/feats.htm#stunningFist . No tests, compilation checks
or audit were run.

Unverified shared incoming-hit integration for the Core I Deflect Arrows option:
the reaction now requires the actual pending ranged weapon hit against self,
checks its recorded attacker and rejects cancelled or resolved events. Success
cancels that same event, preventing later damage through the incoming weapon
resolver. Reusing a previously deflected ID to register another hit is rejected.
The UI exposes deflection on pending ranged hits and makes incoming-hit entry
available to Monk 2 and explicitly selected Deflect Arrows characters. The active
feat is still checked by the engine; class level alone is insufficient. Hand
occupancy, awareness and massive/spell-generated origin remain external facts.
Once-per-round timing still uses the six-second fallback. Other damage channels
and automatic ranged hit generation remain separate integration work. Source:
https://www.d20srd.org/srd/feats.htm#deflectArrows . No tests, compilation checks
or audit were run.

Unverified Shield Ally / Improved Shield Ally update: independent native state
records an adjacent allied recipient, activation expiration and committed
per-attack absorption. Knight 6 can choose half absorption; Knight 14 can choose
full absorption once per six-second interval. Choices attach to a confirmed
physical weapon hit before its damage dice are supplied and cannot be revised.
Adjacency, plane, allied status and knight capability are checked at activation
and commitment. Committed decisions remain attached to the original attack;
moving actors or ending protection cannot rewrite a previously committed event.
Cancelled hits apply no damage. Separate HP, temporary-HP and massive-damage
transitions apply to the two recipients. Odd half-damage remainders stay with the
ally so the split preserves the original damage total.

The source does not specify damage-reduction ordering for this transfer. The
activation form therefore requires an explicit table ruling: apply ally DR then
divide without a second DR application, or divide raw damage then apply each
recipient's DR. Neither ordering is presented as a printed rule. Activation
requires the initiative tracker's immediate-action availability fact and reports
the corresponding swift-action cost. Protection can be ended explicitly at the
next turn; six seconds is only the current fallback. Exact initiative-based
expiration/round resets and shared immediate/swift-action budgeting still need
integration. Incoming hit eligibility, critical contributions and weapon origin
remain external facts; spells and other effects must not use this weapon channel.
This does not implement nonlethal damage, energy riders or arbitrary damage
redirection in other combat paths. Source: PHB II p.28, Shield Ally and Improved
Shield Ally. These additions have not been compiled, tested or audited.

Unverified Mounted Combat update: a native riding relationship and pending
confirmed weapon-hit record now support one Ride reaction per six-second turn
interval. The character must have the active feat and one Ride rank; rider/mount
position, consciousness and plane are checked. The Ride result must strictly
exceed the recorded attack total. The attempt is spent on success or failure.
Success cancels the hit; the damage operation cannot apply damage from a cancelled
or already resolved event. Uncancelled damage uses explicit dice/bonus facts,
native physical DR and shared HP/massive-damage resolution. Incoming attack totals,
confirmed critical contributions and hit eligibility remain external facts.
Mount suitability, mounting actions, coupled movement, initiative-specific round
boundaries, nonweapon hit reactions and full NPC attack generation remain pending.
Sources: PHB II p.27 and https://www.d20srd.org/srd/feats.htm#mountedCombat .
These additions have not been compiled, tested or audited.

Unverified Knight feat update: native class slots at Knight 5/10/15 now restrict
selection to the printed list and evaluate ordinary prerequisites against current
recording-time character scores, BAB, skills and active abilities. General feat
slots are not spent. Acquired selections retain their recording-time qualification
inputs; missing historical data is not invented for backfilled characters. Mounted
Combat is separately activated as the fixed Knight 2 grant. Weapon Focus is fixed
to lance in native choice binding and adds +1 in the melee resolver; simultaneous
other Weapon Focus targets are rejected until multiple-target support is added.
The native operations do not waive feat prerequisites. Remaining boundaries:
historical prerequisite reconstruction for backfill, loss of prerequisites after
acquisition, mounted attack execution, draw/Diehard/Endurance action paths and
complete interaction with other feat pools. Source: PHB II pp.27-28. No tests,
compilation checks or audit were run for these additions.

Unverified Armor Mastery update: explicit native land-movement conditions now
feed snapshot walk speed after movement bonuses. Knight 4 ignores medium armor's
standard speed reduction and Knight 9 also ignores heavy armor's. Carried load
remains separate, uses the worse standard reduction rather than multiplying
armor/load reductions, and may still slow a knight with Armor Mastery. The SRD
20–100-foot carrying-load table is represented; unlisted speeds need a sourced
reduced-speed ruling. Heavy armor/load run multipliers, Run feat adjustment,
overloaded full-round staggering and an independent speed cap are reported.
Worn-armor classification comes from available equipment with explicit overrides
for special materials. Racial/other movement exceptions and carried-load category
remain scene facts. This does not yet apply load-based Dexterity caps, check
penalties, nonland movement restrictions, or full movement paths. No movement
condition means the prior unencumbered movement view. Sources: PHB II p.28 and
https://www.d20srd.org/srd/carryingCapacity.htm . Not compiled, tested or audited.

Unverified implementation update: Knight Shield Block now has opponent
designation and a normal/touch AC query; only the chosen opponent receives the
additional shield defense and ordinary touch AC excludes it. Bulwark of Defense
stores each opponent's turn-start threat fact and computes difficult-terrain
costs for currently threatened squares, without multiplying existing difficult
terrain again. Vigilant Defender adds Knight level to the applicable Tumble DC
and has an explicit opponent skill-check form. These are native scene operations,
not complete weapon-reach, movement, initiative or incoming-attack automation.
Threat geometry, action timing, base DC and opponent skill modifiers remain
explicit scene facts. Source: PHB II printed pp.27-28, read directly from the
source PDF. These additions have not been compiled, tested or audited, and their
coverage notes remain partial rather than verified.

`data/rules/phb2-classes.rules.json` preserves the existing class IDs and 20-row progressions. All 40 Dragon Shaman/Knight rows have rule summaries, source pages and explicit data/qualification/execution boundaries.

| Class | Rule facts recorded | Additional values |
|---|---|---|
| Dragon Shaman | Seven auras, switching/deactivation/range/incapacitation; ten totem adaptations; Skill Focus restrictions and fallback; breath weapon; draconic resolve; touch of vitality and condition removal; natural armor; energy immunity; commune with dragon spirit; wings; loss of features and totem replacement | Aura damage/resistance/fast healing/DR, Skill Focus counts, adaptation CL/DC and shared range, immunity flags, 5/10/20-point condition-removal costs |
| Knight | Shared challenge resources and eligibility; three challenges; code violations; shield block; bulwark of defense; armor mastery; bonus feats; vigilant defender; shield ally/improved shield ally; call to battle; bond of loyalty; impetuous endurance; loyal beyond death; loss of challenges when nonlawful | Starting-square threat requirement, armor speed flags, ally damage sharing and full-absorption frequency, reroll costs, natural-1 handling, survival cost and HP thresholds |

Numeric facts do not receive fictitious `resolution` entries. Recording a condition-removal cost does not certify removal of negative levels, disease or ability damage. Aura choices/effects, adaptations, Skill Focus choices, ally damage sharing, code and ex-class transitions remain subject to implementation audit.

### Corrections made during verification

1. Dragon Shaman known-aura calculation used integer division incorrectly. The corrected formula is `min(7,3+floor((CLASSLEVEL-1)/2))`, producing `3,3,4,4,5,5,6,6,7,7,7,7,7,7,7,7,7,7,7,7` at levels 1–20.
2. Knowledge (Arcana) was added as a Dragon Shaman class skill independent of totem, following page 1 of the [official PHB II errata mirror](https://dtdnd.neocities.org/books/player/Player%27s%20Handbook%20II%20%5BErrata%5D.pdf).
3. Printed pages 26–27 do not specify Daunting Challenge's duration. All three errata pages were checked and do not resolve this. The borrowed `5 + Charisma bonus` duration was removed. Execution now requires `duration_ruling: {rounds, reason}` with a web form. Missing, zero, blank-reason and overflow inputs fail atomically; valid rulings are recorded in result facts. Fighting Challenge and Test of Mettle retain their specified durations.
4. Daunting Challenge targets all qualifying creatures; Test of Mettle specifies enemies. Shared enemy-only filtering was corrected while preserving hearing, Intelligence, language, CR, per-target daily limits and fear immunity checks.

## Core I: 131 summaries recorded

The sparse feature milestones match the SRD Special columns; empty levels do not receive invented features. Each `summary` records paraphrased facts; each `coverage.note` supplies a URL, named source sections and implementation boundaries. Increased uses, composite milestones and choice-based abilities preserve their existing row structure.

| Class / source | Summaries | Main coverage |
|---|---:|---|
| [Barbarian](https://www.d20srd.org/srd/classes/barbarian.htm) | 20 | Fast movement, illiteracy, rage uses/restrictions/fatigue, uncanny dodge, trap sense, DR, alignment changes |
| [Bard](https://www.d20srd.org/srd/classes/bard.htm) | 10 | Perform thresholds, shared music resources, targets/range/duration/saves, lore, spontaneous spells and exchanges |
| [Cleric](https://www.d20srd.org/srd/classes/cleric.htm) | 1 | Turning/rebuking, domains and slots, aura, alignment, spontaneous conversion, ex-class rules |
| [Druid](https://www.d20srd.org/srd/classes/druid.htm) | 18 | Companion, nature features, wild shape uses/sizes/types/equipment, separate elemental resources, equipment restrictions, ex-class rules |
| [Fighter](https://www.d20srd.org/srd/classes/fighter.htm) | 11 | Bonus feat counts, candidate scope, prerequisites and separation from general feats |
| [Monk](https://www.d20srd.org/srd/classes/monk.htm) | 20 | Bonus feats, flurry, unarmed attacks, AC/speed, slow fall, immunities, healing, quivering palm, extraordinary features and multiclass restrictions |
| [Paladin](https://www.d20srd.org/srd/classes/paladin.htm) | 12 | Smite, divine grace/lay on hands, immunities/aura, turning/spells, mount, weekly remove disease, code and multiclass restrictions |
| [Ranger](https://www.d20srd.org/srd/classes/ranger.htm) | 15 | Favored-enemy selection/scaling, style armor conditions, companion effective level, tracking, concealment and spells |
| [Rogue](https://www.d20srd.org/srd/classes/rogue.htm) | 18 | Sneak eligibility/exclusions, trapfinding/disarming, Evasion, uncanny dodge and special-ability choices |
| [Sorcerer](https://www.d20srd.org/srd/classes/sorcererWizard.htm) | 1 | Familiar acquisition/loss/replacement, known spells and exchanges |
| [Wizard](https://www.d20srd.org/srd/classes/sorcererWizard.htm) | 5 | Familiar, Scribe Scroll, spellbook, specialization/prohibited schools and bonus-feat eligibility |

Turning also cites [SRD Special Attacks](https://www.d20srd.org/srd/combat/specialAttacks.htm#turnOrRebukeUndead). Druid wild shape uses the current SRD alternate-form rule. A Thousand Faces changes physical appearance without affecting equipment and is not an illusion. Ordinary and elemental wild-shape uses are separate; Remove Disease and Quivering Palm use weekly limits. Recording these distinctions did not by itself implement their resource transitions.

### Coverage meanings

- `data: recorded`: the summary exists; this does not mean full transcription of the PHB, spell/feat/domain lists, companions or familiars.
- `qualification: partial`: level grants/imports exist; all Perform, armor, terrain, target, alignment and behavioral conditions have not been audited.
- `execution: partial`: concrete implementation evidence exists within the stated boundary. It may cover only values or one component of a composite row.
- `execution: not_assessed`: implementation has not yet been individually checked. It does not mean no implementation exists; absence of a native resolver cannot establish that the imported runtime lacks the feature.

At summary completion, all 131 entries were nonempty: 31 partial and 100 not assessed. The text-only transcription preserved IDs, names, levels, formulas, effects and execution configuration. Subsequent implementation work intentionally changed runtime behavior and is tracked separately in [the fixed 100-row implementation audit](CORE_I_IMPLEMENTATION_AUDIT.md).

Current aggregate coverage: **85 partial, 46 not assessed**. Of the original 100-row scope, **54 have partial evidence and 46 await individual audit**. Unfinished components of partially audited rows remain in scope. Full music concentration/persistence, wild shape, mount replacement, delayed death, ex-class and atonement transitions are not certified.

## Verification

- `cargo test -p pcgen-engine --test class_registry`: class integration tests. `core_class_source_table_numeric_audit` separately covers 11 classes by 20 levels of BAB, Fortitude, Reflex, Will, hit dice and skill points; it is not full feature execution coverage.
- `phb2_source_rules_and_daunting_duration_ruling`: known auras across 20 levels, condition-removal values, errata skill, atomic invalid rulings, valid duration, allies and undead immunity.
- `cargo check -p pcgen-web`: request and form integration.
- `cargo fmt --all -- --check` and `git diff --check`: formatting checks.

Historical transcription checks passed: 131 nonempty summaries with source sections and boundaries; counts `20/10/1/18/11/20/12/15/18/1/5`; structure unchanged outside summary/coverage/source locator edits. The initial 12-test class suite passed; affected subsets were rerun after corrections without unnecessarily repeating the unchanged numerical matrix.

The latest full affected class run before Bardic Knowledge passed 29 tests with the unchanged numerical matrix skipped. The subsequent Bardic Knowledge test, web compilation and formatting checks passed separately. See the implementation audit for named tests and specific limits.

Strict Clippy was not clean: existing diagnostics include the large native-rule enum, functions with many arguments, redundant borrows and manual ceiling division. These were not mass-rewritten during transcription. No repository-wide lint or full rule-execution certification is claimed.

Wild Empathy now has native interaction and attitude records, with targeted checks of eligibility, synergy and atomic attitude transitions. Dedicated UI and remaining boundaries are recorded in the implementation audit.

Latest verification after Wild Empathy and the synergy dependency correction: 31 affected class tests passed (the unchanged numerical matrix was skipped), the attitude-table unit test and formula-vocabulary unit test passed, and web compilation passed.

Implementation continuation — Wu Jen book reconstruction and duplication (unverified):

The independent reconstruction ledger now has English creation, completion and
abandonment controls. Prepared-memory writing reserves 24 hours and 100 gp per
page; own-book duplication reserves 12 hours and 50 gp per page. Each spell uses
its level in pages, with a one-page minimum. Both modes require a currently
unspent ordinary prepared Wu Jen copy and consume one at completion without
creating a spell-cast event. Receiving-book entries are stored unprepared.
Full-draft completion preserves the spell entry, prepared expenditure, materials
and native acquisition-history event together. Reservations share book capacity
with ordinary inscription; abandonment returns unused materials and retains
actual spoiled pages. Historical completion binds the canonical prepared identity
and actual reservation/consumption records rather than present-day counters.

Source: Complete Arcane, Wu Jen spellbooks (pp.15–16), applying the SRD
[Replacing and Copying Spellbooks](https://www.d20srd.org/srd/magicOverview/arcaneSpells.htm),
with the adjacent writing time, pages and materials rules. The duplication mode
applies the stated same replacement procedure, including prepared-memory
consumption, at half time and material cost. The discount is never applied to
learning an unknown spell.

Boundaries: ordinary prepared copies only; prepared metamagic identities,
higher-slot allocation, borrowed-book preparation checks, automatic inventory
creation/payment, magical cost waivers and special book item mechanics remain
incomplete. Access and actual work/loss are sourced confirmations, not automatic
world simulation. This continuation did not run tests, compilation or audits.

Implementation continuation — Wu Jen borrowed-book preparation (unverified):

A separate native operation and English form now prepare one additional ordinary
copy from registered deciphered non-scroll writing. The spell must already be
known and recorded in an own book. Every attempt checks Spellcraft DC 15 + spell
level; success adds one copy, while failure adds none and blocks further attempts
from that same physical document and spell until the actual daily reset. The key
uses the document identity rather than the registration ID so aliases cannot
reset the failure restriction. Every result records source, document, time, total
and DC. Ordinary capacity, casting ability and no-expenditure preparation gates
are applied before resolving the roll. No permanent book access, knowledge,
material charge or scroll consumption is granted.

Source: SRD Arcane Spells, Wizard Spells and Borrowed Spellbooks:
https://www.d20srd.org/srd/magicOverview/arcaneSpells.htm ; Complete Arcane
pp.15–16 applies wizard spellbook procedures to Wu Jen. This closes the ordinary
borrowed-book preparation boundary recorded above. Preparation time, rest and
physical reading conditions require actual sourced confirmation; their complete
timeline simulation, metamagic and higher-slot preparations remain incomplete.
No tests, compilation checks or audits were run.

Implementation continuation — physical magical-writing identity (unverified):

Wu Jen deciphering now binds failed-check daily restrictions to the normalized
physical document and spell instead of a registration ID. Existing ID-bound
failure records remain effective across aliases until the actual daily reset.
Successful deciphering propagates to existing registrations of that same writing;
a later alias inherits the established deciphering result. Another physical
book's version of the spell remains independent. Registration rejects conflicting
scroll classification or spell levels for one physical writing.

Document-based preparation and deciphering keys use a length-delimited document
identity to prevent punctuation in document/spell labels from creating ambiguous
resource keys. Previously stored borrowed-preparation failure keys remain
recognized. This does not infer that differently named documents are the same
physical item; stable actual document identities remain required input.

Source: SRD Arcane Spells, Arcane Magical Writings and Wizard Spells and Borrowed
Spellbooks, https://www.d20srd.org/srd/magicOverview/arcaneSpells.htm . The source
limits failed deciphering to that writing until the next day and retains successful
deciphering permanently. Automatic Read Magic or creator assistance still records
an actual external result and may resolve the writing without a new skill check.
No tests, compilation checks or audits were run.

Implementation continuation — retain completed physical book acquisitions (unverified):

Ordinary character edits now preserve completed native Wu Jen inscription and
reconstruction records plus their exact spell-level/physical-book entries,
including characters without build history. This prevents a paid, completed
acquisition from silently becoming an editable knowledge row. Prepared-copy
counts remain separate and are not frozen by this guard. Book loss/unavailability
continues through the existing sourced book-access operation, retaining learned
knowledge and outstanding preparations. Destruction, erasure, deliberate removal
and replacement of completed acquisition provenance require a dedicated sourced
transaction and are not implemented by ordinary editing.

Reconstruction history projection also requires an acquired Wu Jen track, the
same bounded operation identity accepted by the live operation, bounded physical
book identities and normalized distinct source/receiving books. Duplicate target
entries compare normalized book identities. Case or surrounding whitespace can
no longer create a second physical copy within the same book in that projection.

Source: Complete Arcane pp.15–16 and SRD Arcane Spells, Replacing and Copying
Spellbooks, https://www.d20srd.org/srd/magicOverview/arcaneSpells.htm . The edit
constraints preserve native completed acquisition evidence; they do not claim
that source rules prohibit destroying or erasing a book. No tests, compilation
checks or audits were run.

Implementation continuation — Swashbuckler incoming melee Dodge (unverified):

A dedicated physical-melee-weapon defense transaction now resolves an actual
attack d20 against sourced complete AC, replacing only the explicitly included
Swashbuckler class dodge contribution with the currently eligible native bonus.
Natural 1 misses, natural 20 hits and other rolls compare the complete total.
Both outcomes retain a unique sourced attack record; a hit also enters the
existing native incoming-weapon ledger for reactions, DR and damage resolution.
A miss creates no hit. One transaction advances one revision, charges no defender
action or daily use, and cannot reuse its attack identity. English controls and
persisted outcome details are available. This closes the hit/miss boundary for
this dedicated physical melee path; the earlier contribution-only query remains
available for other externally resolved attack types.

Source: Complete Warrior p.12, Dodge Bonus,
https://trowa.big-metto.net/CORE_-_Complete_Warrior.pdf . The printed class bonus
is limited to the selected opponent's melee attacks and requires light/no armor
and a light load. Existing native Dexterity eligibility and effective-level tier
logic continue to apply.

Boundaries: attack bonus and complete AC are sourced current totals; attacker
action cost, threat/reach, concealment and critical confirmation are externally
resolved facts. This operation does not generate NPC attacks, resolve separate
melee-touch spell deliveries, apply damage immediately or add a global AC bonus.
The included class contribution is explicit input, not inferred provenance.
No tests, compilation checks or audits were run.

Implementation continuation — Swashbuckler weaponlike-spell critical riders
(unverified):

Initial native single-ray and Eldritch Blast critical deliveries now route
confirmed eligible impacts through shared Weakening Critical and Wounding
Critical ability damage. Swashbuckler 14 deals two Strength damage, and level 19
also deals two Constitution damage. The fixed riders do not multiply with the
spell's critical multiplier, require no class-specific armor/load eligibility,
and retain independent critical-hit and ability-damage immunities. Existing
Constitution/HP handling is reused. Attached recurring damage does not call this
initial-delivery hook, so subsequent Acid Arrow rounds do not repeat the riders.

Whole-spell resistance, interception, negation, misses and incorporeal avoidance
do not receive the rider through this path. A connected energy critical reduced
to zero HP damage by energy immunity/resistance does not itself negate the
separate physical ability-damage rider. Other whole-effect immunity is excluded.
This is the explicit native impact policy; arbitrary external spell deliveries
and unsupported immunity provenance are not inferred as successful criticals.

Sources: Complete Warrior p.12, Weakening Critical and Wounding Critical,
https://trowa.big-metto.net/CORE_-_Complete_Warrior.pdf ; Complete Arcane pp.85–86,
Weaponlike Spells and Critical Hits,
https://manuals.plus/m/4df1346131751b0af50f2a710941fcba0f88653149308b58b32273bc2d8d0078 .
The class rules trigger on critical hits against creatures without a melee-only
restriction; weaponlike damaging spells can score critical hits. Non-damaging
penalty rays still cannot score criticals. Full ranged physical-weapon delivery,
multiple-projectile spells and other spell-delivery hooks remain incomplete.
No tests, compilation checks or audits were run.

Implementation continuation — Swashbuckler held-touch critical riders
(unverified):

The caster's direct held-touch attack now invokes the shared class critical
riders after the corresponding spell defense outcome and before advancing its
contact sequence. The hook binds the actual touch-sequence/recipient outcome,
so a multi-touch spell uses the current contact rather than an unrelated initial
ray outcome. Each separately confirmed eligible touch can trigger the fixed
Strength/Constitution damage once. Willing auto-contact creates no critical.
Misses retain the charge and never reach this hook.

The existing weapon/unarmed critical path remains the sole trigger for physical
weapon criticals carrying a spell: the separate channeling defense call receives
critical=false, preventing a second class rider from the same weapon hit.
Familiar delivery does not inherit the master's Swashbuckler critical features.
The original caster's spell identity/level is not treated as proof that the
familiar possesses the master's extraordinary combat abilities.

Sources: Complete Warrior p.12, Weakening Critical and Wounding Critical,
https://trowa.big-metto.net/CORE_-_Complete_Warrior.pdf ; Complete Arcane pp.85–86,
Weaponlike Spells and Critical Hits,
https://manuals.plus/m/4df1346131751b0af50f2a710941fcba0f88653149308b58b32273bc2d8d0078 .
The prior explicit impact eligibility policy is retained. Full ranged physical
weapons, unsupported damage profiles, external critical events and familiar-owned
class features remain incomplete. No tests, compilation checks or audits were run.

Implementation continuation — optional Weapon Finesse for own spell touches
(unverified):

Direct held-touch delivery now has an explicit optional Dexterity substitution.
It requires an active Weapon Finesse grant (including the native Swashbuckler
level-1 grant), replaces the Strength modifier in the base melee attack total,
and subtracts the actual sourced shield armor-check penalty. The same adjustment
applies to critical confirmation and conditional Lucky rerolls. It does not add
Dexterity to damage or change spell damage. The existing API defaults to ordinary
Strength; English controls allow the choice for each own touch. Familiar delivery
keeps its separate own-feat and own-shield facts.

Sources: Complete Warrior pp.11–12, Swashbuckler Weapon Finesse; Complete Arcane
p.72, Weapon Finesse under Eligible Feats for weaponlike spells,
https://manuals.plus/m/4df1346131751b0af50f2a710941fcba0f88653149308b58b32273bc2d8d0078 ;
SRD Weapon Finesse, https://www.d20srd.org/srd/feats.htm#weaponFinesse .
The shield penalty is an actual sourced input, not inferred inventory state.
Full physical-weapon finesse, exceptional feat loss/suppression provenance and
unsupported custom grants remain incomplete. No tests, compilation checks or
audits were run.

Implementation continuation — Weapon Finesse for physical melee attacks
(unverified):

Native physical melee attacks now support a per-equipment, one-attack Weapon
Finesse choice. A current actual light weapon, unarmed strike, rapier, whip or
spiked chain is required with an active feat or the unconditional Swashbuckler
class grant. The native attack replaces the Strength modifier with Dexterity and
subtracts the sourced actual shield armor-check penalty. Attack confirmation and
Lucky use that same adjusted bonus. Strength-based damage, two-handed/off-hand
damage rules, proficiency and other modifiers remain independent. The matching
choice is consumed even if the attack misses. Full attacks and opportunity
attacks share the physical resolver: only the next matching weapon attack
consumes/uses this declaration, not every attack in a routine. Multiple separately
identified weapons can have pending choices. Clearing a choice restores ordinary
Strength use without spending an action or granting an attack.

English controls show pending weapon identities, actual shield penalties and
source evidence. Eligibility is shared with Insightful Strike's weapon predicate;
its separate Intelligence damage does not replace Strength or follow the finesse
attack choice. Own spell-touch finesse uses the same feat-grant predicate but
keeps its separate per-delivery choice.

Sources: Complete Warrior pp.11–12, Swashbuckler Weapon Finesse and Insightful
Strike, https://trowa.big-metto.net/CORE_-_Complete_Warrior.pdf ; SRD Weapon
Finesse, https://www.d20srd.org/srd/feats.htm#weaponFinesse .
Boundaries: appropriate relative weapon size and current shield penalty require
actual sourced confirmation. Later equipment/shield changes require updating or
clearing the pending choice. Unsupported custom finesse weapons, full automatic
shield inventory inference, generated natural-attack selection, ordinary feat
prerequisite-loss provenance and persistent whole-routine choices remain
incomplete. Existing generic natural-attack higher-ability rules are not inferred
as permission for spell touches. No tests, compilation checks or audits were run.

Implementation continuation — ordered Weapon Finesse choices in attack routines
(unverified):

The next-attack mechanism now also accepts an explicit per-equipment sequence
of up to 32 Strength/Dexterity choices. Full-attack, Flurry, daisho and opportunity
attacks that use the shared physical resolver consume one matching entry per
actual attack, including a miss. Critical confirmation and Lucky reuse that
attack's chosen ability without advancing the sequence again. Choices for other
weapons are not consumed. Each Dexterity entry retains actual sourced weapon
sizing and shield-penalty evidence. Strength entries apply no finesse shield
penalty and preserve ordinary attack ability. Neither mode changes damage.

Recording a single-attack choice replaces an old sequence for that weapon;
clearing it removes both pending forms. English forms display the remaining
ordered choices. These entries do not grant actions, iterative attacks, weapon
drawing or hands. Omitted attacks do not consume entries automatically; clear
unused entries after the intended routine. Source: SRD Weapon Finesse,
https://www.d20srd.org/srd/feats.htm#weaponFinesse , and Complete Warrior pp.11–12,
Swashbuckler's bonus feat. This closes the previous inability to apply explicit
finesse choices to later matching attacks within a native routine. Automatic
expiration at routine boundaries and changing inventory/relative-size inference
remain incomplete; actual context changes require replacing/clearing the choice.
No tests, compilation checks or audits were run.

Implementation continuation — attack-routine finesse sequence lifetime
(unverified):

Mixed Monk Flurry now clears leftover ordered ability choices for weapons in
that completed routine. Samurai daisho completion clears the two bound blades'
sequences, including an omitted hand's unused attacks. Duskblade full-attack
channeling keeps the sequence across permitted partial submissions and clears
the current weapon's leftovers only when its attack sequence closes; an
opportunity submission does not prematurely close it. The actual tracked own
turn end also clears remaining ordered sequences, so they cannot spill into
later turns. An off-turn declaration can be recorded afterwards for an actual
upcoming opportunity sequence. Explicit single-next-attack choices are separate
and are not discarded by these routine cleanup operations.

The cleanup records how many choices were discarded without inventing an attack,
a die roll, resource expenditure or a refund. Failed transactions operate on
local cloned state and do not clear the saved declaration. This supersedes the
prior automatic routine-expiration boundary for these supported endpoints.
Source: SRD Weapon Finesse and full-attack action rules; these lifetimes bind
user choices to actual attack operations, rather than creating a duration for
the feat. Untracked custom routine closure, source equipment changes and
inventory-derived shield penalties still require explicit context updates.
No tests, compilation checks or audits were run.

Implementation continuation — CPsi Divine Mind foundation (unverified):

Added the independent Complete Psionic module to the default ruleset. Divine
Mind now has native base class statistics, skills and weapon/armor/shield
proficiencies. The native importer accepts an explicit psionic class identity
without inventing spell-slot casting. Other modules default to nonpsionic.

Divine Grace at class level 4 now enters positive-Charisma saves through the
shared derived-save contribution and registered-save Charisma delta. Paladin
and Divine Mind grants apply this same-named ability once; Paladin standing
restrictions do not remove the independent Divine Mind grant.

Source: Complete Psionic pp.9–12, Table 1–3 and Divine Grace,
https://dtdnd.neocities.org/books/player/CompletePsionic.pdf .
Mantles, psychic auras, deity/alignment eligibility, Wild Talent, native power
points, power learning, manifestation, full supernatural suppression and
historical acquisitions remain incomplete. Nonexecuting feature rows explicitly
say not implemented. Ardent, Lurk and Erudite remain pending; this foundation
does not establish CPsi-wide coverage. No tests, compilation checks or audits
were run.

Implementation continuation — Divine Mind patron qualification (unverified):

Native patron selection now records the deity identity and alignment, character
alignment, current character level and source. Each alignment axis is compared
independently: neutral is not an opposite; lawful/chaotic and good/evil are. The
selected native deity must permit followers. Another class's deity/domain track
is not rewritten. Missing selection or opposed alignment produces a derived
qualification diagnostic. Ordinary editing preserves the acquisition and rejects
an opposed current alignment rather than silently rewriting patron provenance.
English controls save the complete character.

Source: Complete Psionic p.9, Divine Mind Alignment,
https://dtdnd.neocities.org/books/player/CompletePsionic.pdf .
This closes current-state patron/alignment selection, not mantle eligibility.
Earlier historical patron acquisition, deity conversion, faith-specific ex-class
consequences and source-defined mantles remain incomplete. The recorded current
selection is not proof of a patron at earlier levels. No tests, compilation
checks or audits were run.

Implementation continuation — Divine Mind psionic capacities (unverified):

The existing native psionic calculations now derive Divine Mind manifester
level as class level minus four, use Wisdom for bonus points, and add its native
Wild Talent two-point reserve once within that track. Before level five, no
class or ability-bonus points accrue. The first four Table 1–3 point entries
conflict with the adjacent prose; the implementation explicitly follows the
prose. This is a recorded source policy, not claimed published errata.

Table-based known-power capacity and maximum power level are available as a
separate native function; they do not grant powers. Divine Mind no longer uses
the generic all-listed-powers-as-known projection. Power learning remains
unimplemented, so an empty known-power result is intentional. The shared base
point query also returns zero at actual class level zero.

Sources: Complete Psionic pp.9–10, Table 1–3 and Power Points/Day;
https://dtdnd.neocities.org/books/player/CompletePsionic.pdf ; SRD Wild Talent,
https://www.d20srd.org/srd/psionic/psionicFeats.htm#wildTalent .
These are capacities, not remaining spendable points. Native spending, recovery,
mantles, learned powers, modifiers, shared multiclass pools and explicit prestige
advancement choices remain incomplete. No tests, compilation checks or audits
were run.

Implementation continuation — Divine Mind mantle acquisition (unverified):

The native source mapping now covers Table 1–4's PHB, Expanded Psionics,
Forgotten Realms and Eberron deity assignments. Current native deity names bind
the patron to that mapping; an unrecognized deity is rejected rather than
inferred from Cleric domains. Additional spelling aliases require explicit
source identity handling. The public options query returns the actual assigned
mantles without granting them.

Native selection fills class-level slots 1, 6 and 12 in order, requires actual
class-level entitlement and a sourced patron, rejects duplicate mantles and
preserves recorded choices under ordinary editing. Each record retains patron,
current character level and source. English controls save the entire character.
Source: Complete Psionic pp.10–11, Mantle and Table 1–4,
https://dtdnd.neocities.org/books/player/CompletePsionic.pdf .
This records current acquisitions; it is not earlier-level historical proof.
Granted mantle abilities, power-list access, learned powers, psychic auras,
conversion and retraining remain incomplete. No tests, compilation checks or
audits were run.

Implementation continuation — Divine Mind basic psychic auras (unverified):

Attack, Defense and Perception now have native selection and sourced suppression
state. Simultaneous capacity is one/two/three at class levels 1/10/20. Changes
require a sourced completed hour of meditation, or the native standard/move/swift
action at levels 8/14/18. Tracked actions spend their actual ledger; meditation
checks elapsed seconds and actual uninterrupted-work confirmation rather than
automatically simulating continuity.

Dynamic eligibility uses current radius, plane, allied status, line of effect
and morale immunity. Self Defense enters typed AC stacking; Perception enters
typed initiative/Listen/Spot stacking. Native physical melee attack and weapon
damage use the higher Attack-aura/Inspire-Courage morale bonus. These bonuses
do not grant weaponlike-spell HP damage. English forms record active choices,
change evidence and suppression/restoration.

Source: Complete Psionic p.10, Psychic Aura and basic aura descriptions; p.12,
Change Aura, https://dtdnd.neocities.org/books/player/CompletePsionic.pdf .
Boundaries: mantle-specific auras, recipient NPC attack/AC/skill provenance,
ranged attack morale consumers, all unrelated morale sources, automatic scene
suppression and full meditation-interruption simulation remain incomplete.
Suppression here concerns the aura, not Divine Grace. No tests, compilation
checks or audits were run.

Implementation continuation — native psychic-aura meditation (unverified):

Divine Mind aura changes by meditation now require a native start record, bound
aura choices and a full elapsed hour. A supplied historical timestamp cannot
replace the session. Completion rechecks capacity, patron qualification, current
capability, duration and original choices, then marks the session consumed.
Interrupted, abandoned and completed sessions cannot be reused. Existing active
auras remain unchanged while meditating or abandoning the attempt. English
controls expose start, completion, status and actual sourced abandonment.

The shared native quiet-meditation interruption hooks now also record aura
meditation interruptions from supported actions, spellcasting and damage.
Incapacity/Rage refresh reaches the Divine Mind session even without a Spirit
Shaman meditation. The existing Spirit Shaman return value and its own records
retain their original meaning. Faster aura-changing actions interrupt pending
meditation through their ordinary action handling.

Source: Complete Psionic p.10, Psychic Aura meditation requirement; p.12,
Change Aura, https://dtdnd.neocities.org/books/player/CompletePsionic.pdf .
This supersedes the earlier timestamp-only completion boundary. External
activity, unsupported action paths and total continuity still require actual
source confirmation. No tests, compilation checks or audits were run.

Implementation continuation — allied physical attacks with psychic aura morale
(unverified):

A dedicated allied-weapon attack now replaces explicitly included attack and
defense morale with the highest current applicable aura, native Inspire Courage
and sourced other morale contribution. Natural 1/20 and ordinary attack-vs-AC
comparison resolve contact. A hit enters the native incoming-weapon ledger; a
miss does not. Unique sourced outcomes persist the exact totals and recipient
identity. English controls expose each included/other morale value.

The hit also freezes the damage-morale replacement, including the actual sourced
critical multiplier. Native weapon damage applies that adjustment once before
DR/Shield Ally, using the original hit identity and time rather than later aura
positions. Critical-immune defenders reject a multiplied contribution. Existing
cancellation and already-resolved damage gates prevent repeated application.

Source: Complete Psionic p.10, Attack and Defense psychic auras; SRD typed morale
stacking and weapon critical damage. This closes the dedicated allied physical
attack/damage path, not all external combat. Complete attack/AC/damage totals,
other morale sources, actions, reach, concealment and critical confirmation are
actual sourced facts. NPC attack generation, ally Perception checks and arbitrary
external aura providers remain incomplete. No tests, compilation checks or audits
were run.

Implementation continuation — allied psychic-aura Perception checks (unverified):

A native sourced operation now resolves another registered ally's actual
Initiative, Listen or Spot d20. It subtracts the explicitly included morale
contribution and applies the higher current aura/other morale value. It records
the original modifier, included contribution, actual aura amount, applied amount,
total, optional fixed DC and result under a unique event identity. Aura range,
allied status, plane and suppression are evaluated at the check time.

Initiative accepts no DC and records a total without assigning initiative order.
Listen/Spot can compare an actual fixed DC; natural 1/20 have no automatic skill
success/failure. Ordinary deaf Listen and blind Spot checks record sensory
failure independently of numeric totals. Exceptional nonauditory/nonvisual
perception needs its own operation rather than using this ordinary-sense path.
English forms and persisted outcomes are available.

Source: Complete Psionic p.10, Perception psychic aura; SRD skill checks,
blindness and deafness. Opposed-check ties, encounter ordering, hidden-actor
discovery, distance/scene modifier generation, take-10 and NPC skill-sheet
derivation remain incomplete; current complete modifiers and check circumstances
are actual sourced inputs. No tests, compilation checks or audits were run.

Implementation continuation — Conflict mantle psychic aura (unverified):

Conflict is now an explicit supported aura choice, requiring the actual acquired
Conflict mantle bound to the current patron and available class slot. It shares
ordinary simultaneous capacity, meditation/action changes and aura suppression.
The native aura identity now includes mantle choices while preserving prior
serialized basic-aura values. Invalid over-capacity or duplicated active sets
provide no native bonus.

Conflict gives +2 to critical confirmation, increasing to +5 at Divine Mind 10.
Native physical melee, own held-touch, single-ray and Eldritch Blast confirmation
rolls now apply it; conditional Lucky confirmation rerolls use the same bonus.
Familiar spell-touch confirmation checks its own recipient eligibility as an
ally, not the master's attack eligibility. Initial attack rolls, threat ranges,
critical multipliers and damage do not acquire this bonus. Unlike the three
base morale auras, Conflict's untyped confirmation bonus is not automatically
classified as a morale/mind-affecting effect.

Source: Complete Psionic p.10, Conflict psychic aura,
https://dtdnd.neocities.org/books/player/CompletePsionic.pdf .
External ally confirmation, competing external Conflict providers, unsupported
weapon/spell delivery and other mantle-specific auras remain incomplete. The
existing allied physical attack operation still requires externally confirmed
critical facts and does not apply this bonus a second time. No tests, compilation
checks or audits were run.

Implementation continuation — Time mantle psychic aura (unverified):

The acquired Time mantle now enables its separate aura choice. Native self
initiative gains +2 and Reflex +1 as independent untyped contributions, not
Perception morale. The allied initiative-check operation separately replaces
its explicitly included Time contribution, preserving other mantle-granted
initiative bonuses in the complete modifier. Listen/Spot reject nonzero Time
initiative input. Ordinary aura capacity, switching, range and suppression apply.

Registered Reflex saves require sourced provenance specifying whether their
complete total already includes zero or one from Time. The shared save pipeline
then applies current minus included, including removal after leaving range or
suppression. Missing provenance while Time applies gives an explicit error, not
a second assumed bonus. English controls record the current complete-total
provenance; re-record it whenever those entered totals change.

Source: Complete Psionic p.12, Time psychic aura,
https://dtdnd.neocities.org/books/player/CompletePsionic.pdf .
Time's granted mantle ability is not implemented by this aura. Automatic external
provider stacking, initiative ordering, inventory-derived totals and other
mantle auras remain incomplete. No tests, compilation checks or audits were run.

Implementation continuation — Ex-Divine Mind and atonement (unverified):

A sourced gross ethical violation now records persistent loss of Divine Mind
abilities and advancement. Native auras, mantle/patron actions, derived class
power points/manifester level and Divine Grace respect that loss. Base class
statistics and weapon/armor/shield proficiencies remain. Choices are retained;
meditation is interrupted. Ordinary editor/build transactions preserve standing
records and reject further Divine Mind levels before appropriate atonement.

Actual completed atonement has a separate sourced operation, requiring current
patron alignment compatibility. It restores eligibility without casting a ritual,
refunding resources or completing interrupted work. Existing separate Paladin
eligibility can continue to supply the single same-named Divine Grace bonus.
Registered self saves now have explicit Divine Grace provenance, so loss and
restoration replace the included contribution rather than leaving a stale bonus.
An ex-Divine Mind save without this provenance errors explicitly. English controls
expose violation, completed atonement and included-save contribution.

Source: Complete Psionic p.13, Ex-Divine Minds,
https://dtdnd.neocities.org/books/player/CompletePsionic.pdf .
Automatic ethical judgment, native Atonement casting, historical standing replay,
psionic point spending and effects outside the supported native consumers remain
incomplete. Time mantle's delay-damage ability is still pending. No tests,
compilation checks or audits were run.

Implementation continuation — Time granted initiative and psionic focus
(unverified):

An eligible acquired Time mantle now grants its own +2 native initiative bonus,
independently of selecting the Time aura. Separate native stack identities allow
the explicitly permitted mantle/aura initiative combination. Fallen Divine Mind
standing and patron-bound acquisition eligibility continue to gate the grant.

A single actual shared power-point reserve can now be reconciled from sourced
remaining points, bounded by supported native capacities. This does not create
points, recover them or manifest a power. Native focus acquisition requires a
positive reserve, no current focus, an actual provoking full-round meditation
and DC 20 Concentration. Success/failure spend the action, not power points.
Attempts and actual source are retained. Zero reserve, unconsciousness, sleep
and recognized meditative trance clear focus through the native refresh hook.
Changed class/ability capacity requires reserve reconciliation before acquisition.
English controls expose actual reserve and focus acquisition.

Sources: Complete Psionic p.71, Time Mantle; SRD psionic Concentration,
https://www.d20srd.org/srd/psionic/skills/concentration.htm .
Automatic point expenditure/recovery, external bonus capacities, all focus-loss
transitions, focus expenditure consumers and Time's delayed-damage activation
remain incomplete. Opportunity attacks and distraction resolution are actual
source facts, not invented by focus acquisition. No tests, compilation checks
or audits were run.

Implementation continuation — Time mantle direct weapon damage delay
(unverified):

The granted Time ability now has an initial native path for a current direct
weapon hit against living self. It requires actual unsuppressed eligibility,
focus, a tracked immediate action and the unused daily use. Activation spends
focus/action/use once and binds the actual hit identity. Original defenses and
final damage resolve in that same encounter second, freezing the amount, original
Fortitude and massive-damage die without applying HP loss or injury events yet.
After six seconds a separate operation applies the captured damage once through
native HP/injury/death handling, without rerunning DR, resistance or immunity.
An already delayed debt survives subsequent loss of mantle eligibility.

The supported initial impact requires zero temporary HP. Newly acquired temporary
HP are preserved but do not retroactively absorb the frozen impact. Shield Ally
splitting and nonliving/body-converted HP regimes require dedicated integration.
English controls expose activation, captured amount, deadline and settlement.

Source: Complete Psionic p.71, Time Mantle granted ability,
https://dtdnd.neocities.org/books/player/CompletePsionic.pdf .
Boundaries: spell/effect damage, initial temporary HP, multi-packet attacks,
complete original-context snapshots for later reactive healing/massive-damage
interactions, changed body/death reconciliation and automatic deadline settlement
remain incomplete. Unsupported conversions cannot silently erase the debt.
This is partial native execution, not completion of the whole granted ability.
No tests, compilation checks or audits were run.

Implementation continuation — Time delayed-damage deadline enforcement
(unverified):

The primary encounter clock now rejects advancement while a Time-bound hit
still lacks its final damage and rejects jumping past an unsettled deadline.
Advancing exactly to the due second settles captured damage through the native
HP pipeline in the same outer transaction. Native action-cost/availability gates
also reject an already due debt, covering clocks changed by other supported
paths until explicit settlement. Settlement marks the local record before
reactive damage handling so legitimate reactions are not blocked by the debt
being settled; an error still discards the whole local transaction.

Cancelled or originally immune/ignored bound weapon hits now close their
zero-damage delay record rather than leaving an unresolved clock blocker. Delayed
native injury events retain the original weapon-hit identity and impact time in
their source evidence. Focus loss from the resulting unconsciousness is refreshed.
No second action, daily use, focus cost or outer revision is charged by automatic
settlement.

Source: Complete Psionic p.71, Time Mantle's one-round delayed onset. This closes
the primary-clock automatic settlement boundary; arbitrary external time edits,
all damage-triggered reaction timelines, changed body/death reconciliation and
other previously listed unsupported damage forms remain incomplete. No tests,
compilation checks or audits were run.

Implementation continuation — frozen original massive-damage save (unverified):

Time-bound native weapon damage now freezes the original-context DC 15
massive-damage save result when capturing damage of 50 or more, in addition to
the original die and Fortitude total. Delayed settlement supplies this result to
a dedicated native HP entry point. Later ability changes or reactive Heal do
not recalculate the original save; ordinary damage retains its existing current
save/Heal behavior. The delayed HP/death transition still occurs only at onset.
Legacy delayed massive-damage records without the captured outcome explicitly
require sourced reconciliation rather than silently using current defenses.

Source: Complete Psionic p.71, Time Mantle's original-impact damage context;
SRD massive-damage rules. This closes original-save recomputation for the
supported weapon path. Other delayed reaction contexts, legacy reconciliation,
changed body/death and unsupported damage forms remain incomplete. No tests,
compilation checks or audits were run.

Implementation continuation — weapon DR-bypass psychic auras (unverified):

Acquired Good, Evil and Magic mantles now enable their corresponding aura
choices. Native physical attacks use Magic's DR-bypass trait for an eligible
emitter; registered incoming weapon hits freeze applicable recipient aura traits
at contact, including the allied attack path. Later position/suppression changes
do not remove those already captured hit traits. Existing composite DR checks
then use them normally. No weapon enhancement, attack/damage bonus, permanent
item property or wielder alignment is granted.

The printed Good/Evil descriptions name affected allies' weapons, while Magic
explicitly includes the emitter. The native policy therefore grants Good/Evil
traits to separate allied recipients and Magic to emitter/allies. This literal
recipient distinction is explicit rather than an inferred self grant. Law's
printed aura is a source-dependent saving-throw resistance bonus; it has not
been replaced by a weapon-alignment effect. English aura controls expose the
new supported choices.

Source: Complete Psionic p.12, Evil, Good, Law and Magic aura descriptions,
https://dtdnd.neocities.org/books/player/CompletePsionic.pdf .
Law saves, alternate readings of emitter eligibility, external providers and
unsupported physical/spell delivery remain incomplete. No tests, compilation
checks or audits were run.

Implementation continuation — Law and Chaos conditional aura saves (unverified):

Acquired Law and Chaos mantles now enable their aura choices. Law applies
against nonlawful creature sources; Chaos against nonchaotic sources, using
actual creature alignment rather than spell descriptors. The resistance value
is +2 plus one per six class levels. Source alignment is a separate sourced
registered-actor fact; self uses the actual character alignment.

The native spell-defense save pipeline now compares the aura's additional
resistance contribution with familiar augmentation and spirit blessing, taking
the highest increase. Included Fortitude/Reflex/Will resistance components are
bound to exact current registered save totals, which must exclude conditional
aura bonuses. Missing source alignment or stale/missing provenance gives an
explicit error instead of guessing or stacking resistance. English controls
expose aura choices, creature alignment and included resistance components.

Source: Complete Psionic pp.10,12, Chaos and Law psychic aura descriptions,
https://dtdnd.neocities.org/books/player/CompletePsionic.pdf .
Nonspell attack/effect save consumers, source alignment at earlier casting times,
automatic alignment changes, all external resistance provenance and other mantle
abilities remain incomplete. No global source-free save bonus is granted. No
tests, compilation checks or audits were run.

Implementation continuation — Guardian psychic aura DR (unverified):

An acquired Guardian mantle now enables its aura. Eligible separate allies
receive DR 1/–, increasing by one per five Divine Mind levels, only while the
emitter has actual native psionic focus. The focus predicate checks its marker,
positive actual reserve, consciousness, sleep and recognized meditative trance
without relying on a stale marker awaiting refresh. Losing focus immediately
removes the derived DR; the aura choice itself remains recorded.

Native encounter physical reductions now include Guardian as an independent
nonbypassable reduction. Existing highest-applicable-DR handling preserves
other reductions rather than summing Guardian with them. Incoming physical
damage and other consumers of that shared reduction query receive it. No
energy resistance, global save bonus or permanent creature DR is granted.
Recipient range, alliance, plane, patron qualification, class standing and aura
suppression use existing native eligibility. The emitter is excluded under the
printed allies-only wording. English aura controls expose the choice.

Source: Complete Psionic p.12, Guardian psychic aura,
https://dtdnd.neocities.org/books/player/CompletePsionic.pdf .
External focus sources, automatic external-provider resolution, historical
impact-time DR capture and alternate emitter-eligibility interpretations remain
incomplete. No tests, compilation checks or audits were run.

Implementation continuation — Knowledge psychic aura self skills (unverified):

The acquired Knowledge mantle now enables its aura choice. Eligible self gains
+1 on Knowledge checks, increasing by one per six Divine Mind levels. Native
Knowledge-tagged skills and named Knowledge subskills receive an untyped
contribution under a stable source key. Derived skill totals and ordinary
trained native checks use that contribution without adding ranks, class-skill
status or automatic lore discoveries. Existing Rage, training and take-10 rules
remain in force. Aura switching, range, class standing and suppression use the
shared native eligibility. English controls expose the choice.

Source: Complete Psionic p.12, Knowledge psychic aura,
https://dtdnd.neocities.org/books/player/CompletePsionic.pdf .
Allied Knowledge-check resolution, the generic common-knowledge untrained DC 10
exception, external providers and Knowledge mantle's separate granted ability
remain incomplete. This does not claim class-wide or skill-system completion.
No tests, compilation checks or audits were run.

Implementation continuation — Knowledge aura questions and common lore
(unverified):

A sourced native question resolver now handles self and registered allied
Knowledge checks. Self uses actual native ranks/totals; allies use confirmed
ranks and complete modifiers, replacing the explicitly included aura contribution
with current eligibility. Untrained creatures cannot attempt DC above 10 even
with a large modifier or aura. The shared self-check calculation permits the
common-lore exception only when invoked with a confirmed Knowledge DC at most
10; other trained-only checks retain their original gate.

Results retain the actual question, field, actor, ranks, die, DC, aura, total and
source. Stable question/actor/field identities prohibit repeating the same lore
check; natural 1/20 do not automatically decide the outcome. English controls
display completed results without inventing narrative lore discoveries.

Sources: Complete Psionic p.12, Knowledge aura; SRD Knowledge,
https://www.d20srd.org/srd/skills/knowledge.htm .
Semantic detection of renamed questions, new-learning reconciliation, automatic
NPC skill derivation and monster-information content remain incomplete. The
existing source-confirmation boundary applies to external ranks/modifiers. No
tests, compilation checks or audits were run.

Implementation continuation — Deception psychic aura feint (unverified):

Acquired Deception now enables its aura and the native +2 Bluff bonus only
while feinting. Existing Surprise Feint checks receive the bonus; a separate
ordinary Deception-feint operation permits the emitter to expend actual native
focus and use a move action. Improved Feint independently permits move-action
use without focus. The native operation spends its action on either success or
failure, compares Bluff with actual Sense Motive plus BAB, handles opposed ties
and binds success to the existing next-melee Dexterity-denial record.

Nonintelligent targets are excluded. Animal-Intelligence targets use -8 instead
of incorrectly adding both animal and nonhumanoid penalties; other nonhumanoids
use -4. The same correction applies to the existing Surprise Feint branch.
No general Bluff bonus, swift action, free attack or permanent feat is granted.
English aura and feint controls are available.

Sources: Complete Psionic p.12, Deception aura; SRD Bluff/Feint,
https://www.d20srd.org/srd/skills/bluff.htm .
Allied feint delivery, other class action accelerations, exact initiative-based
feint expiration and external modifier reconciliation remain incomplete. No
tests, compilation checks or audits were run.

Implementation continuation — feint turn deadlines and consumption (unverified):

New native feints now retain source-specific timing metadata. With actual own
turn tracking, eligibility lasts through the end of the next own turn instead
of expiring solely after six encounter seconds. The primary clock preserves
tracked records until that turn boundary; end-turn cleanup removes unused ones.
Untracked encounters retain the explicit six-second fallback.

The next corresponding native physical melee or unwilling direct touch attack
consumes the feint even on a miss. Ordinary Deception feints are melee-only, so
merely casting/storing a spell does not consume them. Surprise Feint retains its
existing spell-eligible semantics; old records without timing metadata keep the
legacy spell behavior. Actor/range cleanup also removes orphan timing metadata.
No attack, turn, spell or extra retry is created by this bookkeeping.

Sources: SRD Bluff/Feint, on-or-before-next-turn requirement; Complete Psionic
p.12, Deception aura. This closes the tracked-turn expiry and native next-melee
consumption boundaries. Delayed/extra-turn scheduling, all external attack
consumers and complete Dexterity-denial provenance remain incomplete. No tests,
compilation checks or audits were run.

Implementation continuation — native feint Dexterity/dodge AC denial (unverified):

Native physical melee and unwilling direct touch delivery now remove a feinted
target's positive current Dexterity AC contribution while retaining negative
modifiers. A source-bound record states the dodge bonus already included in the
registered normal/touch totals; native feint delivery removes that component too.
Changed entered AC invalidates this provenance. Separately derived temporary
dodge effects retain their own attack-specific handling.

Already applied invisibility denial is not applied again. Stun, blindness and
helplessness already removing positive Dexterity prevent a second Dexterity
subtraction by feint. Uncanny Dodge does not independently cancel an actual
feint. The existing Rogue/Spellthief Sneak Attack and Sudden Strike checks read
the original feint context before its next-attack record is consumed; their
precision immunity, concealment and reachable-vitals conditions remain separate.
English provenance controls are available to all characters, not only Divine
Minds using Deception.

Sources: SRD Bluff/Feint and AC dodge/Dexterity rules; Complete Psionic p.12,
Deception aura. Full external attack AC provenance, unrecognized dodge sources,
all preadjusted condition totals and unsupported delivery remain incomplete.
Missing/stale components require actual source reconciliation, not an invented
bonus. No tests, compilation checks or audits were run.

Implementation continuation — Pain and Suffering weapon damage aura
(unverified):

The acquired mantle now enables its aura. Native self physical attacks add one
weapon-damage point when the actual target is already below maximum HP before
that hit. This is ordinary flat damage before critical multiplication and DR.
A foe at full HP does not qualify merely because the same hit will wound it;
later attacks use their own current pre-hit state. Temporary HP do not repair
missing normal HP.

The allied weapon resolver also freezes the bonus at contact. It subtracts
explicitly included Pain damage before adding current eligibility, alongside
the existing morale replacement, then applies the actual sourced critical
multiplier. Later damage uses that frozen adjustment once. English aura and
included-damage controls are available.

Source: Complete Psionic p.12, Pain and Suffering aura,
https://dtdnd.neocities.org/books/player/CompletePsionic.pdf .
The native wounded policy uses actual current HP below maximum; nonlethal-only
wounds and unusual definitions require separate source adjudication. Unknown
HP is an explicit error. Weaponlike spell damage, external aura providers and
unsupported deliveries remain incomplete. No tests, compilation checks or audits
were run.

Implementation continuation — Physical Power psychic aura (unverified):

Acquired Physical Power now enables its aura. Native self grapple totals gain
+1 plus one per five Divine Mind levels; ordinary Strength skills and unrelated
Strength checks receive no global bonus. A sourced opposed-check operation
handles self/allies' actual grapple or opposed Strength checks, replacing an
explicitly included aura contribution rather than adding it twice.

Opposed totals resolve normally without natural-1/20 automatic results. Grapple
ties compare actual complete grapple modifiers; opposed Strength ties compare
actual Strength scores. Equal tie-breakers require both dice to be rerolled.
Unique persisted outcomes retain complete request provenance, aura, totals and
result. English aura and opposed-check controls are available.

Source: Complete Psionic p.12, Physical Power aura; SRD opposed ability and
grapple checks. The operation resolves a check, not physical movement, weapon
transfer, grappling state or an action grant. Those prerequisites and outcomes,
external modifier generation and alternative special-maneuver tie rules remain
separate incomplete integrations. No tests, compilation checks or audits were run.

Implementation continuation — Freedom psychic aura (unverified):

Acquired Freedom now enables its aura. Native self Escape Artist totals receive
its untyped +2, increasing by one per four class levels to +7 at level 20.
The shared opposed-check operation separately applies Freedom only to grapple
checks explicitly resisting or escaping a grapple. Initiating a grapple or an
unrelated opposed Strength check receives no Freedom contribution. Included
Freedom and Physical Power amounts are tracked independently so compatible
untyped grants combine without being counted twice. Persisted outcomes retain
the conditional Freedom amount; existing records default it to zero.

Source: Complete Psionic p.12, Freedom aura. English aura/purpose/provenance
controls are available. The conditional bonus does not grant an escape action,
release a grapple, generate NPC skill totals or replace physical prerequisites.
Allied Escape Artist delivery and complete grapple-state transitions remain
incomplete. No tests, compilation checks or audits were run.

Implementation continuation — Life and Mental Power conditional aura saves
(unverified):

Acquired Life and Mental Power mantles now enable their corresponding auras.
Life gives separate allies +2 against native Death-described effects, increasing
by one per five levels to +5. Mental Power gives emitter/allies +2 against
native Mind-Affecting effects, increasing by one per six levels. Enchantment
classification also establishes mind-affecting eligibility. The printed
"Mental Tower" heading is associated with the table's Mental Power mantle;
this naming association is explicit, not a new mantle grant.

Native spell/SLA defense saves add these conditional untyped contributions only
for eligible descriptors, distinct from Law/Chaos resistance and morale. No-save
effects receive no bonus. Ordinary aura capacity, range, suppression and class
standing apply. English controls expose both choices. Complete registered save
totals must exclude these conditional additions, consistent with the existing
class-specific spell-save pipeline.

Source: Complete Psionic p.12, Life and Mental Power psychic aura descriptions,
https://dtdnd.neocities.org/books/player/CompletePsionic.pdf .
Nonspell abilities, missing/exceptional effect descriptors, all externally
preincluded conditional totals and other mantle abilities remain incomplete.
No tests, compilation checks or audits were run.

Implementation continuation — Communication psychic aura mindlink (unverified):

Acquired Communication now enables its aura. Native membership checks use
current willing ally status, same-plane/range/line-of-effect eligibility, actual
Intelligence at least 3 for another creature and mind-affecting immunity.
Leaving the aura removes eligibility; reentering restores it automatically
without preserving Mindlink's ordinary unlimited-distance continuation.

A unique sourced in-game exchange can be recorded between current participants.
Both must be conscious and capable; a shared language is unnecessary. This
creates no thought-reading, coercion, new creature discovery, power-point cost,
standalone power manifestation or real-world message dispatch. English controls
retain the fictional message, actors, encounter second and source.

Sources: Complete Psionic p.10, Communication aura; SRD Mindlink,
https://www.d20srd.org/srd/psionic/powers/mindlink.htm .
External link providers, exceptional immunity interactions, automatic dialogue
and unsupported sensory/communication restrictions remain incomplete. No tests,
compilation checks or audits were run.

Implementation continuation — Death psychic aura observation (unverified):

Acquired Death now enables its aura. A current self/allied beneficiary can
record an observation of an actually registered creature inside the emitter's
current area. Target allegiance is independent of observer eligibility. Native
body/death/HP facts distinguish dead/destroyed, undead, construct, wounded living
at most 3 HP and living at least 4 HP. The result does not alter HP or copy a
feigned-death condition as actual death. English controls retain observer, target,
encounter second, classification and actual source.

Source: Complete Psionic p.12, Death aura; SRD Deathwatch,
https://www.d20srd.org/srd/spells/deathwatch.htm .
The text's "alive and wounded" qualifier leaves a full-health creature with
maximum HP at most 3 outside its explicit categories; that case reports the
actual facts and unresolved qualifier rather than inventing a classification.
Living constructs, exceptional sensory concealment, source effects that alter
underlying rather than apparent death, and unregistered creature discovery
remain incomplete. No tests, compilation checks or audits were run.

Implementation continuation — The Planes psychic aura (unverified):

The acquired mantle now enables its aura. Native spell/SLA resistance checks
add +2 caster-level penetration when the actual caster is an eligible recipient
and the target is an outsider. Extraplanar subtype alone does not qualify for
this penetration bonus. Existing casting-wide SR caching prevents repeating a
resolved check after changing the aura.

A separate emitter-only scan records the actual current grid location of a
registered outsider or extraplanar creature inside the same-plane aura area.
The result is time-bound: it grants neither sight, concealment negation nor an
attack. Unknown subtype evidence for a nonoutsider requires reconciliation.
English controls expose aura selection and recorded location results.

Source: Complete Psionic p.12, The Planes aura,
https://dtdnd.neocities.org/books/player/CompletePsionic.pdf .
Native power-resistance manifestation checks, historical transformation/type
provenance, unregistered creature discovery, automatic observer targeting and
exceptional barriers remain incomplete. No tests, compilation checks or audits
were run.

Implementation continuation — Justice psychic aura attack qualification
(unverified):

Acquired Justice now enables its aura. Supported native attack-event recording
retains attacker, target, encounter time and whether the target was self/an ally
at that event. A current foe qualifies only after an actual recorded attack on
that side; hostile allegiance alone grants nothing. Misses still count as attacks.
Native self physical melee, held-touch, single-ray and Eldritch Blast attack
bonuses now receive +1 plus one per six Divine Mind levels against such a foe.
Confirmation uses the same attack bonus. No damage or general initiative bonus
is granted. English aura controls expose the choice.

Source: Complete Psionic p.12, Justice aura. The native implementation uses
recorded current-encounter hostility history and clears it at the explicit
encounter-end operation; the source does not establish an indefinite historical
lookback. External attack events must be recorded through the existing actual
attack-event operation, not invented from HP loss. Allied attack consumers,
identity reuse/conversion and broader source adjudication remain incomplete.
No tests, compilation checks or audits were run.

Implementation continuation — allied Justice attack integration (unverified):

The native allied physical-weapon attack now replaces an explicitly included
Justice contribution with the current qualified aura value. The outcome retains
the actual Justice amount independently of morale and Pain damage. Losing aura
eligibility or attacking a foe without a recorded qualifying attack removes an
old included Justice amount rather than leaving it in the entered total.
Existing actual attack-event history and target identity determine qualification.
The adjustment affects the attack roll only; it grants no weapon damage or
extra attack. English controls expose the included contribution.

Source: Complete Psionic p.12, Justice aura. This closes the dedicated allied
physical-attack consumer boundary. External confirmation remains source-resolved,
and same-named external aura providers, broader historical lookback and actor
identity conversion remain incomplete. No tests, compilation checks or audits
were run.

Implementation continuation — Freedom and allied Escape Artist grapple checks
(unverified):

The native sourced opposed-check operation now explicitly supports Escape Artist
against an actual grapple. That mode uses Freedom but never Physical Power,
which applies to opposed Strength/grapple checks rather than skill checks.
Escape Artist and grapple modes are mutually exclusive; the operation requires
the actual escape context. Included Physical Power is removed from an entered
Escape Artist modifier, and the included Freedom amount is independently
replaced by current eligibility. Opposed totals use check-modifier tie-breakers.

Self/allied actual complete skill modifiers and the opponent's actual grapple
modifier remain sourced inputs. Persisted outcomes and English controls identify
the selected check type and both aura contributions. The result does not itself
release a grapple, move actors, spend the full-round escape action or suppress
other physical restrictions; those prerequisites/consequences remain separate.
Source: Complete Psionic p.12, Freedom aura; SRD Escape Artist and opposed
checks. Other Escape Artist tasks, automatic NPC skill derivation and complete
grapple state transitions remain incomplete. No tests, compilation checks or
audits were run.

Unverified implementation continuation — Escape Artist pin escape:
The opposed physical-check request now has an opt-in native pin-escape mode.
It requires self, an open tracked own turn, actual Escape Artist versus grapple
modifiers, and a current pin explicitly sourced to the registered conscious
opponent actor ID on the same plane. A standard action is consumed on success
or failure. Success converts only that opponent's active pin conditions into
indefinite grapple conditions; a pin's shorter duration does not become a free
escape deadline. Other opponents' conditions and positions remain unchanged.
The default operation remains check-only for resistance and other physical
checks. Escape Artist also rejects an included Physical Power bonus, since that
aura does not apply to the skill. English controls expose the opt-in mode.
Source: SRD Escape Artist, Grappler and Action sections:
https://www.d20srd.org/srd/skills/escapeArtist.htm
Boundaries: full grapple escape against multiple opponents, attack-substitution
grapple checks, destination movement, NPC action ledgers, pin-source migration
from free-text labels, and automatic complete skill-modifier derivation remain
incomplete. Exact ties still require rerolled opposed dice before this atomic
operation can commit; there is no persisted pending-reroll action state.
No tests, compilation checks or audits were run.

Unverified implementation continuation — native Escape Artist totals and pin expiry:
Native self pin escape now uses skill_check_total with an actual d20 and
threatened context, rather than trusting the submitted own skill modifier.
This derives ranks, supported ability/equipment/effect modifiers, armor check
penalty, and the current Freedom aura once. Caller modifier and included-Freedom
fields remain provenance inputs but do not change this mode's calculated total;
the opponent's grapple modifier remains externally sourced. The same calculated
modifier breaks opposed-check ties. Ordinary check-only mode retains its explicit
included-bonus replacement contract. English controls explain the distinction.
The class-ability clock now converts an expired non-radius pin sourced directly
to a registered conscious creature into an indefinite grapple condition, instead
of treating expiration as escape. Other condition sources are preserved. Dead
sources/targets, unconscious sources, free-text labels and radius-based effects
are not interpreted as a continuing mundane hold by this conversion. This does
not establish a complete bidirectional grapple graph, source migration, pinning
renewal, full multi-opponent escape, or every alternate clock path. Incorporeal
release remains handled by the existing form consumers.
Sources: SRD Escape Artist (Grappler, Action); SRD Special Attacks (If You're
Pinned by an Opponent; Escape from Grapple):
https://www.d20srd.org/srd/skills/escapeArtist.htm
https://www.d20srd.org/srd/combat/specialAttacks.htm
No tests, compilation checks or audits were run.

Unverified implementation continuation — Escape Artist versus all grapplers:
A separate native request/outcome and persisted grapple_escapes ledger now
resolve self's attempt to escape an entire creature-sourced grapple. The
operation requires an actual tracked own turn and a complete unique roster
matching every active self grapple relation, including reverse relations.
Unknown/free-text and radius-based sources are rejected for migration rather
than silently omitted. Every holding opponent supplies a sourced actual grapple
d20 and complete modifier. Explicitly nonholding opponents supply neither.
Self uses one native Escape Artist total, including current supported modifiers
and Freedom once. Escape must beat every holding opponent; ordinary opposed
modifier tie-breaking applies without automatic natural-1/20 results.
A standard action is consumed on success and failure. On success, only the
roster-bound self relations are removed, their exact condition records are
archived, and self moves into a confirmed clear adjacent space. Same-plane
registered-creature footprint overlap is rejected. Other opponents' mutual
grapples remain intact. Existing aura/feint refresh runs after the move. No
additional move action is spent. Active pins on self must first be broken;
self cannot attempt this while pinning another creature. English ordinary
forms provide sixteen grappler rows and show persisted results. The engine
accepts up to sixty-four entries as an input bound, not a rules capacity.
Source: SRD Special Attacks, Escape from Grapple, Multiple Grapplers,
If You're Pinning an Opponent; SRD Escape Artist, Action:
https://www.d20srd.org/srd/combat/specialAttacks.htm
https://www.d20srd.org/srd/skills/escapeArtist.htm
Boundaries: this does not implement grapple initiation, size-based participant
capacity, an attack-substitution grapple escape, automatic opponent modifier
derivation, actor/source migration, terrain generation or automatic reactions.
The adjacent-space policy accepts adjacency to at least one former opponent;
creature footprints and actual terrain must support the supplied source facts.
Exact ties require actual rerolled dice before atomic commitment; pending
reroll actions and per-opponent reroll provenance remain incomplete. Failed
attempts preserve position and conditions. Legacy or alternate movement and
clock consumers still need integration. No tests, compilation checks or audits
were run.

Unverified implementation continuation — multi-grappler opposed tie chains:
Each holding opponent can now retain an ordered sequence of actual paired
self/opponent d20 rerolls. The native escape resolver consumes a pair only
when both current totals and modifiers are tied, repeats only while that exact
tie persists, and rejects invalid dice, missing pairs, or surplus pairs after
a result is settled. A reroll against one opponent does not rewrite the
original comparison against another opponent. Final own totals are retained
per opponent alongside opposing totals and the complete original dice chains.
The initial common Escape Artist total remains separately recorded. Older
outcomes default the new map to empty and display their original total.
The ordinary English form accepts ordered self/opponent pairs and displays
the saved pairs and final comparisons. One standard action is spent for the
completed attempt, regardless of how many genuine tie-breaks were required.
The one-hundred-pair limit is a bounded input limit, not a game rule.
Source: SRD opposed grapple tie-breaking and Escape from Grapple:
https://www.d20srd.org/srd/combat/specialAttacks.htm
This supersedes the preceding multi-grappler note's missing reroll-provenance
boundary. The operation remains atomic: incomplete submissions do not reserve
an action or freeze a pending attempt. Independent single-pin escape still
requires separately supplied resolved dice and has not gained this tie-chain
model. Complete initiative-time pending resolution and changing circumstances
between dice remain incomplete. No tests, compilation checks or audits were run.

Unverified implementation continuation — Divine Mind Energy aura:
Energy is now a separately acquired-mantle-gated native aura choice, sharing
the existing aura count, radius, standing, suppression and activation rules.
Its activation stores a cold/electricity/fire selection and explicit choice
source. Selection is allowed once at the activation second, costs no additional
action, and cannot be used to change an existing selection. A later legal
aura activation resets that activation's selection. Missing or invalid energy
choices block eligible weapon damage instead of inventing a default. English
forms expose the aura and selection and display the persisted choice/source.
The native self physical weapon hit path now adds 1 + floor(class level/5)
energy damage, capped by the supported level-20 progression. The extra packet
is not critically multiplied and bypasses physical DR, but separately uses
the target's actual energy resistance/immunity. For lethal weapon hits, its
after-defense damage combines with physical damage before the single HP and
massive-damage/concentration resolution. Misses receive no extra damage, and
natural/unarmed attacks do not infer a wielded weapon. Poison coating delivery
continues to use the physical packet's own result.
Source: Complete Psionic printed p.12, Energy aura:
https://dtdnd.neocities.org/books/player/CompletePsionic.pdf
Boundaries: allied/incoming weapon paths do not yet carry or freeze this packet;
mixed nonlethal physical/lethal energy events explicitly require further
integration. Other weapon-energy sources of the same type still need per-hit
packet aggregation before resistance. Energy on projectiles, weaponlike spells,
and special incorporeal contact cases requires dedicated source/attack handling.
The selector is a same-second completion of aura activation rather than a
new action; a fully atomic combined activation/energy request remains pending.
No tests, compilation checks or audits were run.

Unverified implementation continuation — allied Energy aura hit packets:
The allied weapon attack request now explicitly distinguishes a wielded weapon
from natural/unarmed attacks. Successful eligible hits freeze the current Energy
aura type and amount in the original attack outcome. Misses store no packet.
Older outcomes default to no packet; later aura activation cannot retroactively
add one. Ordinary English forms record wielded-weapon eligibility and display
the frozen packet. Later physical dice/flat inputs must exclude aura energy.
The bound incoming damage operation validates original attack identity/time,
resolves physical DR and energy defenses independently, then adds after-defense
energy before the shared Defensive Roll, HP, massive-damage and Time-mantle
delay paths. Critical multiplication does not apply to the extra packet.
Cancellation and previously resolved-hit handling retain the original operation's
consume-once boundaries. Shield Ally plus Energy explicitly requires separate
packet splitting rather than silently dropping or physically reducing energy.
Source: Complete Psionic printed p.12, Energy aura:
https://dtdnd.neocities.org/books/player/CompletePsionic.pdf
Boundaries: ordinary incoming hits not created through this allied resolver do
not yet freeze Energy. Shield Ally splitting, mixed nonlethal packets, same-type
energy aggregation with other weapon enchantments and impact-time defense
snapshots remain incomplete. This extends, rather than completes, the earlier
Energy implementation. No tests, compilation checks or audits were run.

Unverified implementation continuation — atomic Energy aura activation:
The ordinary aura-change form now submits Energy's cold/electricity/fire
selection together with actual aura activation or meditation completion. The
engine validates that Energy requires exactly one permitted type and other
aura sets require none, then commits the selected aura set, energy and source
in one result/revision using the existing action/session expenditure. Starting
meditation still does not activate the planned aura or change the old energy.
The older same-second selector remains available for legacy unconfigured
activations; configured activations cannot change type through that selector.
Source: Complete Psionic printed p.12, Energy, which selects the type on
activation: https://dtdnd.neocities.org/books/player/CompletePsionic.pdf
Shield Ally mixed-packet handling remains unresolved: PHB II p.28 specifies
physical attack eligibility but does not explicitly resolve energy packet
allocation, rounding and transferred-energy defense order. Existing DR-order
choices alone are not evidence for a unique energy allocation rule. The native
resolver therefore retains its explicit unsupported-combination error instead
of inventing a canonical interpretation. This does not block other class work.
No tests, compilation checks or audits were run.

Unverified implementation continuation — Creation and Natural World healing auras:
Two independent native aura choices now require their corresponding acquired
mantles. Their area eligibility intentionally includes enemies as well as
allies: Creation names all constructs; Natural World names all animals, plants
and fey. Existing radius, line-of-effect, plane, standing, suppression and aura
capacity checks still apply. This exception does not broaden other ally auras.
A sourced continuous-exposure operation resolves one HP per full 3600/600/60/6
seconds at class levels 1/5/10/17. It requires the interval to lie within the
current aura activation and rejects overlapping previously settled intervals
for that recipient/aura. HP is capped at the current maximum; elapsed intervals
are consumed even if some HP would exceed the cap, and incomplete trailing time
is not consumed. The persisted ledger retains recipient, aura, start/end,
interval, points and source. English forms expose choices and interval history.
Source: Complete Psionic printed p.12, Creation and Natural World:
https://dtdnd.neocities.org/books/player/CompletePsionic.pdf
Boundaries: this is sourced elapsed healing, not automatic movement/exposure
tracking. It requires no intervening injury/healing/eligibility changes that
would need earlier event ordering. Living-construct healing modifiers are
explicitly unsupported. It does not revive destroyed/dead creatures, clear
conditions, restore ability damage, or automatically heal nonlethal damage.
Historical level changes, multiple overlapping emitters and other clock paths
still need integration. No tests, compilation checks or audits were run.

Unverified implementation continuation — Repose aura fatigue suppression:
Repose is now an acquired-mantle-gated native aura selection. A draft-aware
effective-fatigue helper requires actual native psionic focus and current aura
eligibility; it preserves all underlying fatigue/exhaustion records. It ignores
fatigue penalties while eligible and treats an allied recipient's exhaustion
as fatigue, without then suppressing that downgraded fatigue a second time.
The printed exhaustion sentence names an ally, so emitter exhaustion is not
automatically downgraded by this implementation. This literal source boundary
is not presented as errata. Losing focus, range, standing, or active aura
restores effects through current eligibility rather than reconstructing deleted
conditions. Native self derived ability scores, encounter stat calculation,
displayed fatigue state, Rage eligibility, charge and confusion-run restrictions
now consult the effective severity. Raw fatigue remains available for true
condition removal, natural recovery and worsening fatigue sources.
Source: Complete Psionic printed p.12, Repose:
https://dtdnd.neocities.org/books/player/CompletePsionic.pdf
Boundaries: state-only NPC score consumers, other movement paths and complete
allied exhaustion timing still need integration. The helper's allied exhaustion
downgrade reflects current area eligibility, not a historical proof that its
onset happened inside the aura. Suppression does not remove the condition,
change recovery time, grant immunity to a new source, or restore psionic focus.
The older state-only modified_score API preserves raw-condition behavior until
its consumers have a draft-aware context. No tests, compilation checks or
audits were run.

Unverified implementation continuation — Repose movement and familiar scores:
The native self movement snapshot now applies exhaustion's half-speed penalty
to derived movement modes using effective fatigue severity. This occurs after
armor/load and granted movement calculation; blinded half-speed remains an
independent condition. A draft-aware registered-creature ability-score path
now shares the native base/enhancement/damage/drain calculation before applying
effective fatigue, rather than trying to refund penalties after a zero floor.
Familiar own ability modifiers and attack Strength/Dexterity consumers now use
this path, so a familiar eligible for Repose uses its current suppressed fatigue
effects without removing the original condition. State-only callers retain
their former raw behavior pending integration.
Sources: Complete Psionic p.12, Repose; SRD Exhausted and Fatigued:
https://dtdnd.neocities.org/books/player/CompletePsionic.pdf
https://www.d20srd.org/srd/conditionSummary.htm#exhausted
Boundaries: this does not establish universal NPC movement snapshots, generic
registered AC/attack baseline reconciliation, historical exhaustion onset, or
all state-only score consumers. Nonstandard stacking of independent movement
restrictions still needs its dedicated consumers. No tests, compilation checks
or audits were run.

Unverified implementation continuation — Force aura focus/action and next attack:
Force is now an acquired-mantle-gated aura choice. Its activation requires
a tracked emitter own turn, actual move action, available native psionic focus,
and an unsuppressed supernatural use. The action and focus are spent together.
The grant captures eligible self/allies at activation and persists each
recipient's consumption second with its emitter-turn deadline and source.
Opening the emitter's next turn invalidates unused grants by turn identity,
not by guessed elapsed seconds. Focus is not required again after expenditure.
Supported actual attack notifications consume all same-turn grants for that
recipient, including attacks that miss or target corporeal creatures; repeated
grants cannot stack extra attacks. Native self physical weapon attacks, single
rays and Eldritch Blast now bypass their ordinary incorporeal 50% damage-ignore
when the original attack context has an unused grant. Nonmagical physical
weapon immunity, concealment, critical/precision immunity and ordinary defenses
are not removed. English controls expose activation and saved recipient use.
Source: Complete Psionic printed p.12, Force aura:
https://dtdnd.neocities.org/books/player/CompletePsionic.pdf
Boundaries: held-touch delivery, externally resolved allied attacks, secondary
projectiles, and attack notifications outside supported paths still require
integration. A recipient must already be registered at activation; no later
entrant is silently granted a benefit. Standing loss or explicit suppression
prevents native use; the effect of subsequent aura switching and leaving the
aura needs source adjudication. Casting/attack event timing must preserve the
original available-grant context; this does not certify all offensive spell
notifications. No tests, compilation checks or audits were run.

Unverified implementation continuation — held-touch Force and incorporeal contact:
Unwilling held-touch attack delivery now captures Force availability before its
actual attack notification consumes the next-attack grant. It also consumes the
queued melee incorporeal percentile on a touch attempt, including a miss. A
successful corporeal-source HP-damage touch against an eligible incorporeal
target records its casting/contact/target/time-bound defense: Force bypasses
the fifty-percent damage-ignore check; otherwise a separate current sourced
percentile is required. Negative-energy and force-spell exceptions retain
their independent rules. Willing touch without an attack roll does not consume
the next-attack grant. A failed attack retains its charge normally.
The shared delivered-spell HP path applies the frozen contact defense after
ordinary damage validation and energy protection, without allowing a zero
caller damage input to bypass dice bounds. The original contact still resolves
SR, saves and non-HP effects; ignored HP damage is not mistaken for a missed
touch. Contact results remain persisted when the next contact sequence begins.
Sources: Complete Psionic p.12, Force; SRD incorporeal special ability.
https://dtdnd.neocities.org/books/player/CompletePsionic.pdf
https://www.d20srd.org/srd/specialAbilities.htm#incorporeality
Boundaries: familiar-delivered touches, incidental contact, touch attacks from
other source classes, and alternate original-casting attack notifications still
need integration. The new contact record does not grant critical or precision
permission against incorporeal targets. No tests, compilation checks or audits
were run.

Unverified implementation continuation — familiar Force touch delivery:
An ordinary corporeal familiar can now deliver its assigned spell to an
incorporeal target when that familiar itself has an unused Force grant. The
master's grant is not substituted. Availability is captured before the attack
notification consumes the familiar's next-attack benefit; a miss still consumes
that benefit and preserves the held charge. Ordinary blindness, invisibility
and other concealment use their existing independent checks. A successful
contact persists the casting/contact/target/time-bound Force defense for the
shared delivered-spell damage path, including a target in Spirit Form. This
does not consume a grant for willing contact without an attack roll.
Familiar and master held-touch critical confirmation now preserve incorporeal
critical-hit immunity even when Force removes the damage-ignore percentile.
Sources: Complete Psionic p.12, Force; SRD incorporeal special ability:
https://dtdnd.neocities.org/books/player/CompletePsionic.pdf
https://www.d20srd.org/srd/specialAbilities.htm#incorporeality
Boundaries: an incorporeal familiar source and a target requiring an independent
incorporeal roll without Force retain explicit unsupported-path errors. This
does not implement all familiar subtype attacks, incidental contact or an
independent familiar initiative/action ledger. No tests, compilation checks or
audits were run.

Unverified implementation continuation — independent familiar touch incorporeal dice:
The ordinary corporeal familiar touch path now accepts an independent optional
incorporeal damage-ignore percentile. It is separate from the concealment
percentile and required only after a successful contact whose HP damage needs
the check. A familiar's own Force grant, force spell, negative-energy damage,
Weaken Spirits and non-HP effects retain their own exceptions; unnecessary dice
for a successful exempt contact are rejected. An ignored HP packet is persisted
for the casting/contact/target/time and passed to the shared delivered-spell
resolver, so the contact expends its charge and resolves its other defenses or
effects normally. A genuine attack miss retains the charge. Critical-hit
immunity remains independent. English forms now provide the separate die and
explain the difference. Existing requests default the new optional die to none.
Sources: Complete Psionic p.12, Force; SRD incorporeal special ability:
https://dtdnd.neocities.org/books/player/CompletePsionic.pdf
https://www.d20srd.org/srd/specialAbilities.htm#incorporeality
Boundaries: the familiar source must still be corporeal. Incidental contact,
other source-specific touch workflows and historical source-corporeality
transitions remain incomplete. No tests, compilation checks or audits were run.

Unverified implementation continuation — Divine Mind known-power acquisitions:
Divine Mind now has an independent native persisted known-power map rather
than treating a class list or capacity as automatic knowledge. A sourced
current-build acquisition fills one of the nine Table 1–3 slots at class levels
5/6/8/10/12/14/16/18/20. Slots must be acquired, filled in order, distinct by
native power identity, and supplied by an acquired mantle available by that
slot's level. The slot's own maximum power level and current actual Wisdom
gate learning. The API requires a native psionic definition and primary-source
mantle membership; it never grants an ordinary spell from a shared name.
Time, Repose and The Planes memberships are now explicitly transcribed from
CPsi p.71. Untranscribed mantles and absent native definitions return explicit
errors, rather than accepting arbitrary free-text membership. Source, mantle,
level, acquisition class level and current-build character level are retained.
The ordinary editor preserves these choices. Native psionic snapshots now show
recorded available known powers and suppress them under ex-Divine Mind loss;
they no longer show an empty list solely because acquisition was unsupported.
English controls expose acquisition and the saved records.
Sources: Complete Psionic pp.9–10, Table 1–3 and Powers Known; p.71,
Time, Repose and The Planes mantle lists:
https://dtdnd.neocities.org/books/player/CompletePsionic.pdf
Boundaries: this is current-build choice allocation, not a historical replay
or an in-play learning action. All remaining mantle power memberships, power
definitions not present in the native catalog, manifestation, augmentation,
power-point spending/recovery, retraining and acquisition-time Wisdom evidence
remain incomplete. Conflicting prose versus Table 1–3 known-power counts use
the explicitly identified table-capacity policy, not invented official errata.
No tests, compilation checks or audits were run.

Unverified implementation continuation — Creation, Energy and Force power lists:
Native Divine Mind power selection now recognizes the primary-source Creation,
Energy and Force mantle memberships, including their printed mantle-specific
power levels. These are acquisition memberships, not automatic known powers
or implemented power effects. Each choice still needs an acquired eligible
mantle, an available ordered known-power slot, sufficient Wisdom, and an actual
native psionic definition with the corresponding name. No absent definition is
replaced with an ordinary spell. English acquisition controls identify the
expanded supported set.
Sources: Complete Psionic printed pp.67–69, Creation, Energy and Force:
https://dtdnd.neocities.org/books/player/CompletePsionic.pdf
Other mantle memberships, native definitions absent from the catalog, general
manifestation and point/resource accounting remain incomplete. No tests,
compilation checks or audits were run.

Unverified implementation continuation — focused Force/Repose mantle grants:
Native self derivation now includes Force mantle's +1 deflection AC and Repose
mantle's +2 Concentration while the actual native psionic focus is present.
These are acquired mantle granted abilities, separate from selecting or
activating their specialized psychic auras. Deflection uses existing typed
nonstacking bonus handling; Concentration uses one stable native source key.
The shared skill-check operation sees the Repose contribution without adding
it manually to each action. Spending or losing focus removes these benefits
from later derivation, while ex-Divine Mind standing still disables mantle
eligibility. Repose's focus-expending single-check +5 option, source-specific
supernatural suppression of mantle grants and registered external AC baseline
reconciliation remain incomplete.
Sources: Complete Psionic printed p.68, Force granted ability; p.71, Repose
granted ability: https://dtdnd.neocities.org/books/player/CompletePsionic.pdf
No tests, compilation checks or audits were run.

Unverified implementation continuation — Freedom mantle speed and focus rolls:
While native psionic focus is present, an acquired Freedom mantle now adds
ten feet to native self land speed before armor/load reduction. This grant is
separate from the selected Freedom aura. It is not applied to every independent
movement mode; derived modes that explicitly depend on land speed use their
existing derivation order. Spending/losing focus removes the bonus on later
snapshots.
Both opposed physical checks and native Escape Artist whole-grapple escapes
can now explicitly expend self's Freedom mantle focus. Only actual resistance
to or escape from a grapple qualifies. The native Divine Mind manifester level
(class level minus four, minimum zero) adds to the check independently of the
Freedom aura's own bonus. The check result retains that contribution and the
actual request, and focus is consumed on success or failure when the operation
commits. Whole-grapple escape retains its one standard-action cost; check-only
resistance does not invent an extra character action. English controls expose
the election and saved contribution.
Source: Complete Psionic printed p.69, Freedom mantle granted ability:
https://dtdnd.neocities.org/books/player/CompletePsionic.pdf
Boundaries: other manifesting-class levels, explicit manifester-level boosts,
other movement modes, original-acquisition history and pending atomic checks
remain incomplete. Existing exact-tie chains remain part of the same check
with the selected modifier; they do not spend focus repeatedly. No tests,
compilation checks or audits were run.

Unverified implementation continuation — further mantle lists and Mental Power reserve:
Freedom, Guardian, Natural World, Mental Power and Physical Power now have
explicit primary-source power memberships in the Divine Mind acquisition path.
Printed mantle levels remain distinct: Oak Body is level five for Natural
World and level seven for Physical Power. Native definition identity, ordered
slot limits, acquisition-level maximums, acquired mantle and Wisdom checks
continue to apply; listing a power does not implement its manifestation.
Mental Power's granted ability now raises the Wisdom modifier by one solely
for computing that Divine Mind track's bonus power points, representing the
printed effective Wisdom increase of two. Actual Wisdom, save DCs, learning
requirements and other classes' reserves are unchanged. This applies from
the acquired mantle without requiring its aura; class-level-zero manifester
progression still produces no ability bonus points before Divine Mind five.
Sources: Complete Psionic printed p.69 (Freedom/Guardian), pp.70–71
(Mental Power, Natural World, Physical Power):
https://dtdnd.neocities.org/books/player/CompletePsionic.pdf
Remaining memberships, missing native power definitions, power manifestation,
resource recovery and historical acquisition remain incomplete. No tests,
compilation checks or audits were run.

Unverified implementation continuation — Knowledge training and more mantle lists:
Fate, Justice, Knowledge, Law, Life, Light and Darkness, Magic, and Pain and
Suffering now have explicit primary-source native power memberships and levels
for Divine Mind known-power acquisition. These feed the existing acquired
mantle/slot/Wisdom/native-definition checks; special augmentation and granted
ability prose are not inferred from list membership.
While actually psionically focused, a Divine Mind with the acquired Knowledge
mantle now makes native Knowledge checks as trained. Both the shared skill
check gate and the native question/DC resolver recognize this exception.
No ranks are created, and the Knowledge aura alone does not grant training
to allies. Losing focus restores the ordinary training/DC restrictions for
later checks. Existing recorded-question retry prevention remains intact.
Sources: Complete Psionic printed pp.68–71, listed mantle power lists and
Knowledge granted ability:
https://dtdnd.neocities.org/books/player/CompletePsionic.pdf
Boundaries: Knowledge's focus-expending +5 single-check option, the untranscribed
remaining lists, additional native power definitions, and special manifestation
options remain incomplete. This does not establish training for arbitrary
registered allies or remove a trained-only requirement from other skills.
No tests, compilation checks or audits were run.

Unverified implementation continuation — Knowledge mantle single-check expenditure:
The native Knowledge question request now has an explicit self-only election
to expend actual Knowledge mantle focus for a +5 bonus to that one check. The
operation validates mantle/focus/action/supernatural eligibility, computes the
check with focus removed, adds the five points once, and commits focus loss
with success or failure. The outcome retains the focus contribution. A known
question cannot be retried by adding the expenditure afterward. Other ally
checks cannot expend the emitter's focus. English controls describe the choice.
Source policy: the focused as-trained benefit is evaluated after expenditure;
therefore a zero-rank DC-above-ten check cannot combine that benefit with the
focus-expending bonus. The text grants training while focused, not additional
ranks. This explicit ordering interpretation is not official errata and needs
source adjudication if a table instead resolves eligibility before expenditure.
Source: Complete Psionic printed p.69, Knowledge granted ability:
https://dtdnd.neocities.org/books/player/CompletePsionic.pdf
This does not add a separate action, automatic lore discovery, retry permission
or unrelated trained-skill exceptions. Native checks outside the question
resolver still need the single-check expenditure integration. No tests,
compilation checks or audits were run.

Unverified implementation continuation — remaining printed mantle memberships:
The Divine Mind acquisition table now also includes Chaos, Communication,
Conflict, Consumption, Corruption and Madness, Death, Deception, Destruction,
Elements, Evil and Good. Together with the previously transcribed entries,
these represent the printed mantle-list names and levels, with no arbitrary
free-text membership fallback. The slot still grants only the selected native
psionic definition; it does not grant every listed power. Mantle-specific
levels, such as Conflict Graft Weapon versus Physical Power Graft Weapon,
remain separate. Source asterisks, augmentation markers and XP markers are not
part of native power identity and do not invent execution or waive costs.
Sources: Complete Psionic printed pp.66–69, mantle lists:
https://dtdnd.neocities.org/books/player/CompletePsionic.pdf
Boundaries: Good/Evil Planar Apotheosis and Planar Embrace have celestial versus
fiendish restrictions that must be enforced by future manifestation consumers;
recorded mantle provenance retains the distinction, but no unrestricted
manifestation path is provided here. Native name aliases/catalog completeness,
source-specific augmentation, XP/resource costs, psychic aura execution and
remaining granted abilities still need their own implementation. The complete
membership transcription is unverified and is not a claim that the class or
its power effects are complete. No tests, compilation checks or audits were run.

Unverified implementation continuation — Communication focused skill grant:
An acquired Communication mantle now supplies +2 competence to native self
Diplomacy while actual psionic focus is present, through existing typed bonus
stacking. The granted ability does not require Communication aura activation.
Its rushed Diplomacy full-round action with a reduced five-point penalty still
needs a dedicated social-action consumer; this passive bonus does not invent
an attitude change or automatic social success. Source: Complete Psionic p.67,
Communication granted ability. No tests, compilation checks or audits were run.

Unverified implementation continuation — Magic mantle class-skill eligibility:
The acquired native Magic mantle now adds Use Magic Device to the Divine Mind
class-skill contribution in both the runtime progression provider and the
shared class-skill resolver. The addition is scoped to the Divine Mind track,
so a class-isolated lookup does not grant the skill to an unrelated multiclass
track. Existing case-insensitive skill matching, rank caps and prospective
class/cross-class costs consume that contribution. No focus or Magic aura
activation is required for this acquired mantle benefit. Ordinary known powers
and spell-slot access are unaffected.
Source: Complete Psionic printed p.70, Magic granted ability:
https://dtdnd.neocities.org/books/player/CompletePsionic.pdf
Boundaries: the printed retroactive rank conversion for previously cross-class
Use Magic Device/Use Psionic Device remains incomplete. Existing numeric rank
inputs cannot prove how many points were spent at each rate, so this change
does not blindly double ranks, refund points or rewrite advancement history.
Nontransparency-campaign magic/psionics equivalence and item activation
consumers also require separate implementation. This is class-skill eligibility
integration, not completion of the Magic mantle. No tests, compilation checks
or audits were run.

Unverified implementation continuation — Energy mantle timed resistance:
An acquired Energy mantle can now expend actual native focus in a tracked
standard action for resistance five to one actual energy type, or resistance
ten at Divine Mind ten. Duration is three plus the current Wisdom modifier
rounds, with nonpositive duration explicitly rejected rather than given an
invented minimum. The persisted effect retains type, original magnitude,
start/expiry and source; later focus regain or loss does not restart its timer.
The native encounter protection resolver includes unexpired self effects by
taking the maximum applicable resistance instead of adding overlapping uses.
The selected Energy aura is not required, and the Energy aura's narrower
cold/electricity/fire options do not restrict this separate granted ability.
English controls expose action, energy selection and recorded durations.
Sources: Complete Psionic p.68, Energy granted ability; SRD default supernatural
activation action:
https://dtdnd.neocities.org/books/player/CompletePsionic.pdf
https://www.d20srd.org/srd/specialAbilities.htm#supernaturalAbilities
Source policy: standard activation follows the default for an active ability
without a specified alternative; the source does not expressly give a swift
or free action. Full ability-type/suppression provenance still needs dedicated
integration. Ex-Divine Mind loss disables the native contribution; global
suppression, historical original-impact defenses and unexpired effects across
standing restoration remain incomplete. No tests, compilation checks or audits
were run.

Unverified implementation continuation — Repose grapple casting Concentration:
The queued grapple-casting check now retains an explicit Repose focus-spending
election. Queueing validates current mantle/focus eligibility but neither
spends focus nor grants an action. At the actual native casting check, the
resolver revalidates against the working action state, removes focus from
that check's context, and adds five once to the shared Concentration result.
This prevents retaining the separate focused +2 Repose contribution. Ordinary
Combat Casting still applies where independently qualified. Focus is consumed
on a passed or failed check when the action commits, while a check no longer
needed after grapple release grants no bonus and spends no focus. English
controls display both the queued die and expenditure election.
Source: Complete Psionic p.71, Repose granted ability; SRD Concentration:
https://dtdnd.neocities.org/books/player/CompletePsionic.pdf
https://www.d20srd.org/srd/skills/concentration.htm
Boundaries: defensive casting outside grapples, injury/environment distraction
checks, arbitrary Concentration checks and complete off-turn free-action
handling still need this election wired into their specific action consumers.
This does not make a purely preparatory queue an actual free-action expenditure
or permit post-result bonus selection. No tests, compilation checks or audits
were run.

Unverified implementation continuation — Natural World Wild Empathy:
Native Wild Empathy now has a separate Divine Mind track requiring an actually
acquired and currently available Natural World mantle. It uses Divine Mind's
native manifester level (class level minus four, minimum zero) plus Charisma
and the actual d20, rather than the full class level or a borrowed Druid/Ranger
progression. The class-level acquisition gate is checked before the zero-ML
calculation, so a first-level eligible Divine Mind can use the ability with
zero level contribution. Other class tracks remain separately selectable.
Existing same-plane, conscious recipient, mutual observation, thirty-foot
range, interaction duration, attitude transition, Handle Animal synergy and
applicable Link consumers remain in force. As the ability follows Druid Wild
Empathy, an eligible Intelligence-one/two magical beast retains its four-point
penalty; the Spirit Shaman animal-only restriction is not copied to this track.
English controls offer the acquired Natural World Divine Mind track.
Sources: Complete Psionic p.71, Natural World granted ability; PHB Wild Empathy
and SRD Druid: https://dtdnd.neocities.org/books/player/CompletePsionic.pdf
https://www.d20srd.org/srd/classes/druid.htm#wildEmpathy
Boundaries: other manifesting-class levels and independent manifester-level
boosts, historical acquisition, source-specific suppression and complete
intervening-behavior simulation remain incomplete. Attitude improvement does
not grant control, training, an animal companion or a free extra action.
No tests, compilation checks or audits were run.

Unverified implementation continuation — Communication rushed Diplomacy:
A focused acquired Communication mantle now supports one actual full-round
rushed Diplomacy interaction with the printed five-point penalty. The native
skill total already includes its competence bonus once. The operation requires
a tracked own turn, a registered intelligent interlocutor, same plane, actual
mutual spoken communication, current attitude provenance and a unique event.
It spends the full-round action on either result, retains focus, applies the
shared ordinary attitude table, and records original/final attitude, die, total,
time and source. It neither changes allegiance nor grants control. English
controls expose the interaction and saved result.
Sources: Complete Psionic p.67, Communication granted ability; SRD Diplomacy:
https://dtdnd.neocities.org/books/player/CompletePsionic.pdf
https://www.d20srd.org/srd/skills/diplomacy.htm
Boundaries: actual conversation, audibility/range and permission for renewed
attempts remain sourced facts, not a simulation. Changing event names alone
is not evidence for a legitimate new conversation. General one-minute
Diplomacy, opposed negotiations, telepathic-only conversations, complete social
reaction timing and delayed full-round completion still need integration.
No tests, compilation checks or audits were run.

Unverified implementation continuation — Elements mantle focus-bound choices:
Acquiring native focus with an acquired Elements mantle now requires exactly
one air/earth/fire/water choice, stored with that particular focus and source.
Other characters cannot select the grant. Failure gains neither focus nor an
element; spending or losing that focus ends the choice's eligibility. The
legacy focus method remains available without Elements, but cannot bypass its
required choice. English focus controls record and display the selection.
Earth adds four to native self Balance. Water grants a swim speed at least
equal to native derived base land speed before Freedom's focused land bonus
and armor/load reduction. Air reduces native falling damage distance by twenty
feet before the independent Slow Fall consumer; it does not change altitude
or grant flight. Fire adds one fire damage to supported native self melee
attacks, including natural/unarmed attacks. Same-type Fire and Energy-aura
contributions aggregate before energy resistance, not as separate deductions;
the resulting energy packet does not critically multiply or use physical DR.
Source: Complete Psionic printed p.68, Elements granted ability:
https://dtdnd.neocities.org/books/player/CompletePsionic.pdf
Boundaries: Earth bull-rush resistance, all consequences of possessing a swim
speed, external/allied melee packets, mixed nonlethal physical/lethal energy,
other energy enchantments, and historical focus/source transitions still need
integration. Air/Slow Fall combination and the native base-speed projection
are explicit execution policies, not new official errata. Legacy focus without
a recorded element does not infer one. No tests, compilation checks or audits
were run.

Unverified implementation continuation — Elements earth resistance and water checks:
The opposed physical-check request now explicitly distinguishes resisting a
bull rush from grappling, Escape Artist and other Strength checks. Eligible
self with the focused Elements-earth choice gains four; the source-specific
included-earth component (zero or four) is replaced, preventing duplicate
inclusion or stale retained benefit after focus loss. Its calculated value is
persisted with the outcome. No bonus is inferred for initiating bull rush,
trip, disarm or an unrelated ally; contradictory check-kind flags are rejected.
Existing actual Strength-score tie-breaking remains in use. English controls
identify the resistance context and included component.
Focused Elements-water now contributes the racial eight-point Swim bonus
associated with its granted swim speed through native typed skill handling.
It does not add a second racial eight-point bonus to an already typed racial
Swim contribution. Shared Swim checks continue to use the actual derived swim
speed for their existing threatened take-ten exception.
Sources: Complete Psionic p.68, Elements granted ability; SRD Swim speed:
https://dtdnd.neocities.org/books/player/CompletePsionic.pdf
https://www.d20srd.org/srd/skills/swim.htm
Boundaries: bull-rush attacks, physical displacement and reactions are not
implemented by this check-only operation. NPC elemental grants and complete
swim movement/hazard/run rules still require their dedicated consumers.
Zero-land-speed/missing-base movement edge cases and historical original-check
state also remain incomplete. No tests, compilation checks or audits were run.

## Implementation continuation: Physical Power, mantle senses, and Spelleater

This entry records implementation work only. No tests, compilation checks, or
additional audits have been run; the expanded class-rule batch is incomplete.

- [Physical Power granted ability](DIVINE_MIND_PHYSICAL_POWER_CONTINUATION.md):
  native focus/free-action activation, one-round physical ability bonus, actual
  Constitution HP addition/removal, and explicit chronology/body/HP boundaries.
- [Light and Darkness senses](DIVINE_MIND_SENSES_CONTINUATION.md): fixed native
  acquisition choice, derived vision ranges, ordinary-light observation, and
  explicit historical, magical-darkness, and concealment boundaries.
- [Dragon #353 Spelleater](SPELLTHIEF_MAGAZINE_CONTINUATION.md): immediate spell
  or SLA consumption within the native theft transition, including full storage,
  source resource loss, separate swift action, and advanced-remedy eligibility.
  English willing-touch and queued-attack forms expose the new disposition.

These entries retain the independent native schema and do not establish full
Divine Mind, Ardent, Spellthief, magazine, or book-wide rule completion.

## Implementation continuation: elemental DR bypass and confusion protection

This is implementation progress only; the full rules batch is still incomplete
and no tests, compilation checks, or audits were run.

- [Elements psychic aura](DIVINE_MIND_ELEMENTS_AURA_CONTINUATION.md) now records
  its activation subtype separately from the focus-granted element and applies
  source-specific DR bypass in physical strikes, Spirit Form contact, confirmed
  incoming hits, and the existing Shield Ally allocation policies.
- [Corruption and Madness granted ability](DIVINE_MIND_CONFUSION_CONTINUATION.md)
  now uses live acquired-mantle/focus eligibility in confusion behavior, action,
  movement, targeting, retaliation, and supported incoming-confusion paths.
  Suppression of an existing source is distinguished from curing or expiring it.

The implementation remains uncompiled and untested; these entries do not replace
remaining aura, manifestation, source-history, or whole-class integration work.

The [Light and Darkness aura continuation](DIVINE_MIND_LIGHT_AURA_CONTINUATION.md)
adds native object-bound illumination, deliberate opposing-effect dispelling,
ordinary Dispel integration, and standard-action dismissal. Existing casting
forms expose establishment/dispelling, and active-source records expose dismissal.
The +1 comparison does not rewrite paid slots, save DC, caster level or duration.
Its application to intentional dispelling is explicitly documented as an
interpretation of the aura's countering language. Automatic overlapping areas,
readied counterspelling, and general scene illumination remain incomplete.
No tests, compilation checks, or audits were run for these additions.
