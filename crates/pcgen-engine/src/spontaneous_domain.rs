//! PHB II p.37: sourced ordinary-preparation conversion.
use crate::{CharacterDraft, Engine};
pub(crate) struct DomainConversionPayment {
    pub preparation: pcgen_core::class_play::ClericPreparationKinds,
    pub spell_level: u32,
    pub source: String,
    pub sudden_no_delay: Option<bool>,
    pub kind: &'static str,
}
impl Engine {
    pub fn cast_spontaneous_domain(
        &self,
        d: &CharacterDraft,
        r: &pcgen_core::magic::CastRequest,
        sacrifice: &str,
        source: &str,
    ) -> Result<crate::class_play::PlayResult, String> {
        self.cast_spontaneous_domain_with_sudden_timing(d, r, sacrifice, source, None)
    }
    pub fn cast_spontaneous_domain_with_sudden_timing(
        &self,
        d: &CharacterDraft,
        r: &pcgen_core::magic::CastRequest,
        sacrifice: &str,
        source: &str,
        sudden_timing: Option<(bool, &str)>,
    ) -> Result<crate::class_play::PlayResult, String> {
        crate::cleric_faith::require(d)?;
        if !r.sudden.is_empty()
            && sudden_timing
                .is_none_or(|(_, source)| source.trim().is_empty() || source.len() > 1000)
        {
            return Err("Sudden metamagic on domain conversion requires an explicit sourced casting-time ruling")?;
        }
        if r.sudden.is_empty() && sudden_timing.is_some() {
            return Err("No Sudden application needs a casting-time ruling")?;
        }
        if source.trim().is_empty()
            || source.len() > 1000
            || !r.class_id.eq_ignore_ascii_case("Cleric")
            || r.quiescent
            || r.tapestry
            || r.versatile
            || r.earth
            || r.instant_metamagic.is_some()
        {
            return Err("Use a sourced Cleric domain conversion; tapestry, Earth/Versatile and Instant Metamagic need separate integration".into());
        }
        let choice = d
            .class_play
            .divine
            .spontaneous_domain_casting
            .as_ref()
            .ok_or("Select Spontaneous Domain Casting first")?;
        if !d
            .domains
            .iter()
            .any(|domain| domain.eq_ignore_ascii_case(&choice.domain))
        {
            return Err("The permanent selected domain is no longer accessible; resolve its source-specific loss before casting".into());
        }
        let domain = self
            .pack()
            .domains
            .iter()
            .find(|(id, _)| id.eq_ignore_ascii_case(&choice.domain))
            .map(|(_, value)| value)
            .ok_or("Selected domain definition unavailable")?;
        let spell = self
            .pack()
            .spells
            .values()
            .find(|spell| spell.name.eq_ignore_ascii_case(&r.spell))
            .ok_or("Select a native domain spell by name")?;
        let spell_level = domain
            .domain_spells
            .iter()
            .find(|entry| entry.name.eq_ignore_ascii_case(&spell.name))
            .map(|entry| entry.level)
            .ok_or("The spell has no explicit level on the permanent selected domain list")?;
        let preparation = self.ordinary_cleric_conversion_preparation(d, sacrifice, spell_level)?;
        let payment = DomainConversionPayment {
            preparation: preparation.clone(),
            spell_level,
            source: if let Some((no_delay, timing_source)) = sudden_timing {
                format!(
                    "{}; Sudden spontaneous timing: {}, ruling source: {}",
                    source.trim(),
                    if no_delay {
                        "no additional delay"
                    } else {
                        "ordinary spontaneous delay"
                    },
                    timing_source.trim()
                )
            } else {
                source.trim().into()
            },
            sudden_no_delay: sudden_timing.map(|(no_delay, _)| no_delay),
            kind: "Spontaneous Domain Casting",
        };
        self.cast_and_record_domain_payment(d, r, Some(&payment))
    }
}

impl Engine {
    pub fn classify_cleric_preparation_spending(
        &self,
        d: &CharacterDraft,
        spell: &str,
        ordinary: u32,
        domain: u32,
        source: &str,
        actual: bool,
    ) -> Result<crate::class_play::PlayResult, String> {
        if !actual || source.trim().is_empty() || source.len() > 1000 {
            return Err("Supply the actual cumulative ordinary/domain spending and its source")?;
        }
        let definition = self
            .pack()
            .spells
            .values()
            .find(|s| s.name.eq_ignore_ascii_case(spell) || s.id.eq_ignore_ascii_case(spell))
            .ok_or("Select the actual prepared spell")?;
        let key = format!("cleric|{}", definition.name.to_ascii_lowercase());
        let mut state = d.class_play.clone();
        let now = state.scene.encounter.seconds;
        let aggregate = state
            .scene
            .resources
            .prepared_spent
            .get(&key)
            .copied()
            .unwrap_or(0);
        let record = state
            .divine
            .cleric_preparation_kinds
            .get_mut(&key)
            .ok_or("Record current preparation origins before spending")?;
        let total = ordinary
            .checked_add(domain)
            .ok_or("Classified expenditure overflow")?;
        let previous = record
            .ordinary_spent
            .checked_add(record.domain_spent)
            .ok_or("Prior classified expenditure overflow")?;
        if d.prepared_copies("Cleric", &definition.name)? != record.copies
            || ordinary < record.ordinary_spent
            || domain < record.domain_spent
            || ordinary > record.ordinary
            || domain > record.domain
            || total > aggregate
            || total <= previous
        {
            return Err("Classify additional actual spent copies monotonically within current origins and aggregate expenditure; no refund or reclassification of prior evidence")?;
        }
        let newly_classified_domain = domain - record.domain_spent;
        if newly_classified_domain > 0 {
            let domain_slots = state
                .divine
                .cleric_domain_slots_spent
                .entry(record.level)
                .or_default();
            let after = domain_slots
                .checked_add(newly_classified_domain)
                .filter(|count| record.level > 0 && *count <= 1)
                .ok_or(
                    "Classifying this domain expenditure would exceed the additional domain slot",
                )?;
            *domain_slots = after;
        }
        record.ordinary_spent = ordinary;
        record.domain_spent = domain;
        record
            .spending_history
            .push(pcgen_core::class_play::ClericPreparationSpending {
                seconds: now,
                ordinary,
                domain,
                aggregate,
                source: source.trim().into(),
            });
        crate::feature_resolution::finish(state,true,vec![format!("Cleric {} cumulative spending classified: {ordinary} ordinary, {domain} domain, actual aggregate {aggregate}. No resource refunded or newly spent. Source: {source}",definition.name)])
    }
}

impl Engine {
    pub fn cast_cleric_prepared_origin(
        &self,
        d: &CharacterDraft,
        r: &pcgen_core::magic::CastRequest,
        domain: bool,
        source: &str,
    ) -> Result<crate::class_play::PlayResult, String> {
        if !r.class_id.eq_ignore_ascii_case("Cleric")
            || r.quiescent
            || r.tapestry
            || source.trim().is_empty()
            || source.len() > 1000
        {
            return Err(
                "Use a sourced ordinary Cleric preparation with no alternate delivery or storage",
            )?;
        }
        let spell = self
            .pack()
            .spells
            .values()
            .find(|spell| spell.name.eq_ignore_ascii_case(&r.spell))
            .ok_or("Select a native prepared spell")?;
        let key = format!("cleric|{}", spell.name.to_ascii_lowercase());
        let record = d
            .class_play
            .divine
            .cleric_preparation_kinds
            .get(&key)
            .ok_or("Record current preparation origins before casting")?;
        let copies = d.prepared_copies("Cleric", &spell.name)?;
        let aggregate = d
            .class_play
            .scene
            .resources
            .prepared_spent
            .get(&key)
            .copied()
            .unwrap_or(0);
        let classified = record
            .ordinary_spent
            .checked_add(record.domain_spent)
            .ok_or("Classified spending overflow")?;
        let unknown = aggregate
            .checked_sub(classified)
            .ok_or("Classified spending exceeds actual expenditure")?;
        let (capacity, spent) = if domain {
            (record.domain, record.domain_spent)
        } else {
            (record.ordinary, record.ordinary_spent)
        };
        if copies != record.copies
            || record.ordinary.checked_add(record.domain) != Some(copies)
            || spent
                .checked_add(unknown)
                .is_none_or(|used| used >= capacity)
        {
            return Err("Require an unchanged and provably unspent preparation of the chosen slot origin; classify unknown spending first")?;
        }
        if domain
            && !self.alternative_domain_preparation_allowed(d, &spell.name, record.level)
            && !d
                .domains
                .iter()
                .filter_map(|id| {
                    self.pack()
                        .domains
                        .iter()
                        .find(|(key, _)| key.eq_ignore_ascii_case(id))
                        .map(|(_, domain)| domain)
                })
                .any(|domain| {
                    domain.domain_spells.iter().any(|entry| {
                        entry.name.eq_ignore_ascii_case(&spell.name) && entry.level == record.level
                    })
                })
        {
            return Err("The selected domain copy must match a current domain's explicit same-level spell entry; alternative cure/inflict copies require the recorded original conversion polarity")?;
        }
        self.cast_and_record_preparation_origin(d, r, domain, source.trim())
    }
}

impl Engine {
    pub fn record_cleric_conversion_polarity(
        &self,
        d: &CharacterDraft,
        cure: bool,
        source: &str,
        actual: bool,
    ) -> Result<crate::class_play::PlayResult, String> {
        if !actual
            || d.level_in_class("Cleric") == 0
            || source.trim().is_empty()
            || source.len() > 1000
        {
            return Err(
                "Supply the actual original Cleric cure/inflict conversion choice and source",
            )?;
        }
        let (_, morality) = cleric_alignment_axes(&d.alignment)?;
        if morality == 0 {
            if let Some(deity) = d.deity.as_deref().and_then(|name| {
                self.pack().deities.values().find(|entry| {
                    entry.id.eq_ignore_ascii_case(name) || entry.name.eq_ignore_ascii_case(name)
                })
            }) {
                if let Some(alignment) = deity.alignment.as_deref() {
                    let (_, deity_morality) = cleric_alignment_axes(alignment)?;
                    if deity_morality != 0 && (deity_morality > 0) != cure {
                        return Err("The neutral Cleric's recorded deity determines cure/inflict polarity; the source cannot contradict its known alignment")?;
                    }
                }
            }
        }
        let mut state = d.class_play.clone();
        if state.divine.cleric_polarity.is_some() {
            return Err("The permanent Cleric polarity is already recorded; ordinary selection cannot overwrite it")?;
        }
        if state
            .divine
            .spontaneous_domain_casting
            .as_ref()
            .is_some_and(|choice| choice.original_cure.is_some())
        {
            return Err("The original ACF polarity is already recorded; reconcile historical identity through a sourced correction rather than selecting again")?;
        }
        if crate::snapshot::alignment_morality(&d.alignment).is_some_and(|good| good != cure) {
            return Err("Current good Clerics use cure and evil Clerics use inflict; a historical alignment/polarity change requires its own source-specific lifecycle")?;
        }
        state.divine.cleric_polarity = Some(pcgen_core::class_play::ClericPolarity {
            cure,
            alignment: d.alignment.clone(),
            deity: d.deity.clone(),
            seconds: state.scene.encounter.seconds,
            source: source.trim().into(),
        });
        if let Some(choice) = state.divine.spontaneous_domain_casting.as_mut() {
            choice.original_cure = Some(cure);
            choice.polarity_source = Some(source.trim().into());
        }
        crate::feature_resolution::finish(state,true,vec![format!("Original Cleric conversion polarity recorded as {}; this enables eligibility checks only, without granting preparations or restoring surrendered spontaneous conversion. Source: {source}",if cure {"cure"} else {"inflict"})])
    }
    pub(crate) fn alternative_domain_preparation_allowed(
        &self,
        d: &CharacterDraft,
        spell: &str,
        level: u32,
    ) -> bool {
        if !crate::cleric_faith::active(d) {
            return false;
        }
        let Some(choice) = &d.class_play.divine.spontaneous_domain_casting else {
            return false;
        };
        if !d
            .domains
            .iter()
            .any(|domain| domain.eq_ignore_ascii_case(&choice.domain))
            || level == 0
            || choice
                .polarity_source
                .as_ref()
                .is_none_or(|source| source.trim().is_empty())
        {
            return false;
        }
        let Some(cure) = choice.original_cure else {
            return false;
        };
        if self.cleric_conversion_cure(d).ok().flatten() != Some(cure) {
            return false;
        }
        let wanted = if cure { "cure" } else { "inflict" };
        spell
            .split(|c: char| !c.is_ascii_alphabetic())
            .any(|word| word.eq_ignore_ascii_case(wanted))
            && self
                .pack()
                .spells
                .values()
                .find(|definition| definition.name.eq_ignore_ascii_case(spell))
                .is_some_and(|definition| {
                    definition.class_levels.iter().any(|(class, list_level)| {
                        class.eq_ignore_ascii_case("Cleric") && *list_level == level
                    })
                })
    }
}

impl Engine {
    pub fn prepare_cleric_domain_spell(
        &self,
        d: &CharacterDraft,
        name: &str,
        source: &str,
        actual: bool,
    ) -> Result<CharacterDraft, String> {
        if !actual || source.trim().is_empty() || source.len() > 1000 {
            return Err("Confirm actual prayer/preparation conditions and domain-slot source")?;
        }
        let current = d.materialized()?;
        crate::cleric_faith::require(&current)?;
        crate::monk_actions::require_action_available(&current)?;
        crate::combat::require_attention(&current)?;
        if current.level_in_class("Cleric") == 0
            || current
                .class_play
                .divine
                .cleric_domain_slots_spent
                .values()
                .any(|n| *n > 0)
            || current
                .class_play
                .scene
                .resources
                .slots_spent
                .get("cleric")
                .is_some_and(|levels| levels.values().any(|n| *n > 0))
            || current
                .class_play
                .scene
                .resources
                .prepared_spent
                .iter()
                .any(|(key, n)| key.starts_with("cleric|") && *n > 0)
        {
            return Err("Prepare a domain slot only before any current-cycle Cleric expenditure, following actual recovery")?;
        }
        let spell = self
            .pack()
            .spells
            .values()
            .find(|spell| {
                spell.name.eq_ignore_ascii_case(name) || spell.id.eq_ignore_ascii_case(name)
            })
            .ok_or("Choose a native spell definition")?;
        self.require_cleric_spell_alignment(&current, &spell.descriptors)?;
        let native_level = spell
            .class_levels
            .iter()
            .find(|(class, _)| class.eq_ignore_ascii_case("Cleric"))
            .map(|(_, level)| *level);
        let domain_levels = current
            .domains
            .iter()
            .filter_map(|id| {
                self.pack()
                    .domains
                    .iter()
                    .find(|(key, _)| key.eq_ignore_ascii_case(id))
                    .map(|(_, domain)| domain)
            })
            .flat_map(|domain| domain.domain_spells.iter())
            .filter(|entry| entry.name.eq_ignore_ascii_case(&spell.name))
            .map(|entry| entry.level)
            .collect::<std::collections::BTreeSet<_>>();
        let level = if let Some(level) = native_level.filter(|level| {
            domain_levels.contains(level)
                || self.alternative_domain_preparation_allowed(&current, &spell.name, *level)
        }) {
            level
        } else if domain_levels.len() == 1 {
            *domain_levels
                .iter()
                .next()
                .ok_or("Domain level unavailable")?
        } else {
            return Err("Choose an explicit domain spell or permitted cure/inflict spell with one unambiguous preparation level")?;
        };
        if level == 0
            || current
                .class_play
                .divine
                .cleric_preparation_kinds
                .values()
                .any(|record| record.level == level && record.domain > 0)
        {
            return Err("The additional domain preparation at this nonzero level must be unassigned; replacement requires a new preparation cycle")?;
        }
        let class = self
            .pack()
            .classes
            .values()
            .find(|class| class.id.eq_ignore_ascii_case("Cleric"))
            .ok_or("Cleric casting track unavailable")?;
        let mut errors = Vec::new();
        let tracks = crate::magic::casting_levels(self.pack(), &current, &mut errors);
        if !errors.is_empty() {
            return Err(errors.join("; "));
        }
        let progression = tracks
            .get(&class.id)
            .ok_or("Cleric casting progression unavailable")?;
        if class
            .spell_slots
            .get(progression)
            .and_then(|row| row.get(level as usize))
            .is_none_or(|base| *base == 0)
        {
            return Err("The Cleric has not acquired this domain spell level")?;
        }
        let snapshot = self.evaluate(&current);
        if !snapshot.is_available() {
            return Err(snapshot.diagnostics.join("; "));
        }
        let ability = class
            .spellcasting_ability
            .as_ref()
            .ok_or("Cleric casting ability unavailable")?;
        if snapshot
            .stats
            .get(ability)
            .is_none_or(|score| *score < 10 + level as i32)
        {
            return Err("Casting ability is too low for this domain preparation")?;
        }
        let key = format!("cleric|{}", spell.name.to_ascii_lowercase());
        let copies = current.prepared_copies("Cleric", &spell.name)?;
        let previous = current
            .class_play
            .divine
            .cleric_preparation_kinds
            .get(&key)
            .cloned();
        if copies > 0
            && previous.as_ref().is_none_or(|record| {
                record.copies != copies
                    || record.ordinary != copies
                    || record.domain != 0
                    || record.level != level
            })
        {
            return Err("Bind existing copies as same-level ordinary preparations before adding the domain copy; different-level versions need separate identities")?;
        }
        if copies == 0 && previous.is_some() {
            return Err("Current preparation provenance is stale")?;
        }
        let total = copies.checked_add(1).ok_or("Preparation count overflow")?;
        let mut updated = d.clone();
        updated.preparations.retain(|entry| {
            !(entry
                .class_id
                .as_deref()
                .is_some_and(|class| class.eq_ignore_ascii_case("Cleric"))
                && entry.name.eq_ignore_ascii_case(&spell.name))
        });
        updated.preparations.push(pcgen_core::DraftSpell {
            name: spell.name.clone(),
            level,
            class_id: Some(class.id.clone()),
            times_memorized: total,
            book: Some("Daily Cleric preparation with one sourced domain copy".into()),
        });
        let mut record = previous.unwrap_or(pcgen_core::class_play::ClericPreparationKinds {
            spell: spell.name.clone(),
            level,
            copies: 0,
            ordinary: 0,
            domain: 0,
            source: String::new(),
            seconds: current.class_play.scene.encounter.seconds,
            ordinary_spent: 0,
            domain_spent: 0,
            spending_history: Vec::new(),
        });
        record.copies = total;
        record.domain = 1;
        record
            .source
            .push_str(&format!("; native domain preparation: {}", source.trim()));
        updated
            .class_play
            .divine
            .cleric_preparation_kinds
            .insert(key, record);
        updated.refresh_build_projection()?;
        updated.class_play.revision = updated
            .class_play
            .revision
            .checked_add(1)
            .ok_or("Revision overflow")?;
        Ok(updated)
    }
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct DomainPreparationOption {
    pub spell: String,
    pub level: u32,
    pub source: String,
}
impl Engine {
    /// Preparation candidates only: this is not an ordinary spells-known list.
    pub fn cleric_domain_preparation_options(
        &self,
        d: &CharacterDraft,
    ) -> Result<Vec<DomainPreparationOption>, String> {
        if d.level_in_class("Cleric") == 0 || !crate::cleric_faith::active(d) {
            return Ok(Vec::new());
        }
        let class = self
            .pack()
            .classes
            .values()
            .find(|class| class.id.eq_ignore_ascii_case("Cleric"))
            .ok_or("Cleric track unavailable")?;
        let mut errors = Vec::new();
        let tracks = crate::magic::casting_levels(self.pack(), d, &mut errors);
        if !errors.is_empty() {
            return Err(errors.join("; "));
        }
        let row = class
            .spell_slots
            .get(
                tracks
                    .get(&class.id)
                    .ok_or("Cleric progression unavailable")?,
            )
            .ok_or("Cleric slots unavailable")?;
        let snapshot = self.evaluate(d);
        if !snapshot.is_available() {
            return Err(snapshot.diagnostics.join("; "));
        }
        let score = *snapshot
            .stats
            .get(
                class
                    .spellcasting_ability
                    .as_ref()
                    .ok_or("Cleric casting ability unavailable")?,
            )
            .ok_or("Cleric casting score unavailable")?;
        let mut entries = std::collections::BTreeMap::new();
        for id in &d.domains {
            if let Some(domain) = self
                .pack()
                .domains
                .iter()
                .find(|(key, _)| key.eq_ignore_ascii_case(id))
                .map(|(_, domain)| domain)
            {
                for entry in &domain.domain_spells {
                    if let Some(spell) = self.pack().spells.values().find(|spell| {
                        spell.name.eq_ignore_ascii_case(&entry.name)
                            && self
                                .require_cleric_spell_alignment(d, &spell.descriptors)
                                .is_ok()
                    }) {
                        entries
                            .entry((spell.name.clone(), entry.level))
                            .or_insert_with(|| format!("Selected domain: {id}"));
                    }
                }
            }
        }
        for spell in self.pack().spells.values() {
            if let Some(level) = spell
                .class_levels
                .iter()
                .find(|(class, _)| class.eq_ignore_ascii_case("Cleric"))
                .map(|(_, level)| *level)
            {
                if self.alternative_domain_preparation_allowed(d, &spell.name, level)
                    && self
                        .require_cleric_spell_alignment(d, &spell.descriptors)
                        .is_ok()
                {
                    entries
                        .entry((spell.name.clone(), level))
                        .or_insert_with(|| {
                            "Spontaneous Domain Casting original cure/inflict polarity".into()
                        });
                }
            }
        }
        Ok(entries
            .into_iter()
            .filter(|((_, level), _)| {
                *level > 0
                    && row.get(*level as usize).is_some_and(|base| *base > 0)
                    && score >= 10 + *level as i32
            })
            .map(|((spell, level), source)| DomainPreparationOption {
                spell,
                level,
                source,
            })
            .collect())
    }
}

pub(crate) fn cleric_alignment_axes(alignment: &str) -> Result<(i8, i8), String> {
    let key = alignment
        .chars()
        .filter(|c| c.is_ascii_alphabetic())
        .collect::<String>()
        .to_ascii_lowercase();
    match key.as_str() {
        "lg" | "lawfulgood" => Ok((1, 1)),
        "ng" | "neutralgood" => Ok((0, 1)),
        "cg" | "chaoticgood" => Ok((-1, 1)),
        "ln" | "lawfulneutral" => Ok((1, 0)),
        "n" | "tn" | "neutral" | "trueneutral" => Ok((0, 0)),
        "cn" | "chaoticneutral" => Ok((-1, 0)),
        "le" | "lawfulevil" => Ok((1, -1)),
        "ne" | "neutralevil" => Ok((0, -1)),
        "ce" | "chaoticevil" => Ok((-1, -1)),
        _ => Err("Cleric alignment restriction requires an actual recognized alignment".into()),
    }
}
impl Engine {
    pub(crate) fn require_cleric_spell_alignment(
        &self,
        d: &CharacterDraft,
        descriptors: &[String],
    ) -> Result<(), String> {
        let aligned = descriptors.iter().any(|descriptor| {
            matches!(
                descriptor.to_ascii_lowercase().as_str(),
                "good" | "evil" | "law" | "lawful" | "chaos" | "chaotic"
            )
        });
        if !aligned {
            return Ok(());
        }
        let mut alignments = vec![("Cleric", cleric_alignment_axes(&d.alignment)?)];
        if let Some(deity) = d.deity.as_deref().filter(|name| !name.trim().is_empty()) {
            let definition=self.pack().deities.values().find(|entry|entry.id.eq_ignore_ascii_case(deity) || entry.name.eq_ignore_ascii_case(deity)).ok_or("Aligned Cleric spell requires the selected deity's actual catalog alignment; no alignment is inferred from its name")?;
            alignments.push((
                "deity",
                cleric_alignment_axes(
                    definition
                        .alignment
                        .as_deref()
                        .ok_or("Selected deity alignment unavailable for aligned Cleric spell")?,
                )?,
            ));
        }
        for (owner, (law, good)) in alignments {
            if descriptors.iter().any(
                |descriptor| match descriptor.to_ascii_lowercase().as_str() {
                    "good" => good < 0,
                    "evil" => good > 0,
                    "law" | "lawful" => law < 0,
                    "chaos" | "chaotic" => law > 0,
                    _ => false,
                },
            ) {
                return Err(format!("The spell's alignment descriptor opposes the current {owner} alignment; domain access does not waive this Cleric restriction"));
            }
        }
        Ok(())
    }
}

impl Engine {
    pub fn replace_spontaneous_domain_after_loss(
        &self,
        d: &CharacterDraft,
        new_domain: &str,
        reason: &str,
        source: &str,
        actual_loss: bool,
    ) -> Result<crate::class_play::PlayResult, String> {
        if !actual_loss
            || d.level_in_class("Cleric") == 0
            || source.trim().is_empty()
            || source.len() > 1000
            || !matches!(
                reason,
                "alignment_change" | "deity_change" | "dramatic_event"
            )
        {
            return Err("Record an actual qualifying domain-access loss, its cause and source")?;
        }
        let previous = d
            .class_play
            .divine
            .spontaneous_domain_casting
            .as_ref()
            .ok_or("Select the original permanent domain first")?;
        if d.domains
            .iter()
            .any(|domain| domain.eq_ignore_ascii_case(&previous.domain))
        {
            return Err("The original domain is still selected; this exception requires actual loss of access, not a preference to change domains")?;
        }
        let replacement = d
            .domains
            .iter()
            .find(|domain| domain.eq_ignore_ascii_case(new_domain.trim()))
            .ok_or("Choose a currently selected replacement domain")?;
        if replacement.eq_ignore_ascii_case(&previous.domain)
            || !self
                .pack()
                .domains
                .keys()
                .any(|id| id.eq_ignore_ascii_case(replacement))
        {
            return Err("Choose a distinct available native replacement domain")?;
        }
        if let Some(context) = &previous.context {
            if reason == "alignment_change"
                && cleric_alignment_axes(&context.alignment)?
                    == cleric_alignment_axes(&d.alignment)?
            {
                return Err(
                    "The recorded alignment has not changed; use the actual qualifying cause",
                )?;
            }
            if reason == "deity_change"
                && context.deity.as_deref().map(str::to_ascii_lowercase)
                    == d.deity.as_deref().map(str::to_ascii_lowercase)
            {
                return Err("The recorded deity has not changed; use the actual qualifying cause")?;
            }
        }
        let mut state = d.class_play.clone();
        let now = state.scene.encounter.seconds;
        state.divine.spontaneous_domain_changes.push(
            pcgen_core::class_play::SpontaneousDomainChange {
                previous: previous.clone(),
                replacement: replacement.clone(),
                reason: reason.into(),
                source: source.trim().into(),
                seconds: now,
            },
        );
        let mut choice = previous.clone();
        choice.domain = replacement.clone();
        choice.source = source.trim().into();
        choice.selected_at = now;
        choice.context = Some(pcgen_core::class_play::SpontaneousDomainContext {
            alignment: d.alignment.clone(),
            deity: d.deity.clone(),
        });
        state.divine.spontaneous_domain_casting = Some(choice);
        crate::feature_resolution::finish(state,true,vec![format!("Spontaneous Domain Casting replaced inaccessible {} with {} after {reason}. Previous choice retained; no preparations, resources, polarity or active spells reset. Source: {source}",previous.domain,replacement)])
    }
}

impl Engine {
    /// Original polarity identity; it does not restore an ACF's surrendered conversion.
    pub fn cleric_conversion_cure(&self, d: &CharacterDraft) -> Result<Option<bool>, String> {
        crate::cleric_faith::require(d)?;
        if d.level_in_class("Cleric") == 0 {
            return Ok(None);
        }
        let (_, morality) = cleric_alignment_axes(&d.alignment)?;
        let fixed = if morality != 0 {
            Some(morality > 0)
        } else if let Some(deity) = d.deity.as_deref() {
            self.pack()
                .deities
                .values()
                .find(|entry| {
                    entry.id.eq_ignore_ascii_case(deity) || entry.name.eq_ignore_ascii_case(deity)
                })
                .and_then(|entry| entry.alignment.as_deref())
                .map(cleric_alignment_axes)
                .transpose()?
                .and_then(|(_, morality)| {
                    if morality == 0 {
                        None
                    } else {
                        Some(morality > 0)
                    }
                })
        } else {
            None
        };
        if let Some(record) = &d.class_play.divine.cleric_polarity {
            if record.source.trim().is_empty()
                || record.source.len() > 1000
                || record.deity != d.deity
                || cleric_alignment_axes(&record.alignment)? != cleric_alignment_axes(&d.alignment)?
            {
                return Err("Permanent Cleric polarity needs its original valid source and unchanged alignment/deity context; changed context requires a separate lifecycle".into());
            }
            if fixed.is_some_and(|cure| cure != record.cure) {
                return Err(
                    "Permanent Cleric polarity conflicts with current mandatory alignment polarity"
                        .into(),
                );
            }
            return Ok(Some(record.cure));
        }
        if let Some(choice) = d
            .class_play
            .divine
            .spontaneous_domain_casting
            .as_ref()
            .filter(|choice| choice.original_cure.is_some())
        {
            if choice
                .polarity_source
                .as_deref()
                .is_none_or(|source| source.trim().is_empty() || source.len() > 1000)
            {
                return Err("Original ACF polarity requires its actual bounded source".into());
            }
            let cure = choice
                .original_cure
                .ok_or("Original ACF polarity unavailable")?;
            if fixed.is_some_and(|fixed| fixed != cure) {
                return Err("Original ACF polarity conflicts with current mandatory Cleric/deity polarity; reconcile the actual change before using alternative preparations".into());
            }
            return Ok(Some(cure));
        }
        Ok(fixed)
    }
}

impl Engine {
    fn ordinary_cleric_conversion_preparation(
        &self,
        d: &CharacterDraft,
        sacrifice: &str,
        spell_level: u32,
    ) -> Result<pcgen_core::class_play::ClericPreparationKinds, String> {
        let original = self
            .pack()
            .spells
            .values()
            .find(|spell| {
                spell.name.eq_ignore_ascii_case(sacrifice)
                    || spell.id.eq_ignore_ascii_case(sacrifice)
            })
            .ok_or("Choose the actual prepared spell to surrender")?;
        let key = format!("cleric|{}", original.name.to_ascii_lowercase());
        let preparation = d
            .class_play
            .divine
            .cleric_preparation_kinds
            .get(&key)
            .ok_or("Record this preparation's ordinary/domain origins before spending")?;
        let copies = d.prepared_copies("Cleric", &original.name)?;
        let spent = d
            .class_play
            .scene
            .resources
            .prepared_spent
            .get(&key)
            .copied()
            .unwrap_or(0);
        let classified = preparation
            .ordinary_spent
            .checked_add(preparation.domain_spent)
            .ok_or("Classified expenditure overflow")?;
        let unknown = spent
            .checked_sub(classified)
            .ok_or("Classified preparation spending exceeds the actual ledger")?;
        let ordinary_unavailable = preparation
            .ordinary_spent
            .checked_add(unknown)
            .ok_or("Ordinary expenditure overflow")?;
        if copies != preparation.copies
            || preparation.ordinary.checked_add(preparation.domain) != Some(copies)
            || preparation.ordinary <= ordinary_unavailable
            || preparation.domain_spent > preparation.domain
            || preparation.level < spell_level
        {
            return Err("Require unchanged preparations and a provably unspent ordinary copy of the same or higher level; aggregate prior expenditure is conservatively charged against ordinary copies")?;
        }
        Ok(preparation.clone())
    }
    pub fn cast_spontaneous_cleric_with_sudden_timing(
        &self,
        d: &CharacterDraft,
        r: &pcgen_core::magic::CastRequest,
        sacrifice: &str,
        source: &str,
        sudden_timing: Option<(bool, &str)>,
    ) -> Result<crate::class_play::PlayResult, String> {
        crate::cleric_faith::require(d)?;
        if d.class_play.divine.spontaneous_domain_casting.is_some() {
            return Err(
                "Spontaneous Domain Casting surrendered baseline cure/inflict conversion".into(),
            );
        }
        if source.trim().is_empty()
            || source.len() > 1000
            || !r.class_id.eq_ignore_ascii_case("Cleric")
            || r.quiescent
            || r.tapestry
            || r.versatile
            || r.earth
            || r.instant_metamagic.is_some()
        {
            return Err("Use ordinary sourced Cleric conversion; alternate storage and delivery payments require separate integration".into());
        }
        if !r.sudden.is_empty()
            && sudden_timing
                .is_none_or(|(_, source)| source.trim().is_empty() || source.len() > 1000)
        {
            return Err(
                "Sudden metamagic conversion requires a bounded actual casting-time ruling".into(),
            );
        }
        if r.sudden.is_empty() && sudden_timing.is_some() {
            return Err("No Sudden application needs a timing ruling".into());
        }
        let cure = self
            .cleric_conversion_cure(d)?
            .ok_or("Record the actual permanent neutral Cleric polarity before conversion")?;
        let wanted = if cure { "cure" } else { "inflict" };
        let spell = self
            .pack()
            .spells
            .values()
            .find(|spell| spell.name.eq_ignore_ascii_case(&r.spell))
            .ok_or("Choose a native resulting spell")?;
        if !spell
            .name
            .split(|c: char| !c.is_ascii_alphabetic())
            .any(|word| word.eq_ignore_ascii_case(wanted))
        {
            return Err(format!(
                "The actual Cleric polarity permits {wanted} spells only"
            ));
        }
        let spell_level = *spell
            .class_levels
            .iter()
            .find(|(class, _)| class.eq_ignore_ascii_case("Cleric"))
            .map(|(_, level)| level)
            .ok_or("The resulting spell requires an ordinary Cleric-list level")?;
        let preparation = self.ordinary_cleric_conversion_preparation(d, sacrifice, spell_level)?;
        let payment = DomainConversionPayment {
            preparation,
            spell_level,
            source: if let Some((no_delay, timing_source)) = sudden_timing {
                format!(
                    "{}; Sudden spontaneous timing: {}, source: {}",
                    source.trim(),
                    if no_delay {
                        "no additional delay"
                    } else {
                        "ordinary spontaneous delay"
                    },
                    timing_source.trim()
                )
            } else {
                source.trim().into()
            },
            sudden_no_delay: sudden_timing.map(|(no_delay, _)| no_delay),
            kind: "Cleric spontaneous cure/inflict conversion",
        };
        self.cast_and_record_domain_payment(d, r, Some(&payment))
    }
}
