# Time mantle original-impact settlement

Primary source: [Complete Psionic, printed p.71](https://dtdnd.neocities.org/books/player/CompletePsionic.pdf),
Time mantle. The granted ability delays one damaging attack/effect for one round;
later acquired immunity does not protect against that stored damage. The book
requires original-impact treatment rather than recalculating the damage under
new defenses. It does not provide a dedicated temporary-HP ownership example.

## Present native execution

The native direct-weapon path spends actual focus, an immediate action and its
daily use, then freezes final damage after the original defenses. Massive-damage
Fortitude and the original save result are captured with the impact. Settlement
uses that result without applying current DR, resistance or new immunity.
Temporary HP gained later are temporarily excluded from the old damage's
application and then restored unchanged. This is the existing implementation's
explicit original-impact reading, not a new printed temporary-HP example.

A cancelled bound hit closes at zero. Successful later healing changes actual
current HP but does not reduce the captured damage number. Loss of the mantle
also does not erase the committed damage. Native damage events identify the
original bound hit when the delayed HP loss is actually applied.

## Remaining rule logic

Activation still rejects temporary HP already present at impact. Removing that
guard alone would be incorrect: original temporary-HP ownership/consumption must
be represented so the same buffer cannot mitigate another hit during the delay
and then mitigate this stored hit again. The existing primitive HP exclusion is
not a complete escrow or source-owned temporary-HP allocation model. No support
for this case is claimed by its rejection or by the later-temporary-HP path.

If the recipient dies before settlement, the current native living-damage
operation cannot close the debt. A changed body/HP regime likewise requires a
source-specific conversion. Neither case is implemented by silently cancelling
the stored damage, inventing corpse HP, treating death as a new immunity or
replaying resurrection. Their source interaction and representation remain
unfinished and must be resolved before claiming complete mantle execution.

Native spell/power damage, Shield Ally packet splitting and complete arbitrary
initiative deadlines also remain unfinished. This is a source/implementation
boundary record, not a successful runtime verification. No tests, compilation
checks, formatting checks or audits were run.

## Original attacker and Knight context

New delay records now capture the original incoming attacker, original attack
target and registration time. They also retain actual Knight level/standing and
whether Fighting Challenge/Test of Mettle applied to that attacker, including
whether the once-daily Mettle reward was already spent. Later source changes
cannot overwrite those impact facts. Delayed native damage events expose the
captured attacker/target while retaining their original hit identity.

This snapshot is evidence for the still-unfinished delayed Knight defeat/reward
interaction. It is not an automatic resource grant or loss: whether a challenge
that changes/expires before actual delayed HP loss uses impact or settlement
eligibility still requires explicit source-combination logic. Existing records
without snapshots remain unknown; the present scene is not copied backward to
fabricate their original attacker or challenge state. No tests, compilation
checks or audits were run.

## Matching-context Knight defeat settlement

Delayed damage that actually takes a previously nonnegative Knight to zero or
negative HP now invokes the native Knight defeat resolver when the original
and settlement Knight level/standing, matching Fighting Challenge/Test of Mettle
eligibility and prior Mettle reward state agree. In that supported case, both
impact-time and settlement-time eligibility readings produce the same result;
the operation need not invent a choice between them.

It uses the captured original attacker/target and a unique time:hit event ID.
The original damage amount determines the before/after HP threshold before any
subsequent healing reaction can hide the defeat. Later temporary HP remain
excluded as before. The ordinary native two-use Fighting Challenge loss and
once-daily Mettle reward rules, including original-target restrictions, are
reused rather than separately calculated.

Changed context still records an explicit unresolved challenge interaction and
does not fabricate resource effects. Legacy records with no original snapshot
also remain unresolved. Delayed Loyal Beyond Death survival ordering, class
changes and independent same-event challenge effects remain unfinished. This
narrows the earlier all-delayed-defeats gap, not the entire Time mantle scope.
No tests, compilation checks or audits were run.

## Persisted unresolved resource consequences

A delayed Knight defeat now persists its actual threshold HP before/after,
settlement time and eligibility status: matching contexts, changed context or
missing original evidence. The latter two no longer exist only in transient
operation facts. The English Time view displays these states alongside the
captured attacker/target and original challenge evidence.

Matching-context status means the native defeat resolver was invoked; it does
not independently claim that either challenge resource effect was applicable.
Changed/missing-evidence status explicitly leaves that resource interaction
unresolved while the HP packet remains settled. It never authorizes replaying
the delayed damage to obtain another chance at a challenge reward or loss.
A source-adjudicated resource-only reconciliation operation remains unfinished.
Older records without this status retain unknown historical settlement evidence.
No tests, compilation checks or audits were run.

The delayed Knight threshold record now also retains the exact settlement
eligibility used before any automatic challenge resource consequence: Knight
level/standing, matching challenge states and prior Mettle reward use. This
makes both impact and settlement evidence available for later source-specific
reconciliation instead of consulting a scene that may since have changed.
Missing-evidence legacy records remain explicitly absent, and the interface
shows the captured settlement values. This does not yet choose a source-time
ruling for changed contexts or apply an additional resource transaction.
No tests, compilation checks or audits were run.

## Source-adjudicated resource-only reconciliation

A native operation now resolves an already captured changed-context Knight defeat
without replaying HP damage. It requires original and settlement evidence,
an explicit sourced impact-versus-settlement eligibility ruling, no previous
resource transaction and the original settlement second. The selected frozen
context determines the ordinary two-use Fighting Challenge loss and eligible
Mettle reward. An already-spent daily reward blocks historical reward reordering
rather than granting twice. An unrelated new Fighting Challenge is not cleared.

One native defeat identity and a persistent ruling result record actual lost
uses and reward. No focus, action or Time use is spent again. The English control
separates resource reconciliation from damage settlement. These timing readings
are explicit table adjudications, not a printed interaction example or errata.
Later-second historical resources, missing-impact legacy records, reward
collisions and Loyal Beyond Death ordering remain unfinished. No tests,
compilation checks or audits were run.

## Loyal Beyond Death at delayed settlement

An eligible conscious Knight 20 may now declare intact-body survival for one
original delayed packet at its exact deadline. The operation requires captured
attacker/target evidence and matching impact/settlement Knight eligibility.
It binds the existing survival declaration to time:hit without spending a
second Time use, focus or action. Existing sourced simultaneous challenge-loss/
reward versus survival-payment ordering is selected before applying the due
packet. This declaration does not infer that the original damage roll was hidden.

The delayed resolver calls the existing survival trigger after excluding later
temporary HP and before applying frozen damage. It captures challenge eligibility
before any survival payment or defeat-first consequences, preventing its own
resource changes from falsely creating a changed-context result. Defeat-first
and survival-first reuse the same native defeat identity, so the subsequent
defeat check cannot charge/reward the same event twice. Only qualifying actual
HP loss spends the survival use; ordinary survival continuation remains separate.

This is a source-combination implementation with explicit ordering evidence,
not a printed example of the two abilities interacting. Changed Knight context,
legacy missing evidence, spell/power delayed packets and exact off-turn
initiative reconstruction remain unfinished. No tests, compilation checks or
audits were run.

## Survival declared before choosing Time delay

Time activation now moves a pending direct-weapon Loyal Beyond Death declaration
for this same hit into the delayed record. It preserves source, original time
and order instead of retaining a declaration for an immediate impact that will
not occur. An unrelated injury's declaration is not moved or erased.

This spends no survival use and refunds none of Time's costs. Delayed survival
still requires fresh intact-body evidence and actual settlement ordering at the
deadline. The earlier assertion is history, not automatic permission to survive
a changed context. The English view shows that deferred choice; zero-damage
closure retains it as history without creating survival. No tests, compilation
checks or audits were run.
