# Spellthief source scope

The class transcription includes the Complete Adventurer baseline and Dragon
magazine supplements, revisions, and variants. Magazine material must retain its
own source and acquisition choices rather than silently replacing the baseline.
The project uses its native independent data structures.

The established class-substitution article is Owen K. C. Stephens, "Spellthief
Substitutions," Dragon #353, printed pages 84–85:

- Cursed Blow
- Hamper Magic
- Spelleater
- Spellskill
- Trickster

Original scan: https://archive.org/details/DragonMagazine260_201801/DragonMagazine353/

These options already have partial native representations. Their presence does
not establish complete execution or successful verification. Remaining work must
retain replacement levels, surrendered features, incompatibilities, acquisition
history, action costs, resource costs, and the boundary between native execution
and externally supplied rulings.

The latest implementation additions and remaining magazine-rule boundaries are
recorded in [Spellthief magazine continuation](SPELLTHIEF_MAGAZINE_CONTINUATION.md),
including immediate Spelleater consumption during native spell/SLA theft.

A magazine substitution is not automatically official errata. Contradictions in
Cursed Blow and unspecified Spellskill activation details must remain explicit
until supported by a primary source or a separately recorded adjudication. Do
not manufacture a corrected rule or claim that issue 353 exhausts all magazine
coverage; additional material requires an identifiable issue, article, and page.

## Additional magazine source

Hal Maclean, "Out of the Shadows," Class Acts: Adventurer, Dragon #344
(June 2006), printed pages 102–103, explicitly includes spellthieves in its
introduction. It supplies general ambush feats, not replacement spellthief class
features or corrections to Complete Adventurer.

[Primary issue scan](https://archive.org/download/DragonMagazine260_201801/DragonMagazine344.pdf):
printed pages 102–103 are PDF pages 84–85 in this copy, which omits some magazine
pages. The two printed pages were read directly for this source note.

The article's shared rules require declaration before the attack roll, payment
from precision damage dice, and at least one extra damage die remaining. Multiple
ambush feats may share an attack within that limit. Sneak-attack immunity prevents
their secondary effects. Unless an entry specifies otherwise, references to
sneak attack also cover skirmish, sudden strike, and other class abilities that
add precision damage dice. This passage does not expressly define aggregation of
different precision pools for prerequisites.

Eldritch Erosion, printed page 103, requires +3d6 sneak attack under that shared
equivalence rule. It spends two damage dice to lower the target's spell resistance
by 5, with a minimum of 1, for one minute. Repeated applications refresh the
duration rather than accumulating the reduction. No saving throw is specified.
This is a selected feat, not an automatic spellthief grant or a replacement for
Steal Spell Resistance; lowering existing resistance does not grant resistance
to a creature that lacks it.

The source-specific native feat, declaration, melee resolution, timed resistance
modifier, and web controls are now present. See
[Dragon #344 Eldritch Erosion continuation](ELDRITCH_EROSION_DRAGON344_CONTINUATION.md)
for execution boundaries. They have not been compiled, tested, or audited.

Hinder, printed page 103, is also now a source-specific native addition. It
requires Improved Initiative and Skirmish +2d6, spends one Skirmish damage die,
and reduces base land speed by a chosen amount up to ten feet for one minute.
Separate hits stack to a five-foot minimum and expire independently; other
movement modes are unaffected. Its explicit Skirmish prerequisite and payment
are not replaced with Sneak Attack or Sudden Strike by the article's one-way
Sneak Attack equivalence wording. Spellthief levels alone therefore do not
qualify a character. The exact magazine feat is eligible for Scout bonus-feat
selection.

Hinder's native melee payment, timed effects, movement projection, sourced
external-actor land movement and web controls are present. Combined Hinder and
Eldritch Erosion pay distinct Skirmish dice while retaining one. See
[Dragon #344 Hinder continuation](DRAGON344_HINDER_CONTINUATION.md) for the
remaining movement, acquisition and delivery boundaries. These additions have
not been compiled, tested or audited.

Dazzling Strike, printed pages 102–103, and Ring the Ear, printed page 103,
now also have source-specific native acquisition, declarations, melee payment,
timed effects and web controls. Both require the article's +2d6 precision
prerequisite. Dazzling requires actual bright illumination at both positions;
each sacrificed die supplies one round of dazzled. Ring additionally requires
Improved Unarmed Strike and actual unarmed delivery, pays one die, and prevents
hearing for one minute after a failed Fortitude save. Its printed class-level DC
does not identify a multiclass rule; execution records one actual class and the
source of that adjudication instead of substituting total character level.

The shared melee path pays distinct dice for Erosion, Hinder, Dazzling and Ring,
keeping separate offsets for each precision pool and retaining at least one die
in the selected pool. Dazzled and deafened use actual condition consumers and
source-aware cures. See [Dragon #344 sensory ambush continuation](DRAGON344_SENSORY_AMBUSH_CONTINUATION.md)
for illumination, saving-throw, stacking and delivery boundaries. These additions
have not been compiled, tested or audited.

Burning Link (102), Flurry of Throws and Lacerate (103) have separate native
source entries. Burning Link has directed connection evidence and paid melee
precision transfer; Lacerate has paid melee delivery, saving throws and localized
hand/drop state. Both still have incomplete execution consumers. Flurry of Throws
has native prerequisites, ranged shuriken delivery and a partial full-attack
executor; interactive slot choices, additional attacks and several ranged
reactions/combinations remain unfinished. Some prerequisites require classes or choices beyond Spellthief.
This scope concerns the two primary pages already read, not the entire magazine
run.

Painful Strike now pays its actual dice and applies timed native attack, skill,
ability-check and initiative penalties; see
[Painful Strike implementation](DRAGON344_PAINFUL_STRIKE_CONTINUATION.md).
Weaken the Heart now has actual delivery, saving throw, separate susceptibility
and fatigue lifecycles, plus selected physical-check consumers; see
[Weaken the Heart implementation](DRAGON344_WEAKEN_HEART_CONTINUATION.md).
These are partial execution paths with explicit remaining consumers, not a
claim that every magazine rule is complete or verified.

Lacerate now has a separate source-specific native acquisition entry and a
primary-source transcription of its localized hand impairment. Native paid melee delivery, a two-hand/drop ledger and Fortitude resolution are
now present with incomplete external-action and anatomy coverage;
see [Lacerate continuation](DRAGON344_LACERATE_CONTINUATION.md).

Burning Link's partial melee execution and Flurry of Throws' acquisition entry
retain separate source identities, with remaining limitations documented in
[link/throws continuation](DRAGON344_LINK_THROWS_CONTINUATION.md). The latter
now requires the resolved shuriken choice bound to its active Weapon Focus
entity, retaining its printed prerequisite. None of these catalog additions
establishes completed magazine execution.

## Source identity and correction limits

Eldritch Erosion also appears in
[Complete Scoundrel, printed pages 74 and 77](https://dtdnd.neocities.org/books/player/CompleteScoundrel.pdf).
Its page 77 entry requires +4d6 sneak attack and one Knowledge (arcana) rank,
charges 4d6 damage, and reduces spell and power resistance by 5, minimum 0, for
ten rounds. Its page 74 summary table instead lists a 3d6 cost. Preserve this
discrepancy and the book's separate source identity; neither cost belongs in the
Dragon #344 entry. A shared display name must not silently merge these versions
or decide campaign source precedence.

The publisher-hosted thread
["Dragon #353 Spellthief Substitution Errata"](https://paizo.com/threads/rzs2ha35?Dragon-353-Spellthief-Substitution-Errata),
dated March 6, 2007, was read. Armitage identifies Cursed Blow's identical
successful-save and failed-save penalties. Magagumo proposes subtracting one
from the penalty after a successful save, explicitly as an interpretation. The
two-post discussion contains no identified author or editor correction and does
not address Spellskill's activation action. Its title does not make the proposed
rule official errata. No authoritative correction for either ambiguity was
established in this source pass.

The search used article-index leads, named-rule searches, the primary #344 pages,
and keyword retrieval from available archive OCR for #354–359. The later-issue
OCR produced no additional spellthief correction lead. OCR errors and omitted
pages limit that result; this was not a page-by-page reading of the magazine run.
These findings neither establish exhaustive magazine coverage nor establish that
no other supplement or correction exists.

All work files use English. Tests, compilation checks, and audits remain deferred
until all rules in the user's current batch are implemented; completing only the
magazine subset does not satisfy that condition.
