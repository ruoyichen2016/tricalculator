//! Archetype / substitution replacement definitions.

use crate::rules::Effect;
use serde::{Deserialize, Serialize};

/// Normalized comparison key for a class feature name.
///
/// PCGen writes the same feature in several shapes (`Fighter Bonus Feat` in a
/// `REPLACES` tag vs. `Fighter ~ Bonus Feats` in the class progression), so
/// matching has to ignore case, spaces, underscores, hyphens and parentheses.
pub fn feature_match_key(value: &str) -> String {
    value
        .chars()
        .filter(|character| {
            !character.is_whitespace() && !matches!(character, '_' | '-' | '(' | ')' | '\'')
        })
        .flat_map(char::to_lowercase)
        .collect()
}

/// Display name of a class feature line.
///
/// A progression entry looks like
/// `Fighter Class Feature|AUTOMATIC|Fighter ~ Bonus Feats|!PREABILITY:1,...`.
/// The name is the last `|`-segment that is not a `!PRE...` predicate, minus
/// the `Class ~ ` owner prefix (`Wizard ~ Familiar` -> `Familiar`).
pub fn feature_name(line: &str) -> String {
    let segment = line
        .split('|')
        .rev()
        .map(str::trim)
        .find(|segment| !segment.is_empty() && !segment.starts_with('!'))
        .unwrap_or_else(|| line.trim());
    // `Class ~ Feature` (PCGen's owner prefix).  Only strip a short owner so a
    // feature whose name legitimately contains `~` is left intact.
    if let Some((owner, feature)) = segment.split_once('~') {
        if owner.trim().chars().count() <= 24 && !feature.trim().is_empty() {
            return feature.trim().to_string();
        }
    }
    segment.to_string()
}

/// The class a feature line belongs to, as written in its `Class ~ Feature`
/// segment.  Empty when the line carries no owner prefix.
pub fn line_owner(line: &str) -> &str {
    let segment = line
        .split('|')
        .rev()
        .map(str::trim)
        .find(|segment| !segment.is_empty() && !segment.starts_with('!'))
        .unwrap_or("");
    match segment.split_once('~') {
        Some((owner, feature))
            if owner.trim().chars().count() <= 24 && !feature.trim().is_empty() =>
        {
            owner.trim()
        }
        _ => "",
    }
}

/// `TYPE:` sub-tags declared on a feature line (`!PREABILITY:...,TYPE.FighterBonusFeat`).
fn feature_type_tags(line: &str) -> Vec<String> {
    let mut tags = Vec::new();
    for segment in line.split([',', '|']) {
        let segment = segment.trim();
        let Some(rest) = segment
            .strip_prefix("TYPE.")
            .or_else(|| segment.strip_prefix("type."))
        else {
            continue;
        };
        if !rest.is_empty() {
            tags.push(rest.to_ascii_lowercase());
        }
    }
    tags
}

/// A single `REPLACES:` target.
///
/// Two addressing forms are accepted:
///
/// * `TYPE=FighterBonusFeat` — match the ACF type tag PCGen itself uses to mark
///   a feature as replaceable.  This is the stable anchor: it survives display
///   name changes in the dataset.
/// * anything else — match the feature's display name, compared through
///   [`feature_match_key`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReplaceTarget {
    /// `TYPE=<tag>`
    TypeTag(String),
    /// A feature display name.
    Name(String),
}

impl ReplaceTarget {
    pub fn parse(raw: &str) -> Self {
        let raw = raw.trim();
        if let Some(tag) = raw
            .strip_prefix("TYPE=")
            .or_else(|| raw.strip_prefix("type="))
        {
            return Self::TypeTag(tag.trim().to_ascii_lowercase());
        }
        Self::Name(raw.to_string())
    }

    /// True when `line` is the feature this target refers to.
    pub fn matches_feature_line(&self, line: &str) -> bool {
        match self {
            Self::TypeTag(wanted) => feature_type_tags(line)
                .iter()
                .any(|tag| tag.eq_ignore_ascii_case(wanted)),
            Self::Name(wanted) => {
                let wanted = feature_match_key(&feature_name(wanted));
                if wanted.is_empty() {
                    return false;
                }
                let actual = feature_match_key(&feature_name(line));
                // A `REPLACES` name may carry the class as a plain prefix
                // (`Fighter Bonus Feat`) where the progression writes
                // `Fighter ~ Bonus Feats`; accept the target with or without
                // the line's owner prefix.
                names_match(&wanted, &actual) || names_match(&strip_owner(&wanted, line), &actual)
            }
        }
    }

    /// True when `feature` (a bare name) is the feature this target refers to.
    pub fn matches_feature_name(&self, feature: &str) -> bool {
        match self {
            Self::TypeTag(_) => false,
            Self::Name(wanted) => names_match(
                &feature_match_key(&feature_name(wanted)),
                &feature_match_key(feature),
            ),
        }
    }
}

/// Compare two normalized feature keys, tolerating PCGen's plural drift
/// (`bonusfeat` vs `bonusfeats`).
fn names_match(left: &str, right: &str) -> bool {
    !left.is_empty() && !right.is_empty() && (left == right || singular(left) == singular(right))
}

/// Strip the class name a feature line belongs to when a `REPLACES` target
/// carries it as a plain prefix (`Fighter Bonus Feat` -> `Bonus Feat`).
fn strip_owner(key: &str, line: &str) -> String {
    let owner = feature_match_key(line_owner(line));
    if owner.is_empty() {
        return key.to_string();
    }
    key.strip_prefix(&owner).unwrap_or(key).to_string()
}

/// Drop a trailing plural `s` so `bonusfeat` and `bonusfeats` compare equal.
fn singular(key: &str) -> &str {
    key.strip_suffix('s')
        .filter(|rest| !rest.is_empty())
        .unwrap_or(key)
}

/// A feature a variant grants, optionally from a given class level.
///
/// PCGen encodes the level of a granted feature inside the `ABILITY:` value
/// with a `PRECLASS` guard, e.g.
///
/// ```text
/// ABILITY:Special Ability|AUTOMATIC|Dancing Blade ~ Panache and Deeds|PRECLASS:1,Fighter=2
/// ```
///
/// The `GRANTS:` tag used by this project's extension mirrors that convention
/// so level information survives the import:
///
/// ```text
/// GRANTS:Weapon Training|PRECLASS:1,Fighter=5
/// ```
///
/// A grant without a `PRECLASS` guard applies from class level 1.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GrantedFeature {
    /// Feature name as it should appear in the feature list.
    pub name: String,
    /// Class level the feature is gained at; `None` means level 1.
    pub level: Option<u32>,
    /// Class the guard names, when one was given.
    pub class_id: Option<String>,
}

impl GrantedFeature {
    pub fn parse(raw: &str) -> Self {
        let mut parts = raw.split('|').map(str::trim);
        let name = parts.next().unwrap_or_default().trim().to_string();
        let mut level = None;
        let mut class_id = None;
        for part in parts {
            let Some(rest) = strip_preclass(part) else {
                continue;
            };
            // `PRECLASS:1,Fighter=5` -> a count, then `Class=level` pairs.
            // A guard may also carry a bare level (`PRECLASS:1,5`) when the
            // generator has no class name to hand; accept both rather than
            // silently dropping the level.
            for entry in rest.split(',') {
                let entry = entry.trim();
                if entry.is_empty() {
                    continue;
                }
                match entry.split_once('=') {
                    Some((class, value)) => {
                        let class = class.trim();
                        if class.is_empty() {
                            continue;
                        }
                        if let Ok(parsed) = value.trim().parse::<u32>() {
                            level = Some(level.map_or(parsed, |current: u32| current.max(parsed)));
                            class_id = Some(class.to_string());
                        }
                    }
                    None => {
                        // The leading count (`1`) is not a level, so only take a
                        // bare number once a class or a prior level is known...
                        // which it never is here, so treat the last bare number
                        // as the level.
                        if let Ok(parsed) = entry.parse::<u32>() {
                            level = Some(level.map_or(parsed, |current: u32| current.max(parsed)));
                        }
                    }
                }
            }
        }
        Self {
            name,
            level,
            class_id,
        }
    }

    /// True when the feature is available at `class_level`.
    pub fn applies_at(&self, class_level: u32) -> bool {
        self.level.is_none_or(|level| class_level >= level)
    }
}

/// Strip the `PRECLASS:` / `!PRECLASS:` prefix from a tag fragment.
fn strip_preclass(part: &str) -> Option<&str> {
    let part = part.trim();
    let part = part.strip_prefix('!').unwrap_or(part);
    let rest = part
        .strip_prefix("PRECLASS:")
        .or_else(|| part.strip_prefix("preclass:"))?;
    Some(rest.trim())
}

/// A typed replacement rule for an archetype or substitution level.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct VariantDefinition {
    pub id: String,
    pub name: String,
    /// Class this variant applies to, if restricted.
    #[serde(default)]
    pub applies_to: Option<String>,
    /// Feature names removed from the base class.
    #[serde(default)]
    pub replaces: Vec<String>,
    /// Feature names granted by the variant.
    #[serde(default)]
    pub grants: Vec<String>,
    /// Additional class skills granted by the variant.
    #[serde(default)]
    pub class_skills: Vec<String>,
    /// Raw `BONUS:` tags carried by the variant.
    #[serde(default)]
    pub bonus_tags: Vec<String>,
    /// Lowered effects carried by the variant.
    #[serde(default)]
    pub effects: Vec<Effect>,
    /// True when `ADD:SPELLCASTER` advances an existing spellcasting track.
    #[serde(default)]
    pub spellcaster_advance: bool,
    /// Variant kind (`"class_variant"`, `"acf"`, `"substitution"`, `"edition_variant"`).
    #[serde(default)]
    pub kind: Option<String>,
    /// Human-readable summary of the variant.
    #[serde(default)]
    pub summary: String,
    /// Hit die size override (e.g. `6` for Cloistered Cleric d6).
    #[serde(default)]
    pub override_hit_die: Option<u32>,
    /// Attack progression override (e.g. `Half` for Cloistered Cleric).
    #[serde(default)]
    pub override_attack: Option<crate::domain::AttackProgression>,
    /// Skill points per level override (e.g. `6` for Cloistered Cleric, `4` for Thug).
    #[serde(default)]
    pub override_skill_points: Option<u32>,
}

impl VariantDefinition {
    pub fn new(id: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            applies_to: None,
            replaces: Vec::new(),
            grants: Vec::new(),
            class_skills: Vec::new(),
            bonus_tags: Vec::new(),
            effects: Vec::new(),
            spellcaster_advance: false,
            kind: None,
            summary: String::new(),
            override_hit_die: None,
            override_attack: None,
            override_skill_points: None,
        }
    }

    /// The `REPLACES:` entries parsed into addressable targets.
    pub fn replace_targets(&self) -> Vec<ReplaceTarget> {
        self.replaces
            .iter()
            .map(|entry| ReplaceTarget::parse(entry))
            .collect()
    }

    /// The `GRANTS:` entries parsed into level-scoped grants.
    pub fn grant_entries(&self) -> Vec<GrantedFeature> {
        self.grants
            .iter()
            .map(|entry| GrantedFeature::parse(entry))
            .collect()
    }

    /// Feature names this variant grants at or below `class_level`.
    ///
    /// A grant with no level applies from class level 1, matching PCGen, where
    /// an `ABILITY:` tag without a `PRECLASS` guard is unconditional.
    pub fn grants_at_level(&self, class_level: u32) -> Vec<String> {
        self.grant_entries()
            .into_iter()
            .filter(|grant| grant.applies_at(class_level))
            .map(|grant| grant.name)
            .collect()
    }

    /// True when `line` is one of the features this variant replaces.
    pub fn replaces_feature_line(&self, line: &str) -> bool {
        self.replace_targets()
            .iter()
            .any(|target| target.matches_feature_line(line))
    }

    /// True when `REPLACES` has at least one target that a caller can resolve.
    pub fn replaces_are_addressable(&self) -> bool {
        !self.replaces.is_empty()
    }

    /// Apply this variant to a class's features up to `class_level`.
    ///
    /// `REPLACES` removes the addressed feature lines; `GRANTS` appends the
    /// features whose level has been reached.  Use this instead of
    /// [`Self::apply_to_features`] whenever the class level is known, so a
    /// feature PF grants at 5th level does not appear at 1st.
    pub fn apply_to_features_at_level(&self, base: Vec<String>, class_level: u32) -> Vec<String> {
        let mut features = self.remove_replaced(base);
        features.extend(self.grants_at_level(class_level));
        features
    }

    /// `REPLACES` only, ignoring grants.
    fn remove_replaced(&self, base: Vec<String>) -> Vec<String> {
        if self.replaces.is_empty() {
            return base;
        }
        let targets = self.replace_targets();
        base.into_iter()
            .filter(|feature| {
                !targets.iter().any(|target| {
                    target.matches_feature_line(feature) || target.matches_feature_name(feature)
                })
            })
            .collect()
    }

    /// Apply this variant treating every grant as available.
    ///
    /// Level-blind: it is the right call only when the class level is unknown
    /// (there is no level to compare against).  Prefer
    /// [`Self::apply_to_features_at_level`].
    pub fn apply_to_features(&self, base: Vec<String>) -> Vec<String> {
        let mut features = self.remove_replaced(base);
        features.extend(self.grants.iter().cloned());
        features
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The exact shape RSRD emits for a Fighter class feature.
    const FIGHTER_BONUS_FEATS: &str = "Fighter Class Feature|AUTOMATIC|Fighter ~ Bonus Feats|!PREABILITY:1,CATEGORY=ACF,TYPE.FighterBonusFeat,TYPE.FighterBonusFeats";
    const WIZARD_FAMILIAR: &str = "Wizard Class Feature|AUTOMATIC|Wizard ~ Familiar|!PREABILITY:1,CATEGORY=ACF,TYPE.WizardFamiliar,TYPE.WizardSummonFamiliar";

    #[test]
    fn feature_name_strips_owner_prefix_and_predicate() {
        assert_eq!(feature_name(FIGHTER_BONUS_FEATS), "Bonus Feats");
        assert_eq!(feature_name(WIZARD_FAMILIAR), "Familiar");
        assert_eq!(feature_name("Bravery"), "Bravery");
        // A name containing `~` without a short owner prefix is untouched.
        assert_eq!(
            feature_name("Some very long descriptive name ~ x"),
            "Some very long descriptive name ~ x"
        );
    }

    #[test]
    fn match_key_ignores_spacing_and_punctuation() {
        assert_eq!(feature_match_key("Fighter Bonus Feat"), "fighterbonusfeat");
        assert_eq!(
            feature_match_key("fighter_bonus-feats"),
            "fighterbonusfeats"
        );
        assert_eq!(
            feature_match_key("Armor Proficiency (Light)"),
            "armorproficiencylight"
        );
    }

    #[test]
    fn type_address_matches_the_acf_anchor() {
        let target = ReplaceTarget::parse("TYPE=FighterBonusFeat");
        assert!(target.matches_feature_line(FIGHTER_BONUS_FEATS));
        assert!(!target.matches_feature_line(WIZARD_FAMILIAR));
    }

    #[test]
    fn name_address_matches_the_owner_stripped_name() {
        // `Fighter Bonus Feat` (tag spelling) must hit `Fighter ~ Bonus Feats`.
        let target = ReplaceTarget::parse("Fighter Bonus Feat");
        assert!(target.matches_feature_line(FIGHTER_BONUS_FEATS));
        assert!(!target.matches_feature_line(WIZARD_FAMILIAR));
    }

    #[test]
    fn variant_replaces_and_grants_features() {
        let variant = VariantDefinition {
            id: "two-handed-fighter".to_string(),
            name: "Two-Handed Fighter".to_string(),
            applies_to: Some("Fighter".to_string()),
            replaces: vec!["Bravery".to_string()],
            grants: vec!["Shattering Strike".to_string()],
            class_skills: vec!["Intimidate".to_string()],
            ..VariantDefinition::default()
        };
        let features =
            variant.apply_to_features(vec!["Bravery".to_string(), "Armor Training".to_string()]);
        assert!(!features.iter().any(|feature| feature == "Bravery"));
        assert!(features
            .iter()
            .any(|feature| feature == "Shattering Strike"));
        assert!(features.iter().any(|feature| feature == "Armor Training"));
    }

    #[test]
    fn variant_removes_a_real_progression_line() {
        // Regression: a bare display name never matched the structured line, so
        // `REPLACES` silently removed nothing.
        let variant = VariantDefinition {
            id: "weapon-master".to_string(),
            name: "Weapon Master".to_string(),
            applies_to: Some("Fighter".to_string()),
            replaces: vec!["TYPE=FighterBonusFeat".to_string()],
            grants: vec!["Weapon Training".to_string()],
            ..VariantDefinition::default()
        };
        let kept = "Fighter Class Feature|AUTOMATIC|Fighter ~ Weapon and Armor Proficiency";
        let after =
            variant.apply_to_features(vec![FIGHTER_BONUS_FEATS.to_string(), kept.to_string()]);

        assert!(
            !after.iter().any(|line| line.contains("Bonus Feats")),
            "the replaced feature survived: {after:?}"
        );
        assert!(
            after
                .iter()
                .any(|line| line.contains("Weapon and Armor Proficiency")),
            "an unrelated feature was removed: {after:?}"
        );
        assert!(after.iter().any(|line| line == "Weapon Training"));
    }

    #[test]
    fn unaddressable_replace_target_matches_nothing() {
        // A typo'd target must not accidentally match a feature.
        let target = ReplaceTarget::parse("Nonexistent Feature");
        assert!(!target.matches_feature_line(FIGHTER_BONUS_FEATS));
        assert!(!target.matches_feature_line(WIZARD_FAMILIAR));
    }
}
