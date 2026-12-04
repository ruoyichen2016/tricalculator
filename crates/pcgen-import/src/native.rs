//! Editable native rule database. Only the base campaign crosses the LST boundary.
//! Native definitions lower directly to the same runtime model as imported rules.

use crate::error::ImportError;
use pcgen_core::*;
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
};

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RuleDatabase {
    #[serde(default)]
    pub spell_targeting: BTreeMap<String, SpellTargetProfile>,
    #[serde(default)]
    pub spell_components: BTreeMap<String, SpellComponentProfile>,
    #[serde(default)]
    pub equipment_casting: BTreeMap<String, EquipmentCastingProfile>,
    #[serde(default)]
    pub maneuvers: BTreeMap<String, pcgen_core::martial::Maneuver>,
    #[serde(default)]
    pub includes: Vec<String>,
    #[serde(default)]
    pub class_profiles: BTreeMap<String, ClassProfile>,
    pub format: String,
    pub ruleset: String,
    pub base_campaign: String,
    pub sources: BTreeMap<String, RuleSource>,
    pub rules: Vec<NativeRule>,
    #[serde(default)]
    pub spells: Vec<SpellDefinition>,
    #[serde(default)]
    pub skills: Vec<SkillDefinition>,
    #[serde(default)]
    pub spell_profiles: BTreeMap<String, pcgen_core::magic::SpellProfile>,
    #[serde(default)]
    pub spell_lists: BTreeMap<String, BTreeMap<String, u32>>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ClassProfile {
    /// Additional native entry conditions for a sourced imported class profile.
    #[serde(default)]
    pub requirements: Vec<Predicate>,
    #[serde(default)]
    pub effects: Vec<Effect>,
    pub source: String,
    pub magic: pcgen_core::magic::ClassMagic,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EquipmentCastingProfile {
    pub source: String,
    pub arcane_failure_percent: u32,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SpellComponentProfile {
    pub source: String,
    pub verbal: bool,
    pub somatic: bool,
    pub material_or_focus: bool,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SpellTargetProfile {
    pub source: String,
    pub targeting: pcgen_core::magic::TargetingRule,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct RuleModule {
    #[serde(default)]
    spell_targeting: BTreeMap<String, SpellTargetProfile>,
    #[serde(default)]
    spell_components: BTreeMap<String, SpellComponentProfile>,
    #[serde(default)]
    equipment_casting: BTreeMap<String, EquipmentCastingProfile>,
    #[serde(default)]
    skills: Vec<SkillDefinition>,
    #[serde(default)]
    maneuvers: BTreeMap<String, pcgen_core::martial::Maneuver>,
    format: String,
    #[serde(default)]
    sources: BTreeMap<String, RuleSource>,
    #[serde(default)]
    rules: Vec<NativeRule>,
    #[serde(default)]
    spells: Vec<SpellDefinition>,
    #[serde(default)]
    spell_profiles: BTreeMap<String, pcgen_core::magic::SpellProfile>,
    #[serde(default)]
    spell_lists: BTreeMap<String, BTreeMap<String, u32>>,
    #[serde(default)]
    class_profiles: BTreeMap<String, ClassProfile>,
}

fn merge_unique<T>(
    target: &mut BTreeMap<String, T>,
    values: BTreeMap<String, T>,
    kind: &str,
) -> Result<(), ImportError> {
    for (key, value) in values {
        if target.insert(key.clone(), value).is_some() {
            return Err(ImportError::duplicate(format!("Duplicate {kind}: {key}")));
        }
    }
    Ok(())
}

pub(crate) fn database_paths_typed(path: &Path) -> Result<Vec<PathBuf>, ImportError> {
    let text = std::fs::read_to_string(path).map_err(|e| ImportError::io(path, e))?;
    let db: RuleDatabase = serde_json::from_str(&text).map_err(|e| ImportError::json(path, e))?;
    Ok(std::iter::once(path.to_path_buf())
        .chain(
            db.includes
                .iter()
                .map(|p| path.parent().unwrap_or(Path::new(".")).join(p)),
        )
        .collect())
}

pub fn database_paths(path: &Path) -> Result<Vec<PathBuf>, String> {
    database_paths_typed(path).map_err(|e| e.to_string())
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RuleSource {
    pub title: String,
    pub reference: String,
    pub locator: String,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NativeRule {
    /// Stable source-qualified identity, independent of the display name.
    pub id: String,
    pub source: String,
    pub key: String,
    /// Optional punctuation-free identity spelling; runtime keys retain display punctuation.
    #[serde(default)]
    pub identity_key: Option<String>,
    pub name: String,
    #[serde(default)]
    pub replaces_base: bool,
    #[serde(default)]
    pub requirements: Vec<Predicate>,
    #[serde(default)]
    pub effects: Vec<Effect>,
    /// Unimplemented mechanics remain data, never a silent claim of support.
    #[serde(default)]
    pub pending: Vec<String>,
    pub mechanics: NativeMechanics,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum NativeMechanics {
    Class {
        hit_die: u32,
        max_level: u32,
        prestige: bool,
        #[serde(default)]
        psionic: bool,
        attack: AttackProgression,
        fortitude: SaveProgression,
        reflex: SaveProgression,
        will: SaveProgression,
        skill_points: u32,
        class_skills: Vec<String>,
        #[serde(default)]
        feat_pools: Vec<ClassFeatPool>,
        #[serde(default)]
        casting: Option<NativeCasting>,
        #[serde(default)]
        magic: Box<pcgen_core::magic::ClassMagic>,
        #[serde(default)]
        advancement: Vec<CastingAdvance>,
    },
    Feat {
        types: Vec<String>,
        #[serde(default)]
        repeatable: bool,
        #[serde(default)]
        choice: Option<FeatChoice>,
        #[serde(default)]
        spell_rule: Option<pcgen_core::magic::SpellRule>,
        #[serde(default)]
        metamagic_cost: Option<pcgen_core::magic::MetamagicCost>,
        #[serde(default)]
        sudden_rule: Option<pcgen_core::magic::SpellRule>,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FeatChoice {
    pub category: String,
    pub types: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ClassFeatPool {
    #[serde(default)]
    pub allowed_feats: Vec<String>,
    #[serde(default)]
    pub choice_restrictions: BTreeMap<String, Vec<String>>,
    pub id: String,
    pub name: String,
    pub levels: Vec<u32>,
    pub allowed_types: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CastingAdvance {
    pub level: u32,
    pub scope: AdvancementScope,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SpellSlotRow {
    pub level: u32,
    pub slots: Vec<u32>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AdvancementScope {
    Arcane,
    ArcanePrepared,
    ArcaneSpontaneous,
    Divine,
    Psionic,
    Any,
}

impl AdvancementScope {
    pub(crate) fn name(&self) -> &'static str {
        match self {
            Self::Arcane => "Arcane",
            Self::ArcanePrepared => "ArcanePrepared",
            Self::ArcaneSpontaneous => "ArcaneSpontaneous",
            Self::Divine => "Divine",
            Self::Psionic => "Psionic",
            Self::Any => "SPELLCASTER",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NativeCasting {
    pub ability: String,
    pub mode: CastingType,
    pub power: SpellPowerType,
    pub slots: Vec<SpellSlotRow>,
    #[serde(default)]
    pub known: Vec<SpellSlotRow>,
}

pub(crate) fn read_database_typed(path: &Path) -> Result<RuleDatabase, ImportError> {
    let text = std::fs::read_to_string(path).map_err(|e| ImportError::io(path, e))?;
    let mut db: RuleDatabase =
        serde_json::from_str(&text).map_err(|e| ImportError::json(path, e))?;
    if db.format != "gladius.rules/1" {
        return Err(ImportError::unsupported_format(
            path,
            format!("unsupported native rule format: {}", db.format),
        ));
    }
    for module in &db.includes {
        let module_path = path.parent().unwrap_or(Path::new(".")).join(module);
        let text =
            std::fs::read_to_string(&module_path).map_err(|e| ImportError::io(&module_path, e))?;
        let m: RuleModule =
            serde_json::from_str(&text).map_err(|e| ImportError::json(&module_path, e))?;
        if m.format != "gladius.module/1" {
            return Err(ImportError::unsupported_format(
                &module_path,
                format!("Unsupported module format: {}", m.format),
            ));
        }
        merge_unique(&mut db.sources, m.sources, "source")?;
        merge_unique(&mut db.spell_profiles, m.spell_profiles, "spell profile")?;
        merge_unique(&mut db.spell_lists, m.spell_lists, "spell list")?;
        merge_unique(&mut db.class_profiles, m.class_profiles, "class profile")?;
        merge_unique(&mut db.maneuvers, m.maneuvers, "maneuver")?;
        merge_unique(
            &mut db.equipment_casting,
            m.equipment_casting,
            "equipment casting profile",
        )?;
        merge_unique(
            &mut db.spell_components,
            m.spell_components,
            "spell component profile",
        )?;
        merge_unique(
            &mut db.spell_targeting,
            m.spell_targeting,
            "spell targeting profile",
        )?;
        db.rules.extend(m.rules);
        db.spells.extend(m.spells);
        db.skills.extend(m.skills);
    }
    Ok(db)
}

pub fn read_database(path: &Path) -> Result<RuleDatabase, String> {
    read_database_typed(path).map_err(|e| e.to_string())
}

pub fn base_path(path: &Path, db: &RuleDatabase) -> PathBuf {
    path.parent()
        .unwrap_or(Path::new("."))
        .join(&db.base_campaign)
}

pub(crate) fn compile_database_typed(path: &Path) -> Result<CompiledRulePack, ImportError> {
    compile_database_with_base_loader(path, |base| crate::compile_pcc(base).map(|(pack, _)| pack))
}

pub fn compile_database(path: &Path) -> Result<CompiledRulePack, String> {
    compile_database_typed(path).map_err(|e| e.to_string())
}

pub(crate) fn compile_database_with_base_loader(
    path: &Path,
    load_base: impl FnOnce(&Path) -> Result<CompiledRulePack, ImportError>,
) -> Result<CompiledRulePack, ImportError> {
    let db = read_database_typed(path)?;
    let base = base_path(path, &db);
    let mut pack = load_base(&base)?;

    merge_unique(&mut pack.maneuvers, db.maneuvers.clone(), "maneuver")?;
    apply_equipment_casting_profiles(&mut pack, &db)?;
    apply_native_skills_and_spell_lists(&mut pack, &db)?;
    apply_spell_metadata_profiles(&mut pack, &db)?;
    apply_native_rules(&mut pack, &db)?;

    let semantics = serde_json::to_string(&db)?;
    pack.header.rules_fingerprint =
        stable_fingerprint([pack.header.rules_fingerprint.as_str(), semantics.as_str()]);
    pack.header.sources.push(path.display().to_string());

    apply_class_profiles(&mut pack, &db)?;
    apply_class_bonus_feat_grants(&mut pack)?;
    Ok(pack)
}

fn apply_equipment_casting_profiles(
    pack: &mut CompiledRulePack,
    db: &RuleDatabase,
) -> Result<(), ImportError> {
    for (name, profile) in &db.equipment_casting {
        if profile.arcane_failure_percent > 100 || !db.sources.contains_key(&profile.source) {
            return Err(ImportError::validation(format!(
                "{name}: equipment casting profile requires a known source and percentage 0–100"
            )));
        }
        let item = pack
            .equipment
            .values_mut()
            .find(|item| item.name.eq_ignore_ascii_case(name) || item.id.eq_ignore_ascii_case(name))
            .ok_or_else(|| {
                ImportError::missing(format!(
                    "Missing equipment for native casting profile: {name}"
                ))
            })?;
        item.arcane_failure_percent = Some(profile.arcane_failure_percent);
    }
    Ok(())
}

fn apply_native_skills_and_spell_lists(
    pack: &mut CompiledRulePack,
    db: &RuleDatabase,
) -> Result<(), ImportError> {
    for skill in &db.skills {
        if pack.skills.values().any(|s| {
            s.id.eq_ignore_ascii_case(&skill.id) || s.name.eq_ignore_ascii_case(&skill.name)
        }) {
            return Err(ImportError::duplicate(format!(
                "Native skill collides with base skill: {}",
                skill.name
            )));
        }
        pack.skills.insert(skill.id.clone(), skill.clone());
    }
    for spell in &db.spells {
        pack.spells.insert(spell.id.clone(), spell.clone());
    }
    for (class, entries) in &db.spell_lists {
        for (name, level) in entries {
            let spell = pack
                .spells
                .values_mut()
                .find(|s| s.id.eq_ignore_ascii_case(name) || s.name.eq_ignore_ascii_case(name))
                .ok_or_else(|| {
                    ImportError::missing(format!(
                        "{class}: spell list references missing spell {name}"
                    ))
                })?;
            spell.class_levels.insert(class.clone(), *level);
        }
    }
    Ok(())
}

fn apply_spell_metadata_profiles(
    pack: &mut CompiledRulePack,
    db: &RuleDatabase,
) -> Result<(), ImportError> {
    for (name, profile) in &db.spell_profiles {
        let spell = pack
            .spells
            .values_mut()
            .find(|s| s.name.eq_ignore_ascii_case(name))
            .ok_or_else(|| ImportError::missing(format!("Missing spell for profile: {name}")))?;
        let casting_time = profile.casting_time.or(spell.profile.casting_time);
        let somatic = profile.somatic.or(spell.profile.somatic);
        let xp_cost = profile.xp_cost.or(spell.profile.xp_cost);
        spell.profile = profile.clone();
        spell.profile.casting_time = casting_time;
        spell.profile.somatic = somatic;
        spell.profile.xp_cost = xp_cost;
    }
    for (name, profile) in &db.spell_targeting {
        if !db.sources.contains_key(&profile.source) {
            return Err(ImportError::missing(format!(
                "{name}: unknown spell targeting source {}",
                profile.source
            )));
        }
        let spell = pack
            .spells
            .values_mut()
            .find(|spell| {
                spell.name.eq_ignore_ascii_case(name) || spell.id.eq_ignore_ascii_case(name)
            })
            .ok_or_else(|| {
                ImportError::missing(format!("Missing spell for targeting profile: {name}"))
            })?;
        spell.profile.targeting = Some(profile.targeting.clone());
    }
    // Apply source-backed component facts after complete effect profiles, so
    // adding components cannot erase damage, range or other execution metadata.
    for (name, components) in &db.spell_components {
        if !db.sources.contains_key(&components.source) {
            return Err(ImportError::missing(format!(
                "{name}: unknown spell component source {}",
                components.source
            )));
        }
        let spell = pack
            .spells
            .values_mut()
            .find(|spell| {
                spell.name.eq_ignore_ascii_case(name) || spell.id.eq_ignore_ascii_case(name)
            })
            .ok_or_else(|| {
                ImportError::missing(format!("Missing spell for component profile: {name}"))
            })?;
        spell.profile.verbal = Some(components.verbal);
        spell.profile.somatic = Some(components.somatic);
        spell.profile.material_or_focus = Some(components.material_or_focus);
    }
    Ok(())
}

fn apply_native_rules(pack: &mut CompiledRulePack, db: &RuleDatabase) -> Result<(), ImportError> {
    pack.ability_categories
        .entry("feat".into())
        .or_insert_with(|| AbilityCategoryDefinition {
            choice_restrictions: Default::default(),
            id: "feat".into(),
            name: "FEAT".into(),
            category: Some("FEAT".into()),
            type_tags: Vec::new(),
            ability_list: Vec::new(),
            pool: None,
        });
    let mut ids = BTreeSet::new();
    let mut keys = BTreeSet::new();
    for rule in &db.rules {
        let mut entity = prepare_native_rule_entity(pack, db, rule, &mut ids, &mut keys)?;
        match &rule.mechanics {
            NativeMechanics::Class { .. } => {
                apply_native_class_mechanics(pack, rule, &mut entity)?;
            }
            NativeMechanics::Feat { .. } => {
                apply_native_feat_mechanics(pack, rule, &mut entity);
            }
        }
        pack.entities.push(entity);
    }
    Ok(())
}

fn prepare_native_rule_entity(
    pack: &mut CompiledRulePack,
    db: &RuleDatabase,
    rule: &NativeRule,
    ids: &mut BTreeSet<String>,
    keys: &mut BTreeSet<(&'static str, String)>,
) -> Result<CompiledEntity, ImportError> {
    let source = db.sources.get(&rule.source).ok_or_else(|| {
        ImportError::missing(format!("{}: unknown source {}", rule.id, rule.source))
    })?;
    let kind = match &rule.mechanics {
        NativeMechanics::Class { .. } => "class",
        NativeMechanics::Feat { .. } => "feat",
    };
    let id = EntityId::new(
        &db.ruleset,
        &rule.source,
        kind,
        rule.identity_key.as_deref().unwrap_or(&rule.key),
    );
    if rule.id != id.as_string() {
        return Err(ImportError::validation(format!(
            "{}: expected source-qualified id {id}",
            rule.id
        )));
    }
    if !ids.insert(rule.id.clone()) || !keys.insert((kind, id.key.clone())) {
        return Err(ImportError::duplicate(format!(
            "duplicate native rule identity: {}",
            rule.id
        )));
    }
    let category = if kind == "class" {
        EntityCategory::Class
    } else {
        EntityCategory::Feat
    };
    let same_entity = |e: &CompiledEntity| {
        (e.category == category || (kind == "feat" && e.category == EntityCategory::Ability))
            && (e.id.key.eq_ignore_ascii_case(&id.key) || e.name.eq_ignore_ascii_case(&rule.key))
    };
    let definition_exists = if kind == "class" {
        pack.classes.contains_key(&rule.key)
    } else {
        pack.abilities.contains_key(&id.key)
    };
    let collision = definition_exists || pack.entities.iter().any(&same_entity);
    if collision && !rule.replaces_base {
        return Err(ImportError::duplicate(format!(
            "{} collides with base data; explicit replacement required",
            rule.id
        )));
    }
    if rule.replaces_base && !collision {
        return Err(ImportError::missing(format!(
            "{} declares replacement but base rule is absent",
            rule.id
        )));
    }
    pack.entities.retain(|e| {
        !same_entity(e)
            && !(kind == "class"
                && e.category == EntityCategory::ClassLevel
                && e.id.key.split_once('#').is_some_and(|(owner, _)| {
                    owner.eq_ignore_ascii_case(&id.key) || owner.eq_ignore_ascii_case(&rule.key)
                }))
    });

    let mut entity = CompiledEntity {
        id,
        category,
        name: rule.name.clone(),
        type_tags: Vec::new(),
        effects: rule.effects.clone(),
        requirements: rule.requirements.clone(),
        legacy_tags: Vec::new(),
        unsupported_tags: Vec::new(),
        source: format!(
            "{} — {} ({})",
            source.title, source.locator, source.reference
        ),
        ability_category: None,
        temporary_value: None,
        facts: BTreeMap::new(),
        traits: Default::default(),
        metadata: Default::default(),
    };
    entity.facts.insert("NativeRuleId".into(), rule.id.clone());
    if !rule.pending.is_empty() {
        entity
            .facts
            .insert("NativeRulePending".into(), rule.pending.join("; "));
    }
    Ok(entity)
}

fn apply_native_class_mechanics(
    pack: &mut CompiledRulePack,
    rule: &NativeRule,
    entity: &mut CompiledEntity,
) -> Result<(), ImportError> {
    let NativeMechanics::Class {
        hit_die,
        max_level,
        prestige,
        psionic,
        attack,
        fortitude,
        reflex,
        will,
        skill_points,
        class_skills,
        feat_pools,
        casting,
        magic,
        advancement,
    } = &rule.mechanics
    else {
        return Ok(());
    };
    if *hit_die == 0
        || *max_level == 0
        || advancement
            .iter()
            .any(|row| row.level == 0 || row.level > *max_level)
    {
        return Err(ImportError::validation(format!(
            "{}: invalid class level or hit die",
            rule.id
        )));
    }
    let mut class = ClassDefinition::new(&rule.key, &rule.name);
    class.hit_die = format!("d{hit_die}");
    class.max_level = *max_level;
    class.is_prestige = *prestige;
    class.is_psionic = *psionic;
    class.attack_progression = *attack;
    class.fortitude = *fortitude;
    class.reflex = *reflex;
    class.will = *will;
    class.skill_points_per_level = *skill_points;
    class.class_skills = class_skills.clone();
    class.type_tags = vec![
        if *prestige { "Prestige" } else { "Base" }.into(),
        "PC".into(),
    ];
    if let Some(casting) = casting {
        class.spellcasting_ability = Some(casting.ability.clone());
        class.casting_type = casting.mode;
        class.spell_power = casting.power;
        class.spell_type = power_name(casting.power).into();
        class.spell_slots = casting
            .slots
            .iter()
            .map(|row| (row.level, row.slots.clone()))
            .collect();
        class.spells_known = casting
            .known
            .iter()
            .map(|row| (row.level, row.slots.clone()))
            .collect();
    }
    for row in advancement {
        class
            .level_spellcaster_advance
            .entry(row.level)
            .or_default()
            .push(row.scope.name().into());
    }
    entity.type_tags = class.type_tags.clone();
    entity.metadata.class_magic = Some(magic.as_ref().clone());
    for grant in &magic.sudden_grants {
        let id = format!(
            "{}_sudden_{}",
            rule.key.to_lowercase().replace(' ', "_"),
            grant.level
        );
        pack.ability_categories.insert(
            id.clone(),
            AbilityCategoryDefinition {
                choice_restrictions: Default::default(),
                id,
                name: format!("{} {} replacement", rule.key, grant.level),
                category: Some("FEAT".into()),
                type_tags: vec!["Metamagic".into()],
                ability_list: vec![],
                pool: Some("0".into()),
            },
        );
    }
    apply_native_class_feat_pools(pack, rule, &mut class, entity, *max_level, feat_pools)?;
    pack.progressions
        .insert(rule.key.clone(), ClassProgression::from_class(&class));
    pack.classes.insert(rule.key.clone(), class);
    Ok(())
}

fn apply_native_class_feat_pools(
    pack: &mut CompiledRulePack,
    rule: &NativeRule,
    class: &mut ClassDefinition,
    entity: &mut CompiledEntity,
    max_level: u32,
    feat_pools: &[ClassFeatPool],
) -> Result<(), ImportError> {
    for pool in feat_pools {
        if pool.id.is_empty()
            || pack.ability_categories.contains_key(&pool.id)
            || pool
                .levels
                .iter()
                .any(|level| *level == 0 || *level > max_level)
            || pool.levels.iter().collect::<BTreeSet<_>>().len() != pool.levels.len()
        {
            return Err(ImportError::validation(format!(
                "{}: invalid or duplicate feat pool {}",
                rule.id, pool.id
            )));
        }
        let mut track_levels = pool.levels.clone();
        track_levels.sort_unstable();
        track_levels.dedup();
        class.bonus_feat_tracks.push(BonusFeatTrack {
            id: pool.id.clone(),
            name: pool.name.clone(),
            levels: track_levels,
            allowed_types: pool.allowed_types.clone(),
            allowed_feats: pool.allowed_feats.clone(),
        });
        let variable = format!("NativePool_{}", pool.id);
        let class_variable = formula_vocab::class_level_variable(&rule.key);
        let expression = pool
            .levels
            .iter()
            .map(|level| format!("if({class_variable}>={level},1,0)"))
            .collect::<Vec<_>>()
            .join("+");
        pack.ability_categories.insert(
            pool.id.clone(),
            AbilityCategoryDefinition {
                choice_restrictions: pool.choice_restrictions.clone(),
                id: pool.id.clone(),
                name: pool.name.clone(),
                category: Some("FEAT".into()),
                type_tags: pool.allowed_types.clone(),
                ability_list: pool.allowed_feats.clone(),
                pool: Some(variable.clone()),
            },
        );
        entity.effects.push(Effect {
            phase: EffectPhase::Class,
            condition: None,
            action: EffectAction::DefineVariable {
                name: variable,
                expression,
            },
            source: Provenance::new(&entity.source, format!("{} feat grant", rule.id)),
        });
    }
    Ok(())
}

fn apply_native_feat_mechanics(
    pack: &mut CompiledRulePack,
    rule: &NativeRule,
    entity: &mut CompiledEntity,
) {
    let NativeMechanics::Feat {
        types,
        repeatable,
        choice,
        spell_rule,
        metamagic_cost,
        sudden_rule,
    } = &rule.mechanics
    else {
        return;
    };
    entity.metadata.sudden_rule = *sudden_rule;
    entity.metadata.metamagic_cost = *metamagic_cost;
    entity.metadata.spell_rule = *spell_rule;
    entity.type_tags = types.clone();
    let category = if types.iter().any(|t| t == "Flaw") {
        "Flaw"
    } else {
        "FEAT"
    };
    if category == "Flaw" {
        pack.ability_categories.insert(
            "flaw".into(),
            AbilityCategoryDefinition {
                choice_restrictions: Default::default(),
                id: "flaw".into(),
                name: "Flaw".into(),
                category: Some("Flaw".into()),
                type_tags: vec!["Flaw".into()],
                ability_list: Vec::new(),
                pool: Some("2".into()),
            },
        );
    }
    entity.ability_category = Some(category.into());
    pack.abilities.insert(
        entity.id.key.clone(),
        AbilityDefinition {
            id: entity.id.key.clone(),
            name: rule.name.clone(),
            category: Some(category.into()),
            type_tags: types.clone(),
            stack: Some(*repeatable),
            multi: Some(*repeatable),
            choose: choice.as_ref().map(|choice| {
                format!(
                    "ABILITY|{}|TYPE={}",
                    choice.category,
                    choice.types.join(",")
                )
            }),
        },
    );
}

fn apply_class_profiles(pack: &mut CompiledRulePack, db: &RuleDatabase) -> Result<(), ImportError> {
    for (id, profile) in &db.class_profiles {
        if !pack.classes.contains_key(id) {
            return Err(ImportError::missing(format!(
                "Profile references unknown class {id}"
            )));
        }
        let source = db
            .sources
            .get(&profile.source)
            .ok_or_else(|| ImportError::missing("Class profile source unavailable"))?;
        let entity = pack
            .entities
            .iter_mut()
            .find(|e| e.category == EntityCategory::Class && e.name.eq_ignore_ascii_case(id))
            .ok_or_else(|| ImportError::missing("Class entity unavailable"))?;
        if entity.metadata.class_magic.is_some() {
            return Err(ImportError::duplicate(format!(
                "Duplicate mechanics for {id}"
            )));
        }
        entity.requirements.extend(profile.requirements.clone());
        entity.metadata.class_magic = Some(profile.magic.clone());
        entity.effects.extend(profile.effects.clone());
        entity.source = format!("{}; {} ({})", entity.source, source.title, source.reference);
    }
    Ok(())
}

fn apply_class_bonus_feat_grants(pack: &mut CompiledRulePack) -> Result<(), ImportError> {
    let grants: Vec<_> = pack
        .entities
        .iter()
        .enumerate()
        .filter_map(|(i, e)| {
            e.metadata
                .class_magic
                .as_ref()
                .map(|m| (i, e.name.clone(), m.bonus_feats.clone()))
        })
        .collect();
    for (index, class, grants) in grants {
        for grant in grants {
            let feat = pack
                .entities
                .iter()
                .find(|e| {
                    e.name.eq_ignore_ascii_case(&grant.feat)
                        && matches!(e.category, EntityCategory::Feat | EntityCategory::Ability)
                })
                .ok_or_else(|| {
                    ImportError::missing(format!("Missing granted feat {}", grant.feat))
                })?
                .id
                .clone();
            let e = &mut pack.entities[index];
            e.effects.push(Effect {
                phase: EffectPhase::Class,
                condition: Some(Predicate::ClassRequirement {
                    specs: vec![ClassSpec::Class {
                        class_id: class.clone(),
                        min_level: grant.level,
                    }],
                    min_count: 1,
                }),
                action: EffectAction::Grant {
                    entity: feat,
                    ignore_prerequisites: false,
                },
                source: Provenance::new(&e.source, "Automatic class bonus feat"),
            });
        }
    }
    Ok(())
}

pub(crate) fn power_name(power: SpellPowerType) -> &'static str {
    match power {
        SpellPowerType::Arcane => "Arcane",
        SpellPowerType::Divine => "Divine",
        SpellPowerType::Psionic => "Psionic",
        _ => "SPELLCASTER",
    }
}
