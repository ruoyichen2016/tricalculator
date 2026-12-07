//! Core character stat, level, size, hit-die, skill-point, and feat-slot calculations.

use super::Engine;
use crate::draft::{CharacterDraft, ClassLevelSummary};
use crate::progression::find_progression;
use pcgen_core::{CompiledRulePack, SaveKind};
use std::collections::{BTreeMap, BTreeSet};

impl Engine {
    /// Effective Character Level: class levels + racial HD + race LA + template LA.
    pub fn effective_character_level(&self, draft: &CharacterDraft) -> i32 {
        let has_monster_class = effective_class_levels(&self.pack, draft)
            .iter()
            .any(|entry| self.class(&entry.class_id).is_some_and(|c| c.is_monster));
        let race = self.race(&draft.race_id);
        let mut racial_hd = if has_monster_class {
            0
        } else {
            race.map_or(0, |r| r.racial_hd as i32)
        };
        let race_la = race.and_then(|r| r.level_adjustment).unwrap_or(0);
        let mut template_la = 0i32;
        let mut seen = BTreeSet::new();
        for name in race
            .map(|r| r.templates.as_slice())
            .unwrap_or_default()
            .iter()
            .map(String::as_str)
            .chain(draft.templates.iter().map(String::as_str))
            .chain(
                draft
                    .acquired_templates
                    .iter()
                    .map(|step| step.template_id.as_str()),
            )
        {
            if seen.insert(name.to_ascii_lowercase()) {
                if let Some(t) = find_template(&self.pack, name) {
                    template_la += t.level_adjustment.unwrap_or(0);
                    if !has_monster_class {
                        if let pcgen_core::HitDieTransform::AddRacialHd { count, .. } =
                            t.effective_transform().hit_die_transform
                        {
                            racial_hd += count as i32;
                        }
                    }
                }
            }
        }
        draft.total_level() as i32 + racial_hd + race_la + template_la
    }

    /// Ability-score modifiers for all core stats, honouring typed `STATMOD`
    /// formulas where present.
    pub(super) fn ability_modifiers(
        &self,
        stats: &BTreeMap<String, i32>,
        diagnostics: &mut Vec<String>,
    ) -> BTreeMap<String, i32> {
        let mut modifiers = BTreeMap::new();
        for stat in ["STR", "DEX", "CON", "INT", "WIS", "CHA"] {
            let score = stats.get(stat).copied().unwrap_or(10);
            modifiers.insert(
                stat.to_string(),
                crate::derived::report(
                    stat_modifier_for_pack(&self.pack, stat, score),
                    diagnostics,
                )
                .unwrap_or_default(),
            );
        }
        modifiers
    }

    /// Apply `DEFINESTAT:MINVALUE` from the active race and templates.
    pub(super) fn apply_stat_minimums(
        &self,
        stats: &mut BTreeMap<String, i32>,
        draft: &CharacterDraft,
        effect_state: &crate::effects::EffectState,
    ) {
        let mut minimums: BTreeMap<String, i32> = BTreeMap::new();
        if let Some(race) = self.race(&draft.race_id) {
            for (stat, minimum) in &race.stat_minimums {
                minimums
                    .entry(stat.to_ascii_uppercase())
                    .and_modify(|value| *value = (*value).max(*minimum))
                    .or_insert(*minimum);
            }
        }
        for template_name in &effect_state.templates {
            if let Some(template) = find_template(&self.pack, template_name) {
                for (stat, minimum) in &template.stat_minimums {
                    minimums
                        .entry(stat.to_ascii_uppercase())
                        .and_modify(|value| *value = (*value).max(*minimum))
                        .or_insert(*minimum);
                }
            }
        }
        if let Some(body) = &effect_state.creature_body {
            for (stat, minimum) in &body.ability_floors {
                minimums
                    .entry(stat.to_ascii_uppercase())
                    .and_modify(|value| *value = (*value).max(*minimum))
                    .or_insert(*minimum);
            }
            for nonability in &body.nonabilities {
                minimums.remove(nonability);
            }
        }
        for (stat, minimum) in minimums {
            let entry = stats.entry(stat).or_insert(minimum);
            *entry = (*entry).max(minimum);
        }
    }

    /// Rank the draft race size, using the compiled `SIZE` records'
    /// `SIZENUM` values when available and falling back to the canonical d20
    /// order otherwise.
    pub(super) fn size_rank(&self, race_id: &str) -> usize {
        let Some(race) = self.race(race_id) else {
            return 4;
        };
        let normalized = pcgen_core::normalize_size(&race.size);
        let abbreviation = normalized
            .chars()
            .next()
            .map(|ch| ch.to_ascii_uppercase().to_string())
            .unwrap_or_default();
        let definition = self.pack.sizes.get(&abbreviation).or_else(|| {
            self.pack.sizes.iter().find_map(|(key, definition)| {
                (key.eq_ignore_ascii_case(&abbreviation)
                    || definition.id.eq_ignore_ascii_case(&abbreviation)
                    || pcgen_core::normalize_size(&definition.name) == normalized)
                    .then_some(definition)
            })
        });
        if let Some(size_number) = definition
            .and_then(|definition| definition.size_number.as_deref())
            .and_then(|raw| raw.trim().parse::<f64>().ok())
        {
            // RSRD uses 010..090 for Fine..Colossal.
            if size_number >= 10.0 {
                return (size_number / 10.0).round().max(1.0) as usize - 1;
            }
        }
        pcgen_core::size_rank(&race.size)
    }

    /// Resolve HP for one class-level entry.
    ///
    /// Explicit `.pcg` HP rolls / gains always win.  When a class or template
    /// supplies `HITDIE`, a deterministic average (`die / 2 + 1` plus CON) is
    /// used for synthetic drafts that do not carry per-level HP input.
    pub(super) fn hit_points_for_entry(
        &self,
        draft: &CharacterDraft,
        entry: &ClassLevelSummary,
        con_mod: i32,
    ) -> i32 {
        let class_die = self
            .class(&entry.class_id)
            .and_then(|class| parse_hit_die(&class.hit_die));
        let template_rule = self.template_hit_die_override(draft);
        let die = match template_rule.or_else(|| self.hit_die_override(draft, &entry.class_id)) {
            Some(rule) => rule.apply(class_die),
            None => self
                .class(&entry.class_id)
                .filter(|class| class.is_monster)
                .and_then(|class| parse_hit_die(&class.hit_die)),
        };
        (0..entry.level as usize)
            .map(|level| {
                let roll = entry.hit_points_by_level.get(level).copied().flatten();
                let level_die = if template_rule.is_none() {
                    crate::progression::variants_for_class_level(
                        &self.pack,
                        draft,
                        &entry.class_id,
                        level as u32 + 1,
                    )
                    .into_iter()
                    .filter_map(|v| v.override_hit_die)
                    .next_back()
                    .map(|hd| hd as i32)
                    .or(die)
                } else {
                    die
                };
                let base =
                    roll.unwrap_or_else(|| level_die.map(|value| value / 2 + 1).unwrap_or(0));
                if base == 0 {
                    con_mod.max(0)
                } else {
                    (base + con_mod).max(1)
                }
            })
            .sum()
    }

    fn template_hit_die_override(&self, draft: &CharacterDraft) -> Option<HitDieRule> {
        let mut override_rule = None;
        for template_name in crate::effects::draft_all_template_names(&self.pack, draft) {
            if let Some(template) = find_template(&self.pack, &template_name) {
                match template.hit_die_transform {
                    pcgen_core::HitDieTransform::OverrideAll(die) if die > 0 => {
                        override_rule = Some(HitDieRule::Fixed(die as i32));
                        continue;
                    }
                    _ => {}
                }
                if let Some(rule) = template
                    .hit_die_override
                    .as_deref()
                    .and_then(parse_hit_die_rule)
                {
                    override_rule = Some(rule);
                }
            }
        }
        override_rule
    }

    fn hit_die_override(&self, draft: &CharacterDraft, class_id: &str) -> Option<HitDieRule> {
        if let Some(rule) = self.template_hit_die_override(draft) {
            return Some(rule);
        }
        if let Some(hd) = crate::progression::active_class_archetypes(&self.pack, draft, class_id)
            .into_iter()
            .filter_map(|v| v.override_hit_die)
            .next_back()
        {
            return Some(HitDieRule::Fixed(hd as i32));
        }
        if let Some(class) = self.class(class_id) {
            if let Some(rule) = class
                .hit_die_override
                .as_deref()
                .and_then(parse_hit_die_rule)
            {
                return Some(rule);
            }
        }
        None
    }

    /// Total skill points from class levels plus race
    /// `XTRASKILLPTSPERLVL`, using `SKILLMULT` for the first character level.
    pub(super) fn total_skill_points(
        &self,
        draft: &CharacterDraft,
        class_levels: &[ClassLevelSummary],
        stat_mods: &BTreeMap<String, i32>,
    ) -> i32 {
        let int_mod = stat_mods.get("INT").copied().unwrap_or(0);
        let first_class = draft
            .advancement
            .first()
            .and_then(|frame| frame.lanes.first())
            .map(|lane| normalized_name(&lane.class_id));
        let quad_first = self.effective_frame_lens(draft, 1).skill_rank_model
            == pcgen_core::rule_lens::SkillRankModel::Dnd35QuadFirst;
        let mut total = 0;
        for entry in class_levels {
            let normal = self
                .skill_points_for_level(draft, &draft.race_id, &entry.class_id, int_mod, false)
                .unwrap_or(0) as i32;
            total += normal * entry.level as i32;
            if quad_first
                && entry.level > 0
                && first_class.as_deref() == Some(normalized_name(&entry.class_id).as_str())
            {
                total += self
                    .skill_points_for_level(draft, &draft.race_id, &entry.class_id, int_mod, true)
                    .unwrap_or(0) as i32
                    - normal;
            }
        }
        total
    }

    /// RSRD: apply the minimum before racial points, then multiply the whole
    /// award at character level one (never again on entering another class).
    fn skill_points_for_level(
        &self,
        draft: &CharacterDraft,
        race_id: &str,
        class_id: &str,
        intelligence_modifier: i32,
        first_level: bool,
    ) -> Option<u32> {
        let progression = self.progression(class_id)?;
        let progression = crate::progression::variant_adjusted_progression(
            &self.pack,
            draft,
            class_id,
            progression,
        );
        Some(crate::progression::skill_points_for_level(
            &progression,
            self.race(race_id),
            intelligence_modifier,
            first_level,
        ))
    }

    /// General feat slots, which the SRD grants by **character** level.
    ///
    /// SRD, Multiclass Characters:
    ///
    /// > A multiclass character gains feats based on character levels,
    /// > regardless of individual class level.
    ///
    /// <https://www.d20srd.org/srd/classes/multiclass.htm>
    ///
    /// Class bonus feats are a separate pool and are not counted here.  Summing
    /// the per-class progressions instead — as this previously did — over-
    /// grants: a Fighter 1 / Wizard 1 has a character level of 2 and therefore
    /// one general feat, not one per class.
    pub(super) fn feat_slots(
        &self,
        draft: &CharacterDraft,
        character_level: u32,
        class_levels: &[ClassLevelSummary],
    ) -> u32 {
        if character_level == 0 {
            return 0;
        }
        let feat_cadence = self.effective_rule_lens(draft).horizon.feat_cadence;
        if feat_cadence == pcgen_core::rule_lens::FeatCadence::Every2Levels {
            return feat_cadence.general_feat_count(character_level);
        }
        // `LEVELSPERFEAT` is a per-class tag in PCGen, but the SRD's feat
        // progression belongs to the character, so take the step from the first
        // class that declares one and default to 3.
        let step = class_levels
            .iter()
            .find_map(|entry| {
                self.progression(&entry.class_id)
                    .map(|progression| progression.levels_per_feat)
            })
            .unwrap_or(3)
            .max(1);
        1 + character_level / step
    }
}

pub(super) fn parse_hit_die(value: &str) -> Option<i32> {
    let raw = value.trim().trim_start_matches(['d', 'D']);
    raw.parse::<i32>().ok().filter(|value| *value > 0)
}

/// A PCGen `HITDIE:` value.
///
/// From PCGen's own tag reference (`docs/listfilepages/datafilestagpages/
/// datafilesclasses.html`):
///
/// ```text
/// HITDIE:x
///   x: Number        Hit Die size
///   x: %+Number      added to the Hit Die
///   x: %-Number      subtracted from the Hit Die
///   x: %*Number      Hit Die is multiplied by
///   x: %/Number      Hit Die is divided by
///   x: %upNumber     stepped up by
///   x: %downNumber   stepped down by
///   x: %HupNumber    stepped up by
///   x: %HdownNumber  stepped down by
/// ```
///
/// The raw data uses three of these and appends a `|CLASS.TYPE=Monster` scope.
/// Neither the scope nor the `%` was handled, so four values silently returned
/// `None` and the override did nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum HitDieRule {
    /// `HITDIE:8` — the die is this.
    Fixed(i32),
    /// `%+N`, `%-N`, `%*N`, `%/N` — arithmetic on the class's own die.
    Adjust(Adjustment, i32),
    /// `%upN` / `%downN` (and the `%H` spellings) — steps of two: 4, 6, 8, 10, 12.
    Steps(i32),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Adjustment {
    Add,
    Subtract,
    Multiply,
    Divide,
}

impl HitDieRule {
    pub(super) fn apply(self, class_die: Option<i32>) -> Option<i32> {
        match self {
            HitDieRule::Fixed(die) => Some(die),
            HitDieRule::Adjust(how, amount) => class_die.map(|die| match how {
                Adjustment::Add => die + amount,
                Adjustment::Subtract => die - amount,
                Adjustment::Multiply => die * amount,
                // Integer division on purpose: PCGen's fractional Hit Die
                // mechanic is `%/8` on a d8, which is a die of 1.
                Adjustment::Divide => die / amount.max(1),
            }),
            HitDieRule::Steps(steps) => class_die.map(|die| (die + steps * 2).clamp(4, 12)),
        }
        .map(|die| die.max(1))
    }
}

/// Parse a `HITDIE:` value, ignoring its `|CLASS.TYPE=...` scope suffix.
///
/// Order matters: lowering stores these with a `d` in front (`d%/12`,
/// `d%up1`), so the `d` has to come off before the `%` is recognisable.
pub(super) fn parse_hit_die_rule(value: &str) -> Option<HitDieRule> {
    let head = value
        .split('|')
        .next()?
        .trim()
        .trim_start_matches(['d', 'D']);
    let Some(body) = head.strip_prefix('%') else {
        return parse_hit_die(head).map(HitDieRule::Fixed);
    };
    // `%Hup1` / `%Hdown1` are alternate spellings of `%up1` / `%down1`.
    let body = body.strip_prefix(['H', 'h']).unwrap_or(body);
    for (prefix, adjustment) in [
        ("+", Adjustment::Add),
        ("-", Adjustment::Subtract),
        ("*", Adjustment::Multiply),
        ("/", Adjustment::Divide),
    ] {
        if let Some(amount) = body.strip_prefix(prefix) {
            return amount
                .trim()
                .parse::<i32>()
                .ok()
                .map(|amount| HitDieRule::Adjust(adjustment, amount));
        }
    }
    let lower = body.to_ascii_lowercase();
    if let Some(steps) = lower.strip_prefix("up") {
        return steps.trim().parse::<i32>().ok().map(HitDieRule::Steps);
    }
    if let Some(steps) = lower.strip_prefix("down") {
        return steps
            .trim()
            .parse::<i32>()
            .ok()
            .map(|n| HitDieRule::Steps(-n));
    }
    None
}

pub fn effective_class_levels(
    pack: &CompiledRulePack,
    draft: &CharacterDraft,
) -> Vec<ClassLevelSummary> {
    let mut levels: BTreeMap<String, ClassLevelSummary> = BTreeMap::new();
    for entry in draft.class_levels() {
        levels.insert(normalized_name(&entry.class_id), entry);
    }

    // `ADDLEVEL` grants extra class levels without changing the base draft.
    // Template rows are the documented PCGen source; class rows are also
    // preserved and consumed here for consistency.
    let mut additions: Vec<(String, u32)> = Vec::new();
    for template_name in crate::effects::draft_all_template_names(pack, draft) {
        if let Some(template) = find_template(pack, &template_name) {
            for (class_id, count) in &template.add_levels {
                additions.push((class_id.clone(), *count));
            }
        }
    }
    let active_classes: Vec<String> = levels
        .values()
        .map(|entry| entry.class_id.clone())
        .collect();
    for class_id in active_classes {
        if let Some(progression) = find_progression(pack, &class_id) {
            for (target, count) in &progression.add_levels {
                additions.push((target.clone(), *count));
            }
        }
    }
    for (target, count) in additions {
        if count == 0 {
            continue;
        }
        let key = normalized_name(&target);
        let entry = levels.entry(key).or_insert_with(|| ClassLevelSummary {
            class_id: target.clone(),
            level: 0,
            hit_points_by_level: Vec::new(),
            experience_gained: 0,
        });
        entry.level += count;
    }

    levels.into_values().collect()
}

pub(super) fn find_template<'a>(
    pack: &'a CompiledRulePack,
    name: &str,
) -> Option<&'a pcgen_core::TemplateDefinition> {
    let wanted = normalized_name(name);
    pack.templates.get(name).or_else(|| {
        pack.templates
            .iter()
            .find(|(key, _)| key.eq_ignore_ascii_case(name) || normalized_name(key) == wanted)
            .map(|(_, template)| template)
    })
}

pub fn stat_modifier(score: i32) -> i32 {
    (score - 10).div_euclid(2)
}

/// Resolve one ability-score modifier, honouring a typed `STATMOD` formula
/// when the compiled pack defines one for `stat`.
pub fn stat_modifier_for_pack(
    pack: &CompiledRulePack,
    stat: &str,
    score: i32,
) -> Result<i32, pcgen_formula::FormulaError> {
    let wanted = stat.trim().to_ascii_uppercase();
    let definition = pack.stats.get(&wanted).or_else(|| {
        pack.stats.iter().find_map(|(key, definition)| {
            (key.eq_ignore_ascii_case(&wanted)
                || definition.id.eq_ignore_ascii_case(&wanted)
                || definition.name.eq_ignore_ascii_case(&wanted))
            .then_some(definition)
        })
    });
    if let Some(formula) = definition.and_then(|definition| definition.modifier_formula.as_deref())
    {
        let variables =
            BTreeMap::from([("SCORE".to_string(), score), ("score".to_string(), score)]);
        return pcgen_formula::evaluate_scoped_floor_i32(formula, &variables, &[]).map_err(
            |error| crate::derived::context(error, &format!("stat `{stat}` STATMOD"), formula),
        );
    }
    Ok(stat_modifier(score))
}

pub fn save_ability_modifier(stat_mods: &BTreeMap<String, i32>, kind: SaveKind) -> i32 {
    let stat = match kind {
        SaveKind::Fortitude => "CON",
        SaveKind::Reflex => "DEX",
        SaveKind::Will => "WIS",
    };
    stat_mods.get(stat).copied().unwrap_or(0)
}

pub(super) fn grapple_size_modifier_from_rank(rank: usize) -> i32 {
    // Fine .. Colossal: smaller creatures are worse at grappling.
    const MODIFIERS: [i32; 9] = [-16, -12, -8, -4, 0, 4, 8, 12, 16];
    MODIFIERS.get(rank).copied().unwrap_or(0)
}

pub(super) fn size_modifier_from_rank(rank: usize) -> i32 {
    const MODIFIERS: [i32; 9] = [8, 4, 2, 1, 0, -1, -2, -4, -8];
    MODIFIERS.get(rank).copied().unwrap_or(-8)
}

/// Human-readable lane summary used by CLI/debug output.
pub fn lane_summary(lane: &pcgen_core::AdvancementLane) -> String {
    format!("{}:{}", lane.lane_id, lane.class_id)
}

pub(super) fn normalized_name(value: &str) -> String {
    value.trim().to_ascii_lowercase().replace(' ', "_")
}
