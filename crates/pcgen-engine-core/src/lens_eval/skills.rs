//! 1-cycle `FacetMask(u64)` cut projection and 2D `(h, c)` skill algebra.
//!
//! Projects edition-invariant leaf [`SkillCoord`] investments and [`FacetMask`]
//! skill modifiers through any declarative [`CutSpec`] (whether nested tabletop
//! cuts such as 3.0e / 3.5e / PF1 Core 35 / PF1 Unchained 12 or arbitrary
//! non-nested overlapping cuts), computing `is_class_skill`, effective rank,
//! unconditional vs situational sub-facet modifiers, and universal check bonus
//! `floor(h + c)`.

use pcgen_core::coords::SkillCoord;
use pcgen_core::facet_mask::{
    CutSkillEntry, CutSpec, FacetMask, ModifierClassification, OpenSubTrackKind,
};
use pcgen_core::rational::Rational;
use pcgen_core::rule_lens::SkillRankModel;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Normalized key for an open sub-track skill (e.g. `Craft (alchemy)`).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct OpenSubTrackKey {
    pub kind: OpenSubTrackKind,
    pub specialty: String,
}

impl OpenSubTrackKey {
    pub fn new(kind: OpenSubTrackKind, specialty: impl Into<String>) -> Self {
        Self {
            kind,
            specialty: specialty.into().trim().to_ascii_lowercase(),
        }
    }
}

/// Edition-invariant character leaf skill investment ledger.
///
/// Stores `(h, c)` [`SkillCoord`] values directly on the 64 atomic micro-facet
/// bits of [`FacetMask`] plus parameterized open sub-tracks (`Craft`, `Perform`,
/// `Profession`, `Knowledge`) and the cumulative granted class-skill bitmask.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LeafSkillState {
    /// Leaf `(h, c)` coordinates indexed by atomic [`FacetMask`] bit `0..64`.
    #[serde(with = "leaf_coords_serde")]
    pub leaf_coords: [SkillCoord; 64],
    /// Parameterized open sub-track `(h, c)` coordinates.
    #[serde(with = "sub_track_coords_serde")]
    pub sub_track_coords: BTreeMap<OpenSubTrackKey, SkillCoord>,
    /// Union of all class-skill micro-facets granted across advancement frames.
    pub granted_class_skills: FacetMask,
    /// Specific open sub-tracks explicitly granted as class skills.
    pub granted_sub_tracks: Vec<OpenSubTrackKey>,
}

mod leaf_coords_serde {
    use pcgen_core::coords::SkillCoord;
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    pub fn serialize<S>(coords: &[SkillCoord; 64], serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let entries: Vec<(u8, SkillCoord)> = coords
            .iter()
            .enumerate()
            .filter_map(|(idx, &coord)| {
                if coord != SkillCoord::ZERO {
                    Some((idx as u8, coord))
                } else {
                    None
                }
            })
            .collect();
        entries.serialize(serializer)
    }

    pub fn deserialize<'de, D>(deserializer: D) -> Result<[SkillCoord; 64], D::Error>
    where
        D: Deserializer<'de>,
    {
        let entries = Vec::<(u8, SkillCoord)>::deserialize(deserializer)?;
        let mut coords = [SkillCoord::ZERO; 64];
        for (bit, coord) in entries {
            if usize::from(bit) >= 64 {
                return Err(serde::de::Error::custom(format!(
                    "leaf skill bit index {bit} out of range 0..64"
                )));
            }
            coords[usize::from(bit)] = coord;
        }
        Ok(coords)
    }
}

mod sub_track_coords_serde {
    use super::OpenSubTrackKey;
    use pcgen_core::coords::SkillCoord;
    use serde::{Deserialize, Deserializer, Serialize, Serializer};
    use std::collections::BTreeMap;

    pub fn serialize<S>(
        coords: &BTreeMap<OpenSubTrackKey, SkillCoord>,
        serializer: S,
    ) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let entries: Vec<(&OpenSubTrackKey, &SkillCoord)> = coords.iter().collect();
        entries.serialize(serializer)
    }

    pub fn deserialize<'de, D>(
        deserializer: D,
    ) -> Result<BTreeMap<OpenSubTrackKey, SkillCoord>, D::Error>
    where
        D: Deserializer<'de>,
    {
        let entries = Vec::<(OpenSubTrackKey, SkillCoord)>::deserialize(deserializer)?;
        Ok(entries.into_iter().collect())
    }
}

impl Default for LeafSkillState {
    fn default() -> Self {
        Self {
            leaf_coords: [SkillCoord::ZERO; 64],
            sub_track_coords: BTreeMap::new(),
            granted_class_skills: FacetMask::EMPTY,
            granted_sub_tracks: Vec::new(),
        }
    }
}

impl LeafSkillState {
    pub fn new() -> Self {
        Self::default()
    }

    /// Grant a [`FacetMask`] of class skills (1-cycle bitwise union).
    pub fn grant_class_skills(&mut self, mask: FacetMask) {
        self.granted_class_skills |= mask;
    }

    /// Grant a specific parameterized open sub-track as a class skill.
    pub fn grant_sub_track_class_skill(&mut self, key: OpenSubTrackKey) {
        if !self.granted_sub_tracks.contains(&key) {
            self.granted_sub_tracks.push(key);
        }
    }

    /// Set the exact [`SkillCoord`] for every atomic bit present in `mask`.
    pub fn set_leaf_coord(&mut self, mask: FacetMask, coord: SkillCoord) {
        let mut bits = mask.bits();
        while bits != 0 {
            let idx = bits.trailing_zeros() as usize;
            bits &= bits - 1;
            self.leaf_coords[idx] = coord;
        }
    }

    /// Set the exact [`SkillCoord`] for a parameterized open sub-track.
    pub fn set_sub_track_coord(&mut self, key: OpenSubTrackKey, coord: SkillCoord) {
        self.sub_track_coords.insert(key, coord);
    }

    /// Read the leaf [`SkillCoord`] for a single atomic bit (or `SkillCoord::ZERO` if multi-bit/empty).
    pub fn leaf_coord(&self, atomic: FacetMask) -> SkillCoord {
        match atomic.single_bit_index() {
            Some(idx) => self.leaf_coords[idx as usize],
            None => SkillCoord::ZERO,
        }
    }

    /// Lift a total skill rank `ranks` from `model` into every atomic bit in `mask`.
    pub fn set_lifted_rank(&mut self, mask: FacetMask, ranks: Rational, model: SkillRankModel) {
        let coord = lift_rank_for_model(ranks, model);
        self.set_leaf_coord(mask, coord);
    }

    /// True if `entry` is a class skill (1-cycle bitwise AND on `FacetMask`).
    pub fn is_class_skill(&self, entry: &CutSkillEntry, specialty: Option<&str>) -> bool {
        if FacetMask::is_class_skill(self.granted_class_skills, entry.mask) {
            return true;
        }
        if let (Some(kind), Some(spec)) = (entry.sub_track, specialty) {
            let key = OpenSubTrackKey::new(kind, spec);
            return self.granted_sub_tracks.contains(&key);
        }
        false
    }
}

/// One per-frame skill investment entry used when folding mixed-edition frames.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FrameSkillInvestment {
    /// Atomic or composite micro-facet mask receiving ranks in this frame.
    pub mask: FacetMask,
    /// Optional open sub-track specialty when investing in Craft/Perform/Profession/Knowledge.
    pub sub_track: Option<OpenSubTrackKey>,
    /// Rank increment gained during this frame (e.g. `4`, `1`, `1/2`).
    pub ranks_added: Rational,
}

/// One advancement frame's skill-model inputs for mixed-edition accumulation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkillAdvancementFrame {
    /// 1-based character level of this frame.
    pub character_level: u32,
    /// Skill rank model active on this frame (`Dnd35QuadFirst` vs `Pf1ClassBonus`).
    pub rank_model: SkillRankModel,
    /// Class skills granted by the class(es) taken on this frame.
    pub class_skills: FacetMask,
    /// Specific open sub-tracks granted as class skills on this frame.
    pub sub_track_class_skills: Vec<OpenSubTrackKey>,
    /// Skill rank investments made during this frame.
    pub investments: Vec<FrameSkillInvestment>,
}

/// A skill check modifier targeted at a [`FacetMask`] (and optional open sub-track).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SkillModifier {
    pub source: String,
    pub mask: FacetMask,
    pub sub_track: Option<OpenSubTrackKey>,
    /// Named bonus type (e.g. `"competence"`, `"racial"`, `"morale"`), or `None` for untyped.
    pub bonus_type: Option<String>,
    pub value: i32,
}

impl SkillModifier {
    pub fn new(
        source: impl Into<String>,
        mask: FacetMask,
        bonus_type: Option<String>,
        value: i32,
    ) -> Self {
        Self {
            source: source.into(),
            mask,
            sub_track: None,
            bonus_type,
            value,
        }
    }
}

/// A modifier that applies only to a proper subset of a projected cut skill's facets
/// (e.g. *Ring of Jumping* `+5` on PF1 `Acrobatics` -> `Acrobatics [Jump +5]`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SituationalSkillBonus {
    pub source: String,
    pub applies_to: FacetMask,
    pub facet_labels: Vec<String>,
    pub bonus_type: Option<String>,
    pub value: i32,
}

impl SituationalSkillBonus {
    /// Format as a compact human-readable tag such as `"Jump +5"`.
    pub fn formatted_tag(&self) -> String {
        let label = self.facet_labels.join("/");
        if self.value >= 0 {
            format!("{label} +{}", self.value)
        } else {
            format!("{label} {}", self.value)
        }
    }
}

/// Evaluation context supplied when projecting a [`CutSpec`] onto a sheet.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct SkillEvalContext {
    /// Active skill rank projection model (`Dnd35QuadFirst` vs `Pf1ClassBonus`).
    pub rank_model: SkillRankModel,
    /// Ability modifiers keyed by uppercase ability code (e.g. `"STR"`, `"DEX"`, `"INT"`).
    pub ability_mods: BTreeMap<String, i32>,
    /// Total armor check penalty (non-positive integer, e.g. `0` or `-4`).
    pub armor_check_penalty: i32,
}

/// Projected evaluation result for a single skill inside a [`CutSpec`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectedSkill {
    pub id: String,
    pub name: String,
    pub mask: FacetMask,
    pub sub_track: Option<OpenSubTrackKey>,
    pub is_class_skill: bool,
    pub is_trained: bool,
    pub is_usable: bool,
    /// Projected edition-invariant `(h, c)` coordinate.
    pub coord: SkillCoord,
    /// Projected rank in the target `SkillRankModel` (`h + c` for 3.5e, `c` for PF1).
    pub effective_rank: Rational,
    /// Universal rank contribution `floor(h + c)`.
    pub rank_bonus: i64,
    pub key_ability: String,
    pub ability_mod: i32,
    pub armor_check_penalty_applied: i32,
    pub unconditional_mod_total: i32,
    /// Unconditional check bonus (`rank_bonus + ability_mod + acp + unconditional_mod_total`).
    pub total_check_bonus: i64,
    pub unconditional_modifiers: Vec<SkillModifier>,
    pub situational_modifiers: Vec<SituationalSkillBonus>,
}

impl ProjectedSkill {
    /// Format the skill header with any situational sub-facet modifiers
    /// (e.g. `"Acrobatics [Jump +5]"`).
    pub fn display_label(&self) -> String {
        if self.situational_modifiers.is_empty() {
            self.name.clone()
        } else {
            let tags: Vec<String> = self
                .situational_modifiers
                .iter()
                .map(SituationalSkillBonus::formatted_tag)
                .collect();
            format!("{} [{}]", self.name, tags.join(", "))
        }
    }

    /// Resolve the exact total check bonus when rolling a specific atomic or subset
    /// micro-facet inside this projected skill, applying typed bonus stacking across
    /// both unconditional and matching situational modifiers.
    pub fn total_for_facet(&self, specific_facet: FacetMask) -> i64 {
        let mut combined: Vec<(Option<&str>, i32)> = self
            .unconditional_modifiers
            .iter()
            .map(|m| (m.bonus_type.as_deref(), m.value))
            .collect();
        for sit in &self.situational_modifiers {
            if sit.applies_to.contains(specific_facet) && !specific_facet.is_empty() {
                combined.push((sit.bonus_type.as_deref(), sit.value));
            }
        }
        let mod_total = stack_typed_bonuses(&combined);
        self.rank_bonus
            .saturating_add(i64::from(self.ability_mod))
            .saturating_add(i64::from(self.armor_check_penalty_applied))
            .saturating_add(i64::from(mod_total))
    }
}

/// Complete projected skill table for a [`CutSpec`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectedSkillTable {
    pub cut_id: String,
    pub cut_name: String,
    pub rank_model: SkillRankModel,
    pub skills: Vec<ProjectedSkill>,
}

impl ProjectedSkillTable {
    pub fn find(&self, id: &str) -> Option<&ProjectedSkill> {
        self.skills.iter().find(|skill| skill.id == id)
    }
}

/// Lift a scalar edition rank `r` into 2D `(h, c)` coordinates for `model`.
pub fn lift_rank_for_model(ranks: Rational, model: SkillRankModel) -> SkillCoord {
    match model {
        SkillRankModel::Dnd35QuadFirst => SkillCoord::lift_35(ranks),
        SkillRankModel::Pf1ClassBonus => SkillCoord::lift_pf1(ranks),
    }
}

/// Project a 2D `(h, c)` coordinate back to the scalar rank of `model` (`pi_d`).
pub fn project_rank_for_model(coord: SkillCoord, model: SkillRankModel) -> Rational {
    match model {
        SkillRankModel::Dnd35QuadFirst => coord.project_35(),
        SkillRankModel::Pf1ClassBonus => coord.project_pf1(),
    }
}

/// Fold a chronological sequence of advancement frames (pure or mixed-edition)
/// into a single edition-invariant [`LeafSkillState`].
pub fn fold_skill_frames(frames: &[SkillAdvancementFrame]) -> LeafSkillState {
    let mut state = LeafSkillState::new();
    for frame in frames {
        state.grant_class_skills(frame.class_skills);
        for key in &frame.sub_track_class_skills {
            state.grant_sub_track_class_skill(key.clone());
        }
        for inv in &frame.investments {
            apply_frame_investment(&mut state, frame, inv);
        }
        if frame.rank_model == SkillRankModel::Pf1ClassBonus {
            apply_pf1_mastery_sweep(&mut state);
        }
    }
    state
}

fn apply_frame_investment(
    state: &mut LeafSkillState,
    frame: &SkillAdvancementFrame,
    inv: &FrameSkillInvestment,
) {
    if inv.ranks_added <= Rational::ZERO {
        return;
    }
    if let Some(sub_key) = &inv.sub_track {
        let is_cs = state.granted_class_skills.intersects(inv.mask)
            || state.granted_sub_tracks.contains(sub_key);
        let existing = state
            .sub_track_coords
            .get(sub_key)
            .copied()
            .unwrap_or(SkillCoord::ZERO);
        let updated = advance_skill_coord(
            existing,
            inv.ranks_added,
            frame.character_level,
            frame.rank_model,
            is_cs,
        );
        state.sub_track_coords.insert(sub_key.clone(), updated);
        return;
    }

    let mut bits = inv.mask.bits();
    while bits != 0 {
        let idx = bits.trailing_zeros() as usize;
        bits &= bits - 1;
        let bit_mask = FacetMask::from_bits(1u64 << idx);
        let is_cs = FacetMask::is_class_skill(state.granted_class_skills, bit_mask);
        let existing = state.leaf_coords[idx];
        state.leaf_coords[idx] = advance_skill_coord(
            existing,
            inv.ranks_added,
            frame.character_level,
            frame.rank_model,
            is_cs,
        );
    }
}

/// Update one leaf `(h, c)` coordinate for a single frame's rank addition while
/// conserving total ranks `h + c` and preventing 3.5e/PF1 `+3` double-dipping.
pub fn advance_skill_coord(
    existing: SkillCoord,
    ranks_added: Rational,
    character_level: u32,
    model: SkillRankModel,
    is_class_skill: bool,
) -> SkillCoord {
    let three = Rational::from_integer(3);
    match model {
        SkillRankModel::Dnd35QuadFirst => {
            if character_level <= 1 {
                let total = checked_add_or_keep(existing.project_35(), ranks_added);
                SkillCoord::lift_35(total)
            } else {
                let mut h = existing.h;
                let mut c = checked_add_or_keep(existing.c, ranks_added);
                let level_cap = Rational::from_integer(i64::from(character_level));
                if c > level_cap && h < three {
                    let excess = checked_sub_or_zero(c, level_cap);
                    let headroom = checked_sub_or_zero(three, h);
                    let transfer = if excess < headroom { excess } else { headroom };
                    h = checked_add_or_keep(h, transfer);
                    c = checked_sub_or_zero(c, transfer);
                }
                SkillCoord::new(h, c)
            }
        }
        SkillRankModel::Pf1ClassBonus => {
            let c = checked_add_or_keep(existing.c, ranks_added);
            let h = if is_class_skill && c >= Rational::ONE && existing.h < three {
                three
            } else {
                existing.h
            };
            SkillCoord::new(h, c)
        }
    }
}

fn apply_pf1_mastery_sweep(state: &mut LeafSkillState) {
    let three = Rational::from_integer(3);
    let mut granted = state.granted_class_skills.bits();
    while granted != 0 {
        let idx = granted.trailing_zeros() as usize;
        granted &= granted - 1;
        let coord = &mut state.leaf_coords[idx];
        if coord.c >= Rational::ONE && coord.h < three {
            coord.h = three;
        }
    }
    for (key, coord) in &mut state.sub_track_coords {
        let family_mask = sub_track_family_mask(key.kind);
        let is_cs = state.granted_class_skills.intersects(family_mask)
            || state.granted_sub_tracks.contains(key);
        if is_cs && coord.c >= Rational::ONE && coord.h < three {
            coord.h = three;
        }
    }
}

/// Project `state` and `modifiers` through every skill entry in `cut`.
pub fn project_cut(
    cut: &CutSpec,
    state: &LeafSkillState,
    modifiers: &[SkillModifier],
    ctx: &SkillEvalContext,
) -> ProjectedSkillTable {
    let skills = cut
        .skills
        .iter()
        .map(|entry| project_cut_entry(entry, None, state, modifiers, ctx))
        .collect();
    ProjectedSkillTable {
        cut_id: cut.id.as_str().to_string(),
        cut_name: cut.name.clone(),
        rank_model: ctx.rank_model,
        skills,
    }
}

/// Project a single [`CutSkillEntry`] (with an optional open sub-track specialty)
/// through the 1-cycle [`FacetMask`] lattice and `(h, c)` algebra.
pub fn project_cut_entry(
    entry: &CutSkillEntry,
    specialty: Option<&str>,
    state: &LeafSkillState,
    modifiers: &[SkillModifier],
    ctx: &SkillEvalContext,
) -> ProjectedSkill {
    let sub_track_key = match (entry.sub_track, specialty) {
        (Some(kind), Some(spec)) => Some(OpenSubTrackKey::new(kind, spec)),
        _ => None,
    };
    let is_class_skill = state.is_class_skill(entry, specialty);
    let coord = project_coord_for_entry(
        entry.mask,
        sub_track_key.as_ref(),
        state,
        ctx.rank_model,
        is_class_skill,
    );
    let effective_rank = project_rank_for_model(coord, ctx.rank_model);
    let rank_bonus = coord.effective_rank_bonus();
    let is_trained = effective_rank >= Rational::ONE;
    let is_usable = !entry.trained_only || is_trained;

    let ability_key = entry.key_ability.to_ascii_uppercase();
    let ability_mod = ctx.ability_mods.get(&ability_key).copied().unwrap_or(0);
    let acp_applied = if entry.armor_check_penalty {
        ctx.armor_check_penalty.min(0)
    } else {
        0
    };

    let (unconditional_modifiers, situational_modifiers) =
        classify_skill_modifiers(entry.mask, sub_track_key.as_ref(), modifiers);
    let uncond_pairs: Vec<(Option<&str>, i32)> = unconditional_modifiers
        .iter()
        .map(|m| (m.bonus_type.as_deref(), m.value))
        .collect();
    let unconditional_mod_total = stack_typed_bonuses(&uncond_pairs);

    let total_check_bonus = rank_bonus
        .saturating_add(i64::from(ability_mod))
        .saturating_add(i64::from(acp_applied))
        .saturating_add(i64::from(unconditional_mod_total));

    ProjectedSkill {
        id: entry.id.clone(),
        name: entry.name.clone(),
        mask: entry.mask,
        sub_track: sub_track_key,
        is_class_skill,
        is_trained,
        is_usable,
        coord,
        effective_rank,
        rank_bonus,
        key_ability: ability_key,
        ability_mod,
        armor_check_penalty_applied: acp_applied,
        unconditional_mod_total,
        total_check_bonus,
        unconditional_modifiers,
        situational_modifiers,
    }
}

fn project_coord_for_entry(
    query: FacetMask,
    sub_track: Option<&OpenSubTrackKey>,
    state: &LeafSkillState,
    model: SkillRankModel,
    is_class_skill: bool,
) -> SkillCoord {
    if let Some(key) = sub_track {
        let base = state
            .sub_track_coords
            .get(key)
            .copied()
            .unwrap_or(SkillCoord::ZERO);
        return finalize_coord_for_model(base, model, is_class_skill);
    }
    if query.is_empty() {
        return SkillCoord::ZERO;
    }

    match model {
        SkillRankModel::Dnd35QuadFirst => max_coord_by_35_total(&state.leaf_coords, query),
        SkillRankModel::Pf1ClassBonus => {
            let mut leaf_h = [Rational::ZERO; 64];
            let mut leaf_c = [Rational::ZERO; 64];
            let mut bits = query.bits();
            while bits != 0 {
                let idx = bits.trailing_zeros() as usize;
                bits &= bits - 1;
                leaf_h[idx] = state.leaf_coords[idx].h;
                leaf_c[idx] = state.leaf_coords[idx].c;
            }
            let h_base = FacetMask::effective_rank(&leaf_h, query);
            let c_eff = FacetMask::effective_rank(&leaf_c, query);
            finalize_coord_for_model(SkillCoord::new(h_base, c_eff), model, is_class_skill)
        }
    }
}

fn max_coord_by_35_total(leaf_coords: &[SkillCoord; 64], query: FacetMask) -> SkillCoord {
    let mut bits = query.bits();
    let mut best = SkillCoord::ZERO;
    let mut best_total = Rational::ZERO;
    let mut seen = false;
    while bits != 0 {
        let idx = bits.trailing_zeros() as usize;
        bits &= bits - 1;
        let coord = leaf_coords[idx];
        let total = coord.project_35();
        if !seen
            || total > best_total
            || (total == best_total && coord.c > best.c)
            || (total == best_total && coord.c == best.c && coord.h > best.h)
        {
            best = coord;
            best_total = total;
            seen = true;
        }
    }
    best
}

fn finalize_coord_for_model(
    coord: SkillCoord,
    model: SkillRankModel,
    is_class_skill: bool,
) -> SkillCoord {
    match model {
        SkillRankModel::Dnd35QuadFirst => coord,
        SkillRankModel::Pf1ClassBonus => {
            let three = Rational::from_integer(3);
            let h = if is_class_skill && coord.c >= Rational::ONE && coord.h < three {
                three
            } else {
                coord.h
            };
            SkillCoord::new(h, coord.c)
        }
    }
}

fn classify_skill_modifiers(
    query: FacetMask,
    sub_track: Option<&OpenSubTrackKey>,
    modifiers: &[SkillModifier],
) -> (Vec<SkillModifier>, Vec<SituationalSkillBonus>) {
    let mut unconditional = Vec::new();
    let mut situational = Vec::new();

    for modifier in modifiers {
        if let Some(mod_sub) = &modifier.sub_track {
            if sub_track != Some(mod_sub) {
                continue;
            }
        }
        match FacetMask::classify_modifier(modifier.mask, query) {
            ModifierClassification::Disjoint => {}
            ModifierClassification::Unconditional => {
                unconditional.push(modifier.clone());
            }
            ModifierClassification::Situational(overlap) => {
                let facet_labels = overlap
                    .canonical_names()
                    .into_iter()
                    .map(title_case_facet)
                    .collect();
                situational.push(SituationalSkillBonus {
                    source: modifier.source.clone(),
                    applies_to: overlap,
                    facet_labels,
                    bonus_type: modifier.bonus_type.clone(),
                    value: modifier.value,
                });
            }
        }
    }

    (unconditional, situational)
}

fn stack_typed_bonuses(entries: &[(Option<&str>, i32)]) -> i32 {
    let mut stacking_total = 0i32;
    let mut typed_positive_max: BTreeMap<String, i32> = BTreeMap::new();

    for &(bonus_type, value) in entries {
        if value < 0 {
            stacking_total = stacking_total.saturating_add(value);
            continue;
        }
        let normalized = bonus_type.map(|t| t.trim().to_ascii_lowercase());
        match normalized.as_deref() {
            None | Some("") | Some("untyped") | Some("circumstance") | Some("dodge") => {
                stacking_total = stacking_total.saturating_add(value);
            }
            Some(kind) => {
                let entry = typed_positive_max.entry(kind.to_string()).or_insert(0);
                if value > *entry {
                    *entry = value;
                }
            }
        }
    }

    typed_positive_max
        .values()
        .fold(stacking_total, |acc, &v| acc.saturating_add(v))
}

fn title_case_facet(name: &str) -> String {
    name.split('_')
        .filter(|part| !part.is_empty())
        .map(|part| {
            let mut chars = part.chars();
            match chars.next() {
                Some(first) => {
                    let mut word = first.to_uppercase().to_string();
                    word.push_str(chars.as_str());
                    word
                }
                None => String::new(),
            }
        })
        .collect::<Vec<String>>()
        .join(" ")
}

fn sub_track_family_mask(kind: OpenSubTrackKind) -> FacetMask {
    match kind {
        OpenSubTrackKind::Craft => FacetMask::CRAFT,
        OpenSubTrackKind::Perform => FacetMask::PERFORM,
        OpenSubTrackKind::Profession => FacetMask::PROFESSION,
        OpenSubTrackKind::Knowledge => {
            FacetMask::KNOWLEDGE_ARCANA
                | FacetMask::KNOWLEDGE_DUNGEONEERING
                | FacetMask::KNOWLEDGE_ENGINEERING
                | FacetMask::KNOWLEDGE_GEOGRAPHY
                | FacetMask::KNOWLEDGE_HISTORY
                | FacetMask::KNOWLEDGE_LOCAL
                | FacetMask::KNOWLEDGE_NATURE
                | FacetMask::KNOWLEDGE_NOBILITY
                | FacetMask::KNOWLEDGE_PLANES
                | FacetMask::KNOWLEDGE_RELIGION
                | FacetMask::KNOWLEDGE_PSIONICS
                | FacetMask::KNOWLEDGE_OTHER
        }
    }
}

fn checked_add_or_keep(a: Rational, b: Rational) -> Rational {
    match a.checked_add(b) {
        Some(sum) => sum,
        None => a,
    }
}

fn checked_sub_or_zero(a: Rational, b: Rational) -> Rational {
    match a.checked_sub(b) {
        Some(diff) => diff,
        None => Rational::ZERO,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pcgen_core::coords::CutId;

    fn rat(n: i64, d: i64) -> Rational {
        match Rational::new(n, d) {
            Ok(v) => v,
            Err(err) => panic!("invalid test rational {n}/{d}: {err}"),
        }
    }

    fn skill_entry(
        id: &str,
        name: &str,
        mask: FacetMask,
        ability: &str,
        acp: bool,
        trained_only: bool,
    ) -> CutSkillEntry {
        CutSkillEntry {
            id: id.to_string(),
            name: name.to_string(),
            mask,
            key_ability: ability.to_string(),
            armor_check_penalty: acp,
            trained_only,
            sub_track: None,
        }
    }

    fn sample_cut_30e() -> CutSpec {
        CutSpec {
            id: CutId::new("dnd30"),
            name: "D&D 3.0e".to_string(),
            skills: vec![
                skill_entry("jump", "Jump", FacetMask::JUMP, "STR", true, false),
                skill_entry("scry", "Scry", FacetMask::SCRY, "INT", false, true),
                skill_entry(
                    "innuendo",
                    "Innuendo",
                    FacetMask::INNUENDO,
                    "WIS",
                    false,
                    true,
                ),
                skill_entry("spot", "Spot", FacetMask::SPOT, "WIS", false, false),
                skill_entry("listen", "Listen", FacetMask::LISTEN, "WIS", false, false),
                skill_entry("search", "Search", FacetMask::SEARCH, "INT", false, false),
            ],
        }
    }

    fn sample_cut_35e() -> CutSpec {
        CutSpec {
            id: CutId::new("dnd35"),
            name: "D&D 3.5e".to_string(),
            skills: vec![
                skill_entry("balance", "Balance", FacetMask::BALANCE, "DEX", true, false),
                skill_entry("jump", "Jump", FacetMask::JUMP, "STR", true, false),
                skill_entry("tumble", "Tumble", FacetMask::TUMBLE, "DEX", true, true),
                skill_entry("hide", "Hide", FacetMask::HIDE, "DEX", true, false),
                skill_entry(
                    "move_silently",
                    "Move Silently",
                    FacetMask::MOVE_SILENTLY,
                    "DEX",
                    true,
                    false,
                ),
                skill_entry("spot", "Spot", FacetMask::SPOT, "WIS", false, false),
                skill_entry("listen", "Listen", FacetMask::LISTEN, "WIS", false, false),
                skill_entry("search", "Search", FacetMask::SEARCH, "INT", false, false),
                skill_entry(
                    "escape_artist",
                    "Escape Artist",
                    FacetMask::ESCAPE_ARTIST,
                    "DEX",
                    true,
                    false,
                ),
                skill_entry(
                    "sleight_of_hand",
                    "Sleight of Hand",
                    FacetMask::SLEIGHT_OF_HAND,
                    "DEX",
                    true,
                    true,
                ),
            ],
        }
    }

    fn sample_cut_pf1_core() -> CutSpec {
        CutSpec {
            id: CutId::new("pf1_core"),
            name: "PF1 Core 35".to_string(),
            skills: vec![
                skill_entry(
                    "acrobatics",
                    "Acrobatics",
                    FacetMask::ACROBATICS,
                    "DEX",
                    true,
                    false,
                ),
                skill_entry("stealth", "Stealth", FacetMask::STEALTH, "DEX", true, false),
                skill_entry(
                    "perception",
                    "Perception",
                    FacetMask::PERCEPTION,
                    "WIS",
                    false,
                    false,
                ),
                skill_entry(
                    "escape_artist",
                    "Escape Artist",
                    FacetMask::ESCAPE_ARTIST,
                    "DEX",
                    true,
                    false,
                ),
                skill_entry(
                    "disable_device",
                    "Disable Device",
                    FacetMask::PF1_DISABLE_DEVICE,
                    "DEX",
                    true,
                    true,
                ),
            ],
        }
    }

    fn sample_cut_pf1_unchained_12() -> CutSpec {
        CutSpec {
            id: CutId::new("pf1_unchained"),
            name: "PF1 Unchained 12".to_string(),
            skills: vec![
                skill_entry(
                    "acrobatics",
                    "Acrobatics",
                    FacetMask::ACROBATICS | FacetMask::FLY,
                    "DEX",
                    true,
                    false,
                ),
                skill_entry(
                    "athletics",
                    "Athletics",
                    FacetMask::CLIMB | FacetMask::SWIM,
                    "STR",
                    true,
                    false,
                ),
                skill_entry(
                    "finesse",
                    "Finesse",
                    FacetMask::ESCAPE_ARTIST
                        | FacetMask::SLEIGHT_OF_HAND
                        | FacetMask::DISABLE_DEVICE
                        | FacetMask::OPEN_LOCK,
                    "DEX",
                    true,
                    false,
                ),
                skill_entry(
                    "perception",
                    "Perception",
                    FacetMask::PERCEPTION,
                    "WIS",
                    false,
                    false,
                ),
                skill_entry("stealth", "Stealth", FacetMask::STEALTH, "DEX", true, false),
            ],
        }
    }

    #[test]
    fn exact_round_trip_property_across_both_rank_models() {
        let test_ranks = [
            rat(1, 2),
            rat(1, 1),
            rat(2, 1),
            rat(3, 1),
            rat(4, 1),
            rat(5, 1),
            rat(8, 1),
        ];

        for model in [
            SkillRankModel::Dnd35QuadFirst,
            SkillRankModel::Pf1ClassBonus,
        ] {
            for r in test_ranks {
                let lifted = lift_rank_for_model(r, model);
                let projected = project_rank_for_model(lifted, model);
                assert_eq!(
                    projected, r,
                    "pi_d(Lift_d({r})) must equal {r} under {model:?}"
                );
                let expected_bonus = match lifted.h.checked_add(lifted.c) {
                    Some(sum) => sum.floor(),
                    None => panic!("unexpected overflow for test coord"),
                };
                assert_eq!(lifted.effective_rank_bonus(), expected_bonus);
            }
        }
    }

    #[test]
    fn ring_of_jumping_projects_unconditional_in_35e_and_situational_in_pf1_and_unchained() {
        let mut state = LeafSkillState::new();
        state.grant_class_skills(FacetMask::JUMP | FacetMask::SPOT);
        state.set_lifted_rank(FacetMask::JUMP, rat(5, 1), SkillRankModel::Dnd35QuadFirst);
        state.set_lifted_rank(FacetMask::SPOT, rat(4, 1), SkillRankModel::Dnd35QuadFirst);

        let modifiers = vec![
            SkillModifier::new(
                "Ring of Jumping",
                FacetMask::JUMP,
                Some("competence".to_string()),
                5,
            ),
            SkillModifier::new(
                "Keen Senses",
                FacetMask::PERCEPTION,
                Some("racial".to_string()),
                2,
            ),
        ];

        let mut ability_mods = BTreeMap::new();
        ability_mods.insert("STR".to_string(), 2);
        ability_mods.insert("DEX".to_string(), 3);
        ability_mods.insert("WIS".to_string(), 1);

        // 3.0e / 3.5e projection: Ring of Jumping is unconditional on Jump; Keen Senses applies to Spot/Listen/Search
        let ctx_35 = SkillEvalContext {
            rank_model: SkillRankModel::Dnd35QuadFirst,
            ability_mods: ability_mods.clone(),
            armor_check_penalty: -1,
        };
        let table_30 = project_cut(&sample_cut_30e(), &state, &modifiers, &ctx_35);
        let jump_30 = match table_30.find("jump") {
            Some(s) => s,
            None => panic!("expected jump in 3.0e cut"),
        };
        assert_eq!(jump_30.unconditional_mod_total, 5);
        assert!(jump_30.situational_modifiers.is_empty());
        assert_eq!(jump_30.total_check_bonus, 5 + 2 - 1 + 5);

        let table_35 = project_cut(&sample_cut_35e(), &state, &modifiers, &ctx_35);
        let jump_35 = match table_35.find("jump") {
            Some(s) => s,
            None => panic!("expected jump in 3.5e cut"),
        };
        assert!(jump_35.is_class_skill);
        assert_eq!(jump_35.effective_rank, rat(5, 1));
        assert_eq!(jump_35.unconditional_mod_total, 5);
        assert!(jump_35.situational_modifiers.is_empty());
        let spot_35 = match table_35.find("spot") {
            Some(s) => s,
            None => panic!("expected spot in 3.5e cut"),
        };
        assert_eq!(spot_35.unconditional_mod_total, 2);

        // PF1 Core 35 projection: Ring of Jumping becomes Acrobatics [Jump +5]
        let ctx_pf1 = SkillEvalContext {
            rank_model: SkillRankModel::Pf1ClassBonus,
            ability_mods,
            armor_check_penalty: -1,
        };
        let table_pf1 = project_cut(&sample_cut_pf1_core(), &state, &modifiers, &ctx_pf1);
        let acro_pf1 = match table_pf1.find("acrobatics") {
            Some(s) => s,
            None => panic!("expected acrobatics in PF1 Core cut"),
        };
        assert!(acro_pf1.is_class_skill);
        assert_eq!(acro_pf1.effective_rank, rat(2, 1));
        assert_eq!(acro_pf1.rank_bonus, 5); // h=3 + c=2 = 5!
        assert_eq!(acro_pf1.unconditional_mod_total, 0);
        assert_eq!(acro_pf1.situational_modifiers.len(), 1);
        assert_eq!(
            acro_pf1.situational_modifiers[0].applies_to,
            FacetMask::JUMP
        );
        assert_eq!(acro_pf1.display_label(), "Acrobatics [Jump +5]");
        assert_eq!(acro_pf1.total_check_bonus, 5 + 3 - 1);
        assert_eq!(acro_pf1.total_for_facet(FacetMask::JUMP), 5 + 3 - 1 + 5);
        assert_eq!(acro_pf1.total_for_facet(FacetMask::TUMBLE), 5 + 3 - 1);

        // Perception gets Keen Senses +2 ONCE (no double-stacking across Spot/Listen/Search)
        let perc_pf1 = match table_pf1.find("perception") {
            Some(s) => s,
            None => panic!("expected perception in PF1 Core cut"),
        };
        assert_eq!(perc_pf1.unconditional_mod_total, 2);
        assert_eq!(perc_pf1.rank_bonus, 4); // 3.5e 4 ranks -> (3, 1) -> bonus 4

        // PF1 Unchained 12 projection: still situational Jump +5 inside Acrobatics
        let table_unchained =
            project_cut(&sample_cut_pf1_unchained_12(), &state, &modifiers, &ctx_pf1);
        let acro_u = match table_unchained.find("acrobatics") {
            Some(s) => s,
            None => panic!("expected acrobatics in PF1 Unchained cut"),
        };
        assert_eq!(acro_u.display_label(), "Acrobatics [Jump +5]");
    }

    #[test]
    fn non_nested_overlapping_synthetic_cuts_project_losslessly() {
        // Cut A (PF1 Unchained-style): Acrobatics={BALANCE|JUMP|TUMBLE|FLY}, Finesse={ESCAPE_ARTIST|SLEIGHT_OF_HAND|DISABLE_DEVICE|OPEN_LOCK}
        // Synthetic Cut B (non-nested overlapping with Cut A):
        //   Agility = {BALANCE|JUMP|TUMBLE|ESCAPE_ARTIST}  (pulls ESCAPE_ARTIST out of Finesse!)
        //   ManualDexterity = {SLEIGHT_OF_HAND|DISABLE_DEVICE|OPEN_LOCK}
        let synthetic_overlap = CutSpec {
            id: CutId::new("synthetic_overlapping_cut"),
            name: "Synthetic Overlapping Cut".to_string(),
            skills: vec![
                skill_entry(
                    "agility",
                    "Agility",
                    FacetMask::BALANCE
                        | FacetMask::JUMP
                        | FacetMask::TUMBLE
                        | FacetMask::ESCAPE_ARTIST,
                    "DEX",
                    true,
                    false,
                ),
                skill_entry(
                    "manual_dexterity",
                    "Manual Dexterity",
                    FacetMask::SLEIGHT_OF_HAND | FacetMask::DISABLE_DEVICE | FacetMask::OPEN_LOCK,
                    "DEX",
                    true,
                    true,
                ),
            ],
        };

        let mut state = LeafSkillState::new();
        state.grant_class_skills(FacetMask::ESCAPE_ARTIST);
        state.set_leaf_coord(
            FacetMask::ESCAPE_ARTIST,
            SkillCoord::from_pf1_trained(rat(4, 1), true),
        );
        state.set_leaf_coord(
            FacetMask::SLEIGHT_OF_HAND,
            SkillCoord::from_pf1_trained(rat(2, 1), false),
        );

        let modifiers = vec![
            SkillModifier::new(
                "Slippery Boots",
                FacetMask::ESCAPE_ARTIST,
                Some("competence".to_string()),
                3,
            ),
            SkillModifier::new(
                "General Agility Cloak",
                FacetMask::BALANCE | FacetMask::JUMP | FacetMask::TUMBLE | FacetMask::ESCAPE_ARTIST,
                Some("competence".to_string()),
                2,
            ),
        ];

        let ctx = SkillEvalContext {
            rank_model: SkillRankModel::Pf1ClassBonus,
            ability_mods: BTreeMap::from([("DEX".to_string(), 4)]),
            armor_check_penalty: 0,
        };

        // Under PF1 Unchained 12: ESCAPE_ARTIST lives inside Finesse
        let table_a = project_cut(&sample_cut_pf1_unchained_12(), &state, &modifiers, &ctx);
        let finesse_a = match table_a.find("finesse") {
            Some(s) => s,
            None => panic!("expected finesse"),
        };
        assert!(finesse_a.is_class_skill);
        assert_eq!(finesse_a.effective_rank, rat(4, 1));
        assert_eq!(finesse_a.rank_bonus, 7);
        assert_eq!(finesse_a.situational_modifiers.len(), 2);

        // Under Synthetic Overlapping Cut B: ESCAPE_ARTIST lives inside Agility,
        // while Manual Dexterity retains SLEIGHT_OF_HAND (untrained class skill, 2 ranks -> +2).
        let table_b = project_cut(&synthetic_overlap, &state, &modifiers, &ctx);
        let agility_b = match table_b.find("agility") {
            Some(s) => s,
            None => panic!("expected agility"),
        };
        assert!(agility_b.is_class_skill);
        assert_eq!(agility_b.effective_rank, rat(4, 1));
        assert_eq!(agility_b.rank_bonus, 7);
        // General Agility Cloak (+2 competence) is unconditional on Agility;
        // Slippery Boots (+3 competence) is situational on Escape Artist.
        assert_eq!(agility_b.unconditional_mod_total, 2);
        assert_eq!(agility_b.total_check_bonus, 7 + 4 + 2);
        assert_eq!(agility_b.display_label(), "Agility [Escape Artist +3]");
        // Rolling an Escape Artist check resolves competence stacking: max(+2, +3) = +3 (NOT +5)!
        assert_eq!(
            agility_b.total_for_facet(FacetMask::ESCAPE_ARTIST),
            7 + 4 + 3
        );

        let manual_b = match table_b.find("manual_dexterity") {
            Some(s) => s,
            None => panic!("expected manual_dexterity"),
        };
        assert!(!manual_b.is_class_skill);
        assert_eq!(manual_b.effective_rank, rat(2, 1));
        assert_eq!(manual_b.rank_bonus, 2);
        assert!(manual_b.situational_modifiers.is_empty());
    }

    #[test]
    fn mixed_edition_per_frame_fold_prevents_class_skill_double_dipping() {
        // Level 1: 3.5e Warblade (4 ranks in Jump -> h=3, c=1)
        // Level 2: PF1 Rogue (+1 rank in Acrobatics/Jump, class skill -> c=2, h stays 3 — NO +6!)
        // Level 3: 3.5e Warblade (+1 rank in Jump -> c=3, h=3 -> bonus 6 == 3.5e 6 ranks == PF1 3 ranks + 3!)
        let frames = vec![
            SkillAdvancementFrame {
                character_level: 1,
                rank_model: SkillRankModel::Dnd35QuadFirst,
                class_skills: FacetMask::JUMP | FacetMask::TUMBLE,
                sub_track_class_skills: Vec::new(),
                investments: vec![FrameSkillInvestment {
                    mask: FacetMask::JUMP,
                    sub_track: None,
                    ranks_added: rat(4, 1),
                }],
            },
            SkillAdvancementFrame {
                character_level: 2,
                rank_model: SkillRankModel::Pf1ClassBonus,
                class_skills: FacetMask::ACROBATICS | FacetMask::STEALTH,
                sub_track_class_skills: Vec::new(),
                investments: vec![FrameSkillInvestment {
                    mask: FacetMask::JUMP,
                    sub_track: None,
                    ranks_added: rat(1, 1),
                }],
            },
            SkillAdvancementFrame {
                character_level: 3,
                rank_model: SkillRankModel::Dnd35QuadFirst,
                class_skills: FacetMask::JUMP,
                sub_track_class_skills: Vec::new(),
                investments: vec![FrameSkillInvestment {
                    mask: FacetMask::JUMP,
                    sub_track: None,
                    ranks_added: rat(1, 1),
                }],
            },
        ];

        let state = fold_skill_frames(&frames);
        let jump_coord = state.leaf_coord(FacetMask::JUMP);
        assert_eq!(jump_coord, SkillCoord::new(rat(3, 1), rat(3, 1)));
        assert_eq!(jump_coord.project_35(), rat(6, 1));
        assert_eq!(jump_coord.project_pf1(), rat(3, 1));
        assert_eq!(jump_coord.effective_rank_bonus(), 6);

        // Verify both 3.5e and PF1 sheet projections give the identical universal check bonus 6
        let ctx_35 = SkillEvalContext {
            rank_model: SkillRankModel::Dnd35QuadFirst,
            ability_mods: BTreeMap::new(),
            armor_check_penalty: 0,
        };
        let ctx_pf1 = SkillEvalContext {
            rank_model: SkillRankModel::Pf1ClassBonus,
            ability_mods: BTreeMap::new(),
            armor_check_penalty: 0,
        };
        let t35 = project_cut(&sample_cut_35e(), &state, &[], &ctx_35);
        let tpf1 = project_cut(&sample_cut_pf1_core(), &state, &[], &ctx_pf1);
        let j35 = match t35.find("jump") {
            Some(s) => s,
            None => panic!("expected jump"),
        };
        let apf1 = match tpf1.find("acrobatics") {
            Some(s) => s,
            None => panic!("expected acrobatics"),
        };
        assert_eq!(j35.total_check_bonus, 6);
        assert_eq!(apf1.total_check_bonus, 6);
        assert_eq!(j35.effective_rank, rat(6, 1));
        assert_eq!(apf1.effective_rank, rat(3, 1));
    }

    #[test]
    fn open_sub_track_isolation_and_trained_only_guard() {
        let craft_entry = CutSkillEntry {
            id: "craft".to_string(),
            name: "Craft".to_string(),
            mask: FacetMask::CRAFT,
            key_ability: "INT".to_string(),
            armor_check_penalty: false,
            trained_only: false,
            sub_track: Some(OpenSubTrackKind::Craft),
        };
        let alchemy = OpenSubTrackKey::new(OpenSubTrackKind::Craft, "Alchemy");
        let weapons = OpenSubTrackKey::new(OpenSubTrackKind::Craft, "Weapons");

        let mut state = LeafSkillState::new();
        state.grant_sub_track_class_skill(alchemy.clone());
        state.set_sub_track_coord(
            alchemy.clone(),
            SkillCoord::from_pf1_trained(rat(3, 1), true),
        );

        let mods = vec![SkillModifier {
            source: "Alchemist's Lab".to_string(),
            mask: FacetMask::CRAFT,
            sub_track: Some(alchemy.clone()),
            bonus_type: Some("circumstance".to_string()),
            value: 2,
        }];
        let ctx = SkillEvalContext {
            rank_model: SkillRankModel::Pf1ClassBonus,
            ability_mods: BTreeMap::from([("INT".to_string(), 3)]),
            armor_check_penalty: 0,
        };

        let proj_alch = project_cut_entry(&craft_entry, Some("Alchemy"), &state, &mods, &ctx);
        let proj_weap = project_cut_entry(&craft_entry, Some("Weapons"), &state, &mods, &ctx);

        assert!(proj_alch.is_class_skill);
        assert_eq!(proj_alch.rank_bonus, 6);
        assert_eq!(proj_alch.unconditional_mod_total, 2);
        assert_eq!(proj_alch.total_check_bonus, 11);

        assert!(!proj_weap.is_class_skill);
        assert_eq!(proj_weap.rank_bonus, 0);
        assert_eq!(proj_weap.unconditional_mod_total, 0);
        assert_eq!(proj_weap.total_check_bonus, 3);
        assert_eq!(proj_weap.sub_track, Some(weapons));

        // Trained-only skill with 0.5 rank is NOT usable
        let mut half_state = LeafSkillState::new();
        half_state.set_lifted_rank(FacetMask::TUMBLE, rat(1, 2), SkillRankModel::Dnd35QuadFirst);
        let tumble_entry = skill_entry("tumble", "Tumble", FacetMask::TUMBLE, "DEX", true, true);
        let ctx_35 = SkillEvalContext {
            rank_model: SkillRankModel::Dnd35QuadFirst,
            ability_mods: BTreeMap::new(),
            armor_check_penalty: 0,
        };
        let proj_tumble = project_cut_entry(&tumble_entry, None, &half_state, &[], &ctx_35);
        assert!(!proj_tumble.is_trained);
        assert!(!proj_tumble.is_usable);
        assert_eq!(proj_tumble.rank_bonus, 0);

        // LeafSkillState sparse serde round-trip preserves all bits and sub-tracks losslessly
        let encoded = match serde_json::to_string(&state) {
            Ok(json) => json,
            Err(err) => panic!("LeafSkillState serialize failed: {err}"),
        };
        let decoded: LeafSkillState = match serde_json::from_str(&encoded) {
            Ok(val) => val,
            Err(err) => panic!("LeafSkillState deserialize failed: {err}"),
        };
        assert_eq!(decoded, state);
    }
}
