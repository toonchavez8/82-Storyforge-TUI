use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
};

use serde::Deserialize;
use storyforge_core::{
    AtomicEffect, BonusSpellSourceKind, CharacterChoiceKind, CharacterSheetDefinition,
    ClassMagicProfile, ClassMagicProgression, ContentId, InventoryError, InventoryRules,
    MetamagicPointCost, MetamagicTransformation, RollMode, RuleFormula, RulePredicate,
    RulesEdition, RulesetCapabilities, RulesetCatalog, SpellEffect, SpellTargets,
};

use crate::{ContentError, Diagnostic, Severity, loader::fingerprint_sources};

/// Current on-disk ruleset-pack schema.
pub const RULESET_SCHEMA_VERSION: u32 = 1;

fn formula_uses_sorcery_points(formula: &RuleFormula, class_id: &ContentId) -> bool {
    match formula {
        RuleFormula::ClassMagicProgression(
            class,
            storyforge_core::ClassMagicValue::SorceryPoints,
        ) => class == class_id,
        RuleFormula::Add(formulas) | RuleFormula::Multiply(formulas) => formulas
            .iter()
            .any(|formula| formula_uses_sorcery_points(formula, class_id)),
        RuleFormula::Minimum(left, right) | RuleFormula::Maximum(left, right) => {
            formula_uses_sorcery_points(left, class_id)
                || formula_uses_sorcery_points(right, class_id)
        }
        RuleFormula::Constant(_)
        | RuleFormula::AbilityModifier(_)
        | RuleFormula::ProficiencyBonus
        | RuleFormula::TotalLevel
        | RuleFormula::ClassLevel(_)
        | RuleFormula::ClassHitPoints(_)
        | RuleFormula::ClassMagicProgression(_, _)
        | RuleFormula::Derived(_) => false,
    }
}

fn spell_effect_condition_ids(effects: &[SpellEffect], ids: &mut Vec<ContentId>) {
    for effect in effects {
        match effect {
            SpellEffect::ApplyCondition { condition, .. }
            | SpellEffect::RemoveCondition { condition } => ids.push(condition.clone()),
            SpellEffect::RemoveOneCondition { conditions } => {
                ids.extend(conditions.iter().cloned());
            }
            SpellEffect::RangedSpellAttack {
                on_hit,
                on_hit_cantrip_scaling,
                on_hit_upcast,
                ..
            } => {
                spell_effect_condition_ids(on_hit, ids);
                for scale in on_hit_cantrip_scaling {
                    spell_effect_condition_ids(&scale.additional_effects, ids);
                }
                for step in on_hit_upcast {
                    spell_effect_condition_ids(&step.additional_effects, ids);
                }
            }
            SpellEffect::SavingThrow {
                on_success,
                on_failure,
                upcast,
                ..
            } => {
                spell_effect_condition_ids(on_success, ids);
                spell_effect_condition_ids(on_failure, ids);
                for step in upcast {
                    spell_effect_condition_ids(&step.additional_effects, ids);
                }
            }
            SpellEffect::Damage { .. }
            | SpellEffect::CastingAbilityDamage { .. }
            | SpellEffect::Healing { .. }
            | SpellEffect::CastingAbilityHealing { .. }
            | SpellEffect::RestoreResource { .. }
            | SpellEffect::Knockback { .. }
            | SpellEffect::SceneFlag { .. } => {}
        }
    }
}

fn spell_effect_ability_ids(effects: &[SpellEffect], ids: &mut Vec<ContentId>) {
    for effect in effects {
        match effect {
            SpellEffect::SavingThrow {
                ability,
                on_success,
                on_failure,
                upcast,
                ..
            } => {
                ids.push(ability.clone());
                spell_effect_ability_ids(on_success, ids);
                spell_effect_ability_ids(on_failure, ids);
                for step in upcast {
                    spell_effect_ability_ids(&step.additional_effects, ids);
                }
            }
            SpellEffect::RangedSpellAttack {
                on_hit,
                on_hit_cantrip_scaling,
                on_hit_upcast,
                ..
            } => {
                spell_effect_ability_ids(on_hit, ids);
                for scale in on_hit_cantrip_scaling {
                    spell_effect_ability_ids(&scale.additional_effects, ids);
                }
                for step in on_hit_upcast {
                    spell_effect_ability_ids(&step.additional_effects, ids);
                }
            }
            SpellEffect::ApplyCondition { ends_on_save, .. } => {
                if let Some(ability) = ends_on_save {
                    ids.push(ability.clone());
                }
            }
            SpellEffect::Damage { .. }
            | SpellEffect::CastingAbilityDamage { .. }
            | SpellEffect::Healing { .. }
            | SpellEffect::CastingAbilityHealing { .. }
            | SpellEffect::RemoveCondition { .. }
            | SpellEffect::RemoveOneCondition { .. }
            | SpellEffect::Knockback { .. }
            | SpellEffect::RestoreResource { .. }
            | SpellEffect::SceneFlag { .. } => {}
        }
    }
}

/// File references used by one ruleset pack.
#[derive(Debug, Clone, Deserialize)]
pub struct RulesetFiles {
    /// Atomic character rules and options.
    pub catalog: PathBuf,
    /// Dynamic character-sheet definition.
    pub sheet: PathBuf,
}

/// Metadata and capabilities declared by `ruleset.ron`.
#[derive(Debug, Clone, Deserialize)]
pub struct RulesetManifest {
    /// Version of the ruleset-pack schema.
    pub schema_version: u32,
    /// Stable namespaced ruleset identifier.
    pub id: ContentId,
    /// Human-readable ruleset name.
    pub name: String,
    /// Ruleset content version.
    pub version: String,
    /// Rules family and edition.
    pub edition: RulesEdition,
    /// Optional parent ruleset used by future inheritance support.
    #[serde(default)]
    pub extends: Option<ContentId>,
    /// Runtime capabilities.
    pub capabilities: RulesetCapabilities,
    /// Labels for shared concepts such as class, species, and subclass.
    #[serde(default)]
    pub terminology: BTreeMap<String, String>,
    /// Files loaded by this pack.
    pub files: RulesetFiles,
    /// Human-facing source citation. This is never loaded as executable data.
    #[serde(default)]
    pub source_reference: Option<String>,
}

/// A parsed, fingerprinted ruleset pack.
#[derive(Debug)]
pub struct LoadedRuleset {
    /// Ruleset root directory.
    pub root: PathBuf,
    /// Parsed pack manifest.
    pub manifest: RulesetManifest,
    /// Atomic rules catalog.
    pub catalog: RulesetCatalog,
    /// Dynamic character-sheet definition.
    pub sheet: CharacterSheetDefinition,
    /// SHA-256 fingerprint of all loaded ruleset files.
    pub fingerprint: String,
}

impl LoadedRuleset {
    /// Builds the runtime inventory rules declared by this pack.
    ///
    /// Items without an inventory profile are omitted until a campaign opts
    /// into stack or unique-instance behavior for them.
    ///
    /// # Errors
    ///
    /// Returns an error when a declared item profile is invalid.
    pub fn inventory_rules(&self) -> Result<InventoryRules, InventoryError> {
        let mut rules =
            InventoryRules::with_attunement_limit(self.manifest.capabilities.attunement_limit)?;
        for item in &self.catalog.items {
            if let Some(profile) = &item.inventory {
                rules.insert(item.id.clone(), profile.clone())?;
                rules.set_item_tags(item.id.clone(), item.tags.clone())?;
            }
        }
        Ok(rules)
    }

    /// Finds an ability by stable ID.
    #[must_use]
    pub fn ability(&self, id: &ContentId) -> Option<&storyforge_core::AbilityDefinition> {
        self.catalog
            .abilities
            .iter()
            .find(|ability| &ability.id == id)
    }

    /// Finds a skill by stable ID or case-insensitive import alias.
    #[must_use]
    pub fn skill(&self, value: &str) -> Option<&storyforge_core::SkillDefinition> {
        self.catalog.skills.iter().find(|skill| {
            skill.id.as_str() == value
                || skill.title.eq_ignore_ascii_case(value)
                || skill
                    .aliases
                    .iter()
                    .any(|alias| alias.eq_ignore_ascii_case(value))
        })
    }
}

/// Loads one ruleset directory without applying campaign-specific policy.
///
/// # Errors
///
/// Returns a contextual content error when a required file cannot be read or
/// parsed.
pub fn load_ruleset(root: &Path) -> Result<LoadedRuleset, ContentError> {
    let manifest_path = root.join("ruleset.ron");
    let manifest_text =
        fs::read_to_string(&manifest_path).map_err(|source| ContentError::Read {
            path: manifest_path.clone(),
            source,
        })?;
    let manifest: RulesetManifest =
        ron::from_str(&manifest_text).map_err(|source| ContentError::RulesetManifest {
            path: manifest_path.clone(),
            source: Box::new(source),
        })?;

    let catalog_path = root.join(&manifest.files.catalog);
    let catalog = load_ruleset_data(&catalog_path)?;
    let sheet_path = root.join(&manifest.files.sheet);
    let sheet = load_ruleset_data(&sheet_path)?;
    let fingerprint = fingerprint_sources(root, &[manifest_path, catalog_path, sheet_path])?;

    Ok(LoadedRuleset {
        root: root.to_path_buf(),
        manifest,
        catalog,
        sheet,
        fingerprint,
    })
}

/// Validates a loaded ruleset and returns every discovered issue.
#[must_use]
#[expect(
    clippy::too_many_lines,
    reason = "ruleset validation keeps cross-reference diagnostics in one auditable pass"
)]
pub fn validate_ruleset(ruleset: &LoadedRuleset) -> Vec<Diagnostic> {
    let mut diagnostics = Vec::new();
    let path = Some(ruleset.root.join("ruleset.ron"));
    if ruleset.manifest.schema_version != RULESET_SCHEMA_VERSION {
        diagnostics.push(Diagnostic {
            severity: Severity::Error,
            code: "ruleset.unsupported-schema",
            message: format!(
                "ruleset schema {} is not supported",
                ruleset.manifest.schema_version
            ),
            path: path.clone(),
        });
    }
    if ruleset.manifest.capabilities.maximum_level == 0 {
        diagnostics.push(Diagnostic {
            severity: Severity::Error,
            code: "ruleset.invalid-maximum-level",
            message: "maximum character level must be greater than zero".to_owned(),
            path: path.clone(),
        });
    }
    if ruleset.manifest.capabilities.attunement_limit == Some(0) {
        diagnostics.push(Diagnostic {
            severity: Severity::Error,
            code: "ruleset.invalid-attunement-limit",
            message: "attunement capacity must be greater than zero when configured".to_owned(),
            path,
        });
    }
    let experience = &ruleset.catalog.experience;
    if !experience.thresholds.is_empty()
        && (experience.thresholds.first() != Some(&0)
            || experience.thresholds.len()
                != usize::from(ruleset.manifest.capabilities.maximum_level)
            || experience
                .thresholds
                .windows(2)
                .any(|pair| pair[0] >= pair[1]))
    {
        diagnostics.push(Diagnostic {
            severity: Severity::Error,
            code: "ruleset.invalid-experience-thresholds",
            message:
                "XP thresholds must start at zero and rise strictly for every character level."
                    .to_owned(),
            path: None,
        });
    }
    for (reward, amount) in &experience.awards {
        if *amount == 0 {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.invalid-experience-award",
                message: format!("XP reward `{reward}` must grant a positive amount."),
                path: None,
            });
        }
    }

    let ability_ids = unique_ids(
        ruleset.catalog.abilities.iter().map(|ability| &ability.id),
        "ability",
        &mut diagnostics,
    );
    for ability in &ruleset.catalog.abilities {
        if ability.minimum > ability.maximum || ability.abbreviation.trim().is_empty() {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.invalid-ability",
                message: format!(
                    "ability `{}` has invalid bounds or abbreviation",
                    ability.id
                ),
                path: None,
            });
        }
    }

    let skill_ids = unique_ids(
        ruleset.catalog.skills.iter().map(|skill| &skill.id),
        "skill",
        &mut diagnostics,
    );
    for skill in &ruleset.catalog.skills {
        if !ability_ids.contains(skill.ability.as_str()) {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.missing-skill-ability",
                message: format!(
                    "skill `{}` references missing ability `{}`",
                    skill.id, skill.ability
                ),
                path: None,
            });
        }
    }

    let category_ids = unique_ids(
        ruleset
            .catalog
            .creation_categories
            .iter()
            .map(|category| &category.id),
        "creation category",
        &mut diagnostics,
    );
    let option_ids = unique_ids(
        ruleset.catalog.options.iter().map(|option| &option.id),
        "character option",
        &mut diagnostics,
    );
    validate_metamagic_option_metadata(&ruleset.catalog, &mut diagnostics);
    let item_ids = unique_ids(
        ruleset.catalog.items.iter().map(|item| &item.id),
        "inventory item",
        &mut diagnostics,
    );
    let mut inventory_rules =
        InventoryRules::with_attunement_limit(ruleset.manifest.capabilities.attunement_limit)
            .unwrap_or_default();
    for item in &ruleset.catalog.items {
        if item.title.trim().is_empty() {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.invalid-item",
                message: format!("inventory item `{}` must have a title", item.id),
                path: None,
            });
        }
        if let Some(inventory_profile) = &item.inventory
            && let Err(error) = inventory_rules.insert(item.id.clone(), inventory_profile.clone())
        {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.invalid-item-inventory",
                message: format!("inventory item `{}`: {error}", item.id),
                path: None,
            });
        }
        if !item.use_effects.is_empty()
            && (!item.is_single_dose()
                || item.use_effects.values().any(|effect| !effect.is_valid()))
        {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.invalid-item-use",
                message: format!(
                    "item `{}` requires a unique consumable profile and a valid healing roll for each use effect",
                    item.id
                ),
                path: None,
            });
        }
        if !item.modifiers.is_empty()
            && !item.inventory.as_ref().is_some_and(|profile| {
                profile.stack_limit.is_none() && profile.equipment_slot.is_some()
            })
        {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.invalid-item-modifier-profile",
                message: format!(
                    "item `{}` has equipment modifiers but no unique equipment profile",
                    item.id
                ),
                path: None,
            });
        }
    }
    unique_ids(
        ruleset.catalog.creation_steps.iter().map(|step| &step.id),
        "creation step",
        &mut diagnostics,
    );
    let feature_ids = unique_ids(
        ruleset.catalog.features.iter().map(|feature| &feature.id),
        "feature",
        &mut diagnostics,
    );
    let equipment_tags = ruleset
        .catalog
        .items
        .iter()
        .filter(|item| {
            item.inventory.as_ref().is_some_and(|profile| {
                profile.stack_limit.is_none() && profile.equipment_slot.is_some()
            })
        })
        .flat_map(|item| item.tags.iter().cloned())
        .collect::<BTreeSet<_>>();
    for item in &ruleset.catalog.items {
        if let Some(profile) = &item.inventory {
            for tag in &profile.incompatible_equipment_tags {
                if !equipment_tags.contains(tag) {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.unknown-equipment-compatibility-tag",
                        message: format!(
                            "item `{}` has an equipment compatibility rule for tag `{tag}`, but no equippable item declares it",
                            item.id
                        ),
                        path: None,
                    });
                }
            }
            validate_predicates(
                &profile.equipment_requirements,
                &ability_ids,
                &option_ids,
                &feature_ids,
                &mut diagnostics,
            );
            validate_predicates(
                &profile.attunement_requirements,
                &ability_ids,
                &option_ids,
                &feature_ids,
                &mut diagnostics,
            );
        }
    }
    let resource_ids = unique_ids(
        ruleset
            .catalog
            .resources
            .iter()
            .map(|resource| &resource.id),
        "resource",
        &mut diagnostics,
    );
    let class_ids = unique_ids(
        ruleset.catalog.classes.iter().map(|class| &class.id),
        "class",
        &mut diagnostics,
    );
    let magic_profile_class_ids = ruleset
        .catalog
        .magic_profiles
        .iter()
        .map(|profile| profile.class_id.as_str())
        .collect::<BTreeSet<_>>();
    let derived_ids = unique_ids(
        ruleset.catalog.derived.iter().map(|derived| &derived.id),
        "derived value",
        &mut diagnostics,
    );
    let shared_derived_ids = [
        "core.derived.proficiency_bonus",
        "core.derived.armor_class",
        "core.derived.initiative",
        "core.derived.speed",
        "core.derived.max_hit_points",
        "core.derived.spell_attack_bonus",
        "core.derived.spell_save_dc",
    ]
    .into_iter()
    .collect::<BTreeSet<_>>();
    let mut formula_derived_ids = derived_ids.clone();
    formula_derived_ids.extend(shared_derived_ids.iter().copied());
    let mut equipment_modifier_targets = ability_ids.clone();
    equipment_modifier_targets.extend(skill_ids.iter().copied());
    equipment_modifier_targets.extend(derived_ids.iter().copied());
    equipment_modifier_targets.extend(shared_derived_ids.iter().copied());
    for item in &ruleset.catalog.items {
        for (target, formulas) in &item.modifiers {
            if !equipment_modifier_targets.contains(target.as_str()) {
                missing_reference("equipment modifier target", target, &mut diagnostics);
            }
            if formulas.is_empty() {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "ruleset.empty-item-modifier",
                    message: format!("item `{}` modifier `{target}` has no formulas", item.id),
                    path: None,
                });
            }
            for formula in formulas {
                validate_formula(
                    formula,
                    &ability_ids,
                    &class_ids,
                    &magic_profile_class_ids,
                    &formula_derived_ids,
                    &mut diagnostics,
                );
            }
        }
    }
    let spell_ids = unique_ids(
        ruleset.catalog.spells.iter().map(|spell| &spell.id),
        "spell",
        &mut diagnostics,
    );
    for option in &ruleset.catalog.options {
        for effect in &option.effects {
            let AtomicEffect::GrantFreeSpellCast {
                resource,
                cast_level,
            } = effect
            else {
                continue;
            };
            let spell = ruleset
                .catalog
                .spells
                .iter()
                .find(|spell| spell.id == option.id);
            let spell_choice = ruleset.catalog.creation_categories.iter().any(|category| {
                category.id == option.category && category.kind == CharacterChoiceKind::Spell
            });
            let rest_recovery = ruleset
                .catalog
                .resources
                .iter()
                .find(|definition| definition.id == *resource)
                .and_then(|definition| definition.recovery.as_deref())
                .is_some_and(|recovery| {
                    matches!(recovery, "short-rest" | "long-rest" | "short-or-long-rest")
                });
            if !spell_choice
                || !spell.is_some_and(|spell| {
                    spell.level > 0 && *cast_level >= spell.level && *cast_level <= 9
                })
                || !rest_recovery
            {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "ruleset.invalid-free-spell-cast",
                    message: format!(
                        "option `{}` must be a leveled spell choice with a valid cast level and rest-recovering resource",
                        option.id
                    ),
                    path: None,
                });
            }
        }
    }
    let condition_ids = unique_ids(
        ruleset
            .catalog
            .conditions
            .iter()
            .map(|condition| &condition.id),
        "condition",
        &mut diagnostics,
    );
    for condition in &ruleset.catalog.conditions {
        let mut auto_fail_saves = BTreeSet::new();
        let invalid_auto_fail_save = condition.auto_fail_saves.iter().any(|ability| {
            !ability_ids.contains(ability.as_str()) || !auto_fail_saves.insert(ability.as_str())
        });
        if condition.title.trim().is_empty()
            || condition.description.trim().is_empty()
            || condition.attack_rolls_against == Some(RollMode::Normal)
            || invalid_auto_fail_save
        {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.invalid-condition",
                message: format!(
                    "condition `{}` has invalid display or combat rules",
                    condition.id
                ),
                path: None,
            });
        }
    }
    for spell in &ruleset.catalog.spells {
        let invalid_effect = !spell.has_valid_effects();
        if invalid_effect {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.invalid-spell-effect",
                message: format!("spell `{}` contains an invalid typed effect", spell.id),
                path: None,
            });
        }
        if matches!(
            spell.casting.targets,
            SpellTargets::VisibleLivingWithin { feet: 0 }
                | SpellTargets::VisibleCreatureWithin { feet: 0 }
                | SpellTargets::OpponentWithin { feet: 0 }
                | SpellTargets::BeingOrBeastWithin { feet: 0, .. }
        ) {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.invalid-spell-target-range",
                message: format!("spell `{}` must have a positive target range", spell.id),
                path: None,
            });
        }
        if let SpellTargets::BeingOrBeastWithin {
            beasts_from_slot, ..
        } = spell.casting.targets
            && (beasts_from_slot < spell.level || beasts_from_slot > 9)
        {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.invalid-spell-target-upcast",
                message: format!(
                    "spell `{}` must enable beast targets at a valid slot level",
                    spell.id
                ),
                path: None,
            });
        }
        let mut referenced_conditions = Vec::new();
        spell_effect_condition_ids(&spell.effects, &mut referenced_conditions);
        for effects in spell
            .cantrip_scaling
            .iter()
            .map(|scale| scale.additional_effects.as_slice())
            .chain(
                spell
                    .upcast
                    .iter()
                    .map(|step| step.additional_effects.as_slice()),
            )
        {
            spell_effect_condition_ids(effects, &mut referenced_conditions);
        }
        for condition in referenced_conditions {
            if !condition_ids.contains(condition.as_str()) {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "ruleset.missing-spell-condition",
                    message: format!(
                        "spell `{}` references undefined condition `{condition}`",
                        spell.id
                    ),
                    path: None,
                });
            }
        }
        let mut referenced_abilities = Vec::new();
        spell_effect_ability_ids(&spell.effects, &mut referenced_abilities);
        for effects in spell
            .cantrip_scaling
            .iter()
            .map(|scale| scale.additional_effects.as_slice())
            .chain(
                spell
                    .upcast
                    .iter()
                    .map(|step| step.additional_effects.as_slice()),
            )
        {
            spell_effect_ability_ids(effects, &mut referenced_abilities);
        }
        for ability in referenced_abilities {
            if !ability_ids.contains(ability.as_str()) {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "ruleset.missing-spell-save-ability",
                    message: format!(
                        "spell `{}` references undefined saving-throw ability `{ability}`",
                        spell.id
                    ),
                    path: None,
                });
            }
        }
    }
    let _magic_profile_ids = unique_ids(
        ruleset
            .catalog
            .magic_profiles
            .iter()
            .map(|profile| &profile.class_id),
        "class magic profile",
        &mut diagnostics,
    );
    let mut spell_grant_sources = class_ids.clone();
    spell_grant_sources.extend(option_ids.iter().copied());
    spell_grant_sources.extend(feature_ids.iter().copied());
    for profile in &ruleset.catalog.magic_profiles {
        if !class_ids.contains(profile.class_id.as_str()) {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.missing-magic-profile-class",
                message: format!(
                    "magic profile references missing class `{}`",
                    profile.class_id
                ),
                path: None,
            });
        }
        if profile.maximum_spell_level > 9 {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.invalid-magic-maximum-level",
                message: format!(
                    "magic profile for `{}` exceeds spell level 9",
                    profile.class_id
                ),
                path: None,
            });
        }
        if let Some(flexible) = &profile.flexible_casting {
            if flexible.minimum_class_level == 0
                || !profile.class_progression.iter().any(|row| {
                    row.class_level == flexible.minimum_class_level && row.sorcery_points > 0
                })
            {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "ruleset.invalid-flexible-casting-unlock",
                    message: format!(
                        "Flexible Casting for `{}` must unlock at a class level with Sorcery Points",
                        profile.class_id
                    ),
                    path: None,
                });
            }
            if flexible.create_slot_costs.is_empty() {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "ruleset.empty-flexible-casting-costs",
                    message: format!(
                        "Flexible Casting for `{}` must define at least one slot cost",
                        profile.class_id
                    ),
                    path: None,
                });
            }
            for (slot_level, points) in &flexible.create_slot_costs {
                if *slot_level == 0 || *slot_level > profile.maximum_spell_level || *points == 0 {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-flexible-casting-cost",
                        message: format!(
                            "Flexible Casting for `{}` has invalid level {slot_level} or point cost {points}",
                            profile.class_id
                        ),
                        path: None,
                    });
                }
            }
            let sorcery_resources = ruleset
                .catalog
                .resources
                .iter()
                .filter(|resource| {
                    formula_uses_sorcery_points(&resource.maximum, &profile.class_id)
                })
                .count();
            if sorcery_resources != 1 {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "ruleset.flexible-casting-resource-count",
                    message: format!(
                        "Flexible Casting for `{}` requires exactly one Sorcery Point resource; found {sorcery_resources}",
                        profile.class_id
                    ),
                    path: None,
                });
            }
        }
        if let Some(fierce) = &profile.fierce_spell {
            if fierce.minimum_class_level == 0
                || !profile.class_progression.iter().any(|row| {
                    row.class_level == fierce.minimum_class_level && row.sorcery_points > 0
                })
            {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "ruleset.invalid-fierce-spell-unlock",
                    message: format!(
                        "Fierce Spell for `{}` must unlock at a class level with Sorcery Points",
                        profile.class_id
                    ),
                    path: None,
                });
            }
            if fierce.maximum_level_increase == 0
                || fierce.maximum_level_increase > profile.maximum_spell_level
                || fierce.sorcery_points_per_level == 0
            {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "ruleset.invalid-fierce-spell-cost",
                    message: format!(
                        "Fierce Spell for `{}` must define a positive level limit, per-level cost, and supported spell level",
                        profile.class_id
                    ),
                    path: None,
                });
            }
            let sorcery_resources = ruleset
                .catalog
                .resources
                .iter()
                .filter(|resource| {
                    formula_uses_sorcery_points(&resource.maximum, &profile.class_id)
                })
                .count();
            if sorcery_resources != 1 {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "ruleset.fierce-spell-resource-count",
                    message: format!(
                        "Fierce Spell for `{}` requires exactly one Sorcery Point resource; found {sorcery_resources}",
                        profile.class_id
                    ),
                    path: None,
                });
            }
        }

        let mut grant_sources = BTreeSet::new();
        for grant in &profile.spell_grants {
            if !grant_sources.insert(grant.source.as_str()) {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "ruleset.duplicate-magic-grant-source",
                    message: format!(
                        "magic profile for `{}` repeats grant source `{}`",
                        profile.class_id, grant.source
                    ),
                    path: None,
                });
            }
            if !spell_grant_sources.contains(grant.source.as_str()) {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "ruleset.missing-magic-grant-source",
                    message: format!(
                        "magic profile for `{}` references missing grant source `{}`",
                        profile.class_id, grant.source
                    ),
                    path: None,
                });
            }
            if grant.spells.is_empty() {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "ruleset.empty-magic-grant",
                    message: format!(
                        "magic profile for `{}` has an empty grant from `{}`",
                        profile.class_id, grant.source
                    ),
                    path: None,
                });
            }
            let mut granted_spells = BTreeSet::new();
            for spell in &grant.spells {
                if !granted_spells.insert(spell.as_str()) {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.duplicate-magic-grant-spell",
                        message: format!(
                            "magic profile for `{}` repeats spell `{spell}` in grant `{}`",
                            profile.class_id, grant.source
                        ),
                        path: None,
                    });
                }
                if !spell_ids.contains(spell.as_str()) {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.missing-magic-grant-spell",
                        message: format!(
                            "magic profile for `{}` grants missing spell `{spell}`",
                            profile.class_id
                        ),
                        path: None,
                    });
                }
            }
        }

        let mut progression_levels = BTreeSet::new();
        for progression in &profile.slot_progression {
            if progression.class_level == 0
                || progression.class_level > ruleset.manifest.capabilities.maximum_level
                || !progression_levels.insert(progression.class_level)
                || progression.maxima.iter().enumerate().any(|(index, slots)| {
                    *slots > 0 && index >= usize::from(profile.maximum_spell_level)
                })
            {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "ruleset.invalid-magic-slot-progression",
                    message: format!(
                        "magic profile for `{}` has an invalid slot progression at class level {}",
                        profile.class_id, progression.class_level
                    ),
                    path: None,
                });
            }
        }
        validate_class_magic_progression(
            profile,
            ruleset.manifest.capabilities.maximum_level,
            &ruleset.catalog,
            &mut diagnostics,
        );
        validate_metamagic_category(profile, &ruleset.catalog, &mut diagnostics);
    }
    let mut bonus_grant_keys = BTreeSet::new();
    for grant in &ruleset.catalog.bonus_spell_grants {
        let source_kind = match grant.source_kind {
            BonusSpellSourceKind::Selection => "selection",
            BonusSpellSourceKind::Feature => "feature",
        };
        let source_exists = match grant.source_kind {
            BonusSpellSourceKind::Selection => option_ids.contains(grant.source.as_str()),
            BonusSpellSourceKind::Feature => feature_ids.contains(grant.source.as_str()),
        };
        if !source_exists {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.missing-bonus-spell-source",
                message: format!(
                    "bonus spell grant references missing {source_kind} `{}`",
                    grant.source
                ),
                path: None,
            });
        }
        if grant.slot_level.is_some_and(|slot_level| slot_level > 9) {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.invalid-bonus-spell-slot-level",
                message: format!(
                    "bonus spell grant from `{}` has unsupported slot level {}",
                    grant.source,
                    grant.slot_level.unwrap_or_default()
                ),
                path: None,
            });
        }
        if !bonus_grant_keys.insert((grant.source.as_str(), source_kind, grant.slot_level)) {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.duplicate-bonus-spell-grant",
                message: format!(
                    "bonus spell source `{}` repeats slot-level grant {:?}",
                    grant.source, grant.slot_level
                ),
                path: None,
            });
        }
        if grant.spells.is_empty() {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.empty-bonus-spell-grant",
                message: format!("bonus spell grant from `{}` has no spells", grant.source),
                path: None,
            });
        }
        let mut spells_in_grant = BTreeSet::new();
        for spell_id in &grant.spells {
            if !spells_in_grant.insert(spell_id.as_str()) {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "ruleset.duplicate-bonus-spell",
                    message: format!(
                        "bonus spell grant from `{}` repeats spell `{spell_id}`",
                        grant.source
                    ),
                    path: None,
                });
            }
            let Some(spell) = ruleset
                .catalog
                .spells
                .iter()
                .find(|spell| spell.id == *spell_id)
            else {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "ruleset.missing-bonus-spell",
                    message: format!(
                        "bonus spell grant from `{}` references missing spell `{spell_id}`",
                        grant.source
                    ),
                    path: None,
                });
                continue;
            };
            if grant
                .slot_level
                .is_some_and(|slot_level| spell.level != slot_level)
            {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "ruleset.bonus-spell-level-mismatch",
                    message: format!(
                        "bonus spell `{spell_id}` has level {}, but its grant requires slot level {}",
                        spell.level, grant.slot_level.unwrap_or_default()
                    ),
                    path: None,
                });
            }
        }
    }
    for class in &ruleset.catalog.classes {
        if class.hit_die < 2
            || (class.hit_point_ability.is_some() && class.hit_die > u16::from(u8::MAX))
        {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.invalid-class-hit-die",
                message: format!("class `{}` has an invalid hit die", class.id),
                path: None,
            });
        }
        if let Some(ability) = &class.hit_point_ability
            && !ability_ids.contains(ability.as_str())
        {
            missing_reference("class hit point ability", ability, &mut diagnostics);
        }
        validate_predicates(
            &class.prerequisites,
            &ability_ids,
            &option_ids,
            &feature_ids,
            &mut diagnostics,
        );
        validate_predicates(
            &class.multiclass_prerequisites,
            &ability_ids,
            &option_ids,
            &feature_ids,
            &mut diagnostics,
        );
    }

    for category in &ruleset.catalog.creation_categories {
        if category.minimum > category.maximum {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.invalid-choice-count",
                message: format!("category `{}` has minimum above maximum", category.id),
                path: None,
            });
        }
        for option in &category.options {
            if !option_ids.contains(option.as_str()) {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "ruleset.missing-category-option",
                    message: format!(
                        "category `{}` references missing option `{option}`",
                        category.id
                    ),
                    path: None,
                });
            }
        }
    }

    for step in &ruleset.catalog.creation_steps {
        if let storyforge_core::CreationStepKind::Category(category) = &step.kind
            && !category_ids.contains(category.as_str())
        {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.missing-step-category",
                message: format!(
                    "creation step `{}` references missing category `{category}`",
                    step.id
                ),
                path: None,
            });
        }
        validate_predicates(
            &step.prerequisites,
            &ability_ids,
            &option_ids,
            &feature_ids,
            &mut diagnostics,
        );
    }

    for option in &ruleset.catalog.options {
        if !category_ids.contains(option.category.as_str()) {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.missing-option-category",
                message: format!(
                    "option `{}` references missing category `{}`",
                    option.id, option.category
                ),
                path: None,
            });
        }
        for feature in &option.features {
            if !feature_ids.contains(feature.as_str()) {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "ruleset.missing-option-feature",
                    message: format!("option `{}` grants missing feature `{feature}`", option.id),
                    path: None,
                });
            }
        }
        validate_predicates(
            &option.prerequisites,
            &ability_ids,
            &option_ids,
            &feature_ids,
            &mut diagnostics,
        );
        validate_effects(
            &option.effects,
            &ability_ids,
            &category_ids,
            &feature_ids,
            &resource_ids,
            &skill_ids,
            &spell_ids,
            &item_ids,
            &derived_ids,
            &class_ids,
            &magic_profile_class_ids,
            &mut diagnostics,
        );
        for detail in &option.details {
            if let storyforge_core::OptionDetailBlock::Table { columns, rows, .. } = detail {
                if columns.is_empty() {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.empty-detail-table",
                        message: format!(
                            "option `{}` has a detail table without columns",
                            option.id
                        ),
                        path: None,
                    });
                }
                if rows.iter().any(|row| row.len() != columns.len()) {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-detail-table-row",
                        message: format!(
                            "option `{}` has a detail table row with the wrong cell count",
                            option.id
                        ),
                        path: None,
                    });
                }
            }
        }
    }
    for feature in &ruleset.catalog.features {
        validate_predicates(
            &feature.prerequisites,
            &ability_ids,
            &option_ids,
            &feature_ids,
            &mut diagnostics,
        );
        validate_effects(
            &feature.effects,
            &ability_ids,
            &category_ids,
            &feature_ids,
            &resource_ids,
            &skill_ids,
            &spell_ids,
            &item_ids,
            &derived_ids,
            &class_ids,
            &magic_profile_class_ids,
            &mut diagnostics,
        );
    }
    for resource in &ruleset.catalog.resources {
        validate_formula(
            &resource.maximum,
            &ability_ids,
            &class_ids,
            &magic_profile_class_ids,
            &derived_ids,
            &mut diagnostics,
        );
        if let Some(recovery) = &resource.short_rest_recovery {
            if !class_ids.contains(recovery.class_id.as_str()) {
                missing_reference(
                    "short-rest recovery class",
                    &recovery.class_id,
                    &mut diagnostics,
                );
            }
            if recovery.amount == 0 || !(1..=20).contains(&recovery.minimum_class_level) {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "ruleset.invalid-short-rest-resource-recovery",
                    message: format!(
                        "resource `{}` must restore a positive amount at a class level from 1 through 20",
                        resource.id
                    ),
                    path: None,
                });
            }
        }
    }
    for derived in &ruleset.catalog.derived {
        validate_formula(
            &derived.formula,
            &ability_ids,
            &class_ids,
            &magic_profile_class_ids,
            &derived_ids,
            &mut diagnostics,
        );
    }
    validate_derived_cycles(&ruleset.catalog.derived, &mut diagnostics);

    unique_ids(
        ruleset.sheet.sections.iter().map(|section| &section.id),
        "sheet section",
        &mut diagnostics,
    );
    let mut field_ids = BTreeSet::new();
    for section in &ruleset.sheet.sections {
        for field in &section.fields {
            if !field_ids.insert(field.id.as_str()) {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "ruleset.duplicate-sheet-field",
                    message: format!("sheet repeats field ID `{}`", field.id),
                    path: None,
                });
            }
            if field.source.trim().is_empty() {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "ruleset.empty-sheet-source",
                    message: format!("sheet field `{}` has no source", field.id),
                    path: None,
                });
            }
        }
    }

    diagnostics
}

fn validate_metamagic_category(
    profile: &ClassMagicProfile,
    catalog: &RulesetCatalog,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let required_options = profile
        .class_progression
        .iter()
        .map(|row| row.metamagic_options)
        .max()
        .unwrap_or(0);
    let Some(category_id) = &profile.metamagic_category else {
        if required_options > 0 {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.missing-metamagic-category",
                message: format!(
                    "magic profile for `{}` grants Metamagic options but has no choice category",
                    profile.class_id
                ),
                path: None,
            });
        }
        return;
    };

    let Some(category) = catalog
        .creation_categories
        .iter()
        .find(|category| &category.id == category_id)
    else {
        diagnostics.push(Diagnostic {
            severity: Severity::Error,
            code: "ruleset.missing-metamagic-category",
            message: format!(
                "magic profile for `{}` references missing Metamagic category `{category_id}`",
                profile.class_id
            ),
            path: None,
        });
        return;
    };

    if category.kind != CharacterChoiceKind::Metamagic {
        diagnostics.push(Diagnostic {
            severity: Severity::Error,
            code: "ruleset.invalid-metamagic-category",
            message: format!(
                "category `{category_id}` used by `{}` must have kind Metamagic",
                profile.class_id
            ),
            path: None,
        });
    }
    let unique_options = category.options.iter().collect::<BTreeSet<_>>();
    if unique_options.len() != category.options.len() {
        diagnostics.push(Diagnostic {
            severity: Severity::Error,
            code: "ruleset.duplicate-metamagic-option",
            message: format!("category `{category_id}` repeats a Metamagic option"),
            path: None,
        });
    }
    if unique_options.len() < usize::from(required_options) {
        diagnostics.push(Diagnostic {
            severity: Severity::Error,
            code: "ruleset.insufficient-metamagic-options",
            message: format!(
                "category `{category_id}` has fewer options than `{}` can learn",
                profile.class_id
            ),
            path: None,
        });
    }
}

fn validate_metamagic_option_metadata(catalog: &RulesetCatalog, diagnostics: &mut Vec<Diagnostic>) {
    for option in &catalog.options {
        let is_metamagic = catalog.creation_categories.iter().any(|category| {
            category.id == option.category && category.kind == CharacterChoiceKind::Metamagic
        });
        match (&option.metamagic, is_metamagic) {
            (None, true) => diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.missing-metamagic-rules",
                message: format!(
                    "Metamagic option `{}` has no typed cost and compatibility rules",
                    option.id
                ),
                path: None,
            }),
            (Some(_), false) => diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.unexpected-metamagic-rules",
                message: format!(
                    "non-Metamagic option `{}` defines Metamagic rules",
                    option.id
                ),
                path: None,
            }),
            (Some(rules), true) => {
                if matches!(rules.cost, MetamagicPointCost::Fixed(0)) {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-metamagic-cost",
                        message: format!(
                            "Metamagic option `{}` must cost at least one Sorcery Point",
                            option.id
                        ),
                        path: None,
                    });
                }

                for transformation in &rules.transformations {
                    match transformation {
                        MetamagicTransformation::DoubleConditionDuration {
                            minimum_rounds,
                            maximum_rounds,
                        } if *minimum_rounds == 0 || maximum_rounds < minimum_rounds => {
                            diagnostics.push(Diagnostic {
                                severity: Severity::Error,
                                code: "ruleset.invalid-metamagic-transformation",
                                message: format!(
                                    "Metamagic option `{}` has an invalid condition-duration range",
                                    option.id
                                ),
                                path: None,
                            });
                        }
                        MetamagicTransformation::DoubleConditionDuration { .. } => {}
                    }
                }

                let mut seen = BTreeSet::new();
                for compatible_id in &rules.compatible_with {
                    let compatible_option = catalog
                        .options
                        .iter()
                        .find(|candidate| &candidate.id == compatible_id);
                    if compatible_id == &option.id
                        || !seen.insert(compatible_id)
                        || !compatible_option.is_some_and(|candidate| {
                            candidate.category == option.category && candidate.metamagic.is_some()
                        })
                    {
                        diagnostics.push(Diagnostic {
                            severity: Severity::Error,
                            code: "ruleset.invalid-metamagic-compatibility",
                            message: format!(
                                "Metamagic option `{}` has a duplicate, self, or non-matching compatibility reference `{compatible_id}`",
                                option.id
                            ),
                            path: None,
                        });
                    }
                }
            }
            (None, false) => {}
        }
    }
}

fn validate_class_magic_progression(
    profile: &ClassMagicProfile,
    maximum_class_level: u8,
    catalog: &RulesetCatalog,
    diagnostics: &mut Vec<Diagnostic>,
) {
    if profile.class_progression.is_empty() {
        return;
    }

    let mut levels = BTreeSet::new();
    let mut previous: Option<&ClassMagicProgression> = None;
    let mut invalid = !profile.slot_progression.is_empty();
    for progression in &profile.class_progression {
        invalid |= progression.class_level == 0
            || progression.class_level > maximum_class_level
            || !levels.insert(progression.class_level)
            || !(1..=10).contains(&progression.proficiency_bonus)
            || (progression.class_level == 1 && progression.spell_replacements_on_level_up != 0)
            || progression
                .slot_maxima
                .iter()
                .enumerate()
                .any(|(index, slots)| {
                    *slots > 0 && index >= usize::from(profile.maximum_spell_level)
                });

        validate_level_up_choice_grants(profile, progression, catalog, diagnostics);

        if let Some(previous) = previous {
            let exchangeable_spells = u16::from(previous.spells_known)
                + if profile.allow_cantrip_replacements {
                    u16::from(previous.cantrips_known)
                } else {
                    0
                };
            invalid |= progression.class_level <= previous.class_level
                || u16::from(progression.spell_replacements_on_level_up) > exchangeable_spells
                || progression.proficiency_bonus < previous.proficiency_bonus
                || progression.cantrips_known < previous.cantrips_known
                || progression.spells_known < previous.spells_known
                || progression.sorcery_points < previous.sorcery_points
                || progression.metamagic_options < previous.metamagic_options
                || progression
                    .slot_maxima
                    .iter()
                    .zip(previous.slot_maxima)
                    .any(|(current, old)| *current < old);
        }
        previous = Some(progression);
    }

    if invalid {
        diagnostics.push(Diagnostic {
            severity: Severity::Error,
            code: "ruleset.invalid-class-magic-progression",
            message: format!(
                "magic profile for `{}` has conflicting, invalid, or decreasing class progression data",
                profile.class_id
            ),
            path: None,
        });
    }

    let complete = levels.len() == usize::from(maximum_class_level)
        && (1..=maximum_class_level).all(|level| levels.contains(&level));
    if !complete {
        diagnostics.push(Diagnostic {
            severity: Severity::Error,
            code: "ruleset.incomplete-class-magic-progression",
            message: format!(
                "magic profile for `{}` must define one progression row for every class level from 1 through {maximum_class_level}",
                profile.class_id
            ),
            path: None,
        });
    }
}

fn validate_level_up_choice_grants(
    profile: &ClassMagicProfile,
    progression: &ClassMagicProgression,
    catalog: &RulesetCatalog,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let abilities = catalog
        .abilities
        .iter()
        .map(|ability| ability.id.as_str())
        .collect::<BTreeSet<_>>();
    let options = catalog
        .options
        .iter()
        .map(|option| option.id.as_str())
        .collect::<BTreeSet<_>>();
    let features = catalog
        .features
        .iter()
        .map(|feature| feature.id.as_str())
        .collect::<BTreeSet<_>>();
    let mut choice_categories = BTreeSet::new();
    for grant in &progression.feature_choices {
        validate_predicates(
            &grant.prerequisites,
            &abilities,
            &options,
            &features,
            diagnostics,
        );
        if !choice_categories.insert(grant.category.as_str())
            || grant.minimum > grant.maximum
            || grant.maximum == 0
        {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.invalid-class-feature-choice",
                message: format!(
                    "magic profile for `{}` has an invalid feature-choice grant at class level {}",
                    profile.class_id, progression.class_level
                ),
                path: None,
            });
            continue;
        }
        let Some(category) = catalog
            .creation_categories
            .iter()
            .find(|category| category.id == grant.category)
        else {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.missing-class-feature-choice-category",
                message: format!(
                    "magic profile for `{}` grants a missing feature-choice category `{}`",
                    profile.class_id, grant.category
                ),
                path: None,
            });
            continue;
        };
        let option_count = category.options.iter().collect::<BTreeSet<_>>().len();
        if category.kind == CharacterChoiceKind::Metamagic
            || usize::from(grant.maximum) > option_count
        {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.invalid-class-feature-choice",
                message: format!(
                    "magic profile for `{}` has an invalid feature-choice category `{}` at class level {}",
                    profile.class_id, grant.category, progression.class_level
                ),
                path: None,
            });
        }
        if let Some(spell_level) = grant.spell_level {
            let spells_match = category.kind == CharacterChoiceKind::Spell
                && (1..=9).contains(&spell_level)
                && category.options.iter().all(|option_id| {
                    catalog
                        .spells
                        .iter()
                        .any(|spell| spell.id == *option_id && spell.level == spell_level)
                });
            if !spells_match {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "ruleset.invalid-class-spell-choice",
                    message: format!(
                        "magic profile for `{}` grants spell choices from `{}` that do not all reference level-{spell_level} spells",
                        profile.class_id, grant.category
                    ),
                    path: None,
                });
            }
        }
    }
}

fn load_ruleset_data<T: for<'de> Deserialize<'de>>(path: &Path) -> Result<T, ContentError> {
    let text = fs::read_to_string(path).map_err(|source| ContentError::Read {
        path: path.to_path_buf(),
        source,
    })?;
    ron::from_str(&text).map_err(|source| ContentError::RulesetData {
        path: path.to_path_buf(),
        source: Box::new(source),
    })
}

fn unique_ids<'a>(
    ids: impl Iterator<Item = &'a ContentId>,
    label: &str,
    diagnostics: &mut Vec<Diagnostic>,
) -> BTreeSet<&'a str> {
    let mut unique = BTreeSet::new();
    for id in ids {
        if !unique.insert(id.as_str()) {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.duplicate-id",
                message: format!("{label} ID `{id}` appears more than once"),
                path: None,
            });
        }
    }
    unique
}

fn validate_predicates(
    predicates: &[RulePredicate],
    abilities: &BTreeSet<&str>,
    options: &BTreeSet<&str>,
    features: &BTreeSet<&str>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    for predicate in predicates {
        match predicate {
            RulePredicate::HasOption(id) if !options.contains(id.as_str()) => {
                missing_reference("predicate option", id, diagnostics);
            }
            RulePredicate::HasFeature(id) if !features.contains(id.as_str()) => {
                missing_reference("predicate feature", id, diagnostics);
            }
            RulePredicate::MinimumAbility { ability, .. }
                if !abilities.contains(ability.as_str()) =>
            {
                missing_reference("predicate ability", ability, diagnostics);
            }
            RulePredicate::All(children) | RulePredicate::Any(children) => {
                validate_predicates(children, abilities, options, features, diagnostics);
            }
            RulePredicate::Not(child) => validate_predicates(
                std::slice::from_ref(child),
                abilities,
                options,
                features,
                diagnostics,
            ),
            RulePredicate::HasOption(_)
            | RulePredicate::HasFeature(_)
            | RulePredicate::MinimumAbility { .. }
            | RulePredicate::MinimumLevel(_) => {}
        }
    }
}

#[expect(
    clippy::too_many_arguments,
    reason = "effect validation passes each typed reference set explicitly"
)]
fn validate_effects(
    effects: &[AtomicEffect],
    abilities: &BTreeSet<&str>,
    categories: &BTreeSet<&str>,
    features: &BTreeSet<&str>,
    resources: &BTreeSet<&str>,
    skills: &BTreeSet<&str>,
    spells: &BTreeSet<&str>,
    items: &BTreeSet<&str>,
    derived: &BTreeSet<&str>,
    classes: &BTreeSet<&str>,
    magic_profiles: &BTreeSet<&str>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    for effect in effects {
        match effect {
            AtomicEffect::AdjustAbility { ability, .. }
            | AtomicEffect::SetCastingAbility(ability)
                if !abilities.contains(ability.as_str()) =>
            {
                missing_reference("effect ability", ability, diagnostics);
            }
            AtomicEffect::GrantFeature(feature) if !features.contains(feature.as_str()) => {
                missing_reference("effect feature", feature, diagnostics);
            }
            AtomicEffect::GrantResource { resource, maximum } => {
                if !resources.contains(resource.as_str()) {
                    missing_reference("effect resource", resource, diagnostics);
                }
                validate_formula(
                    maximum,
                    abilities,
                    classes,
                    magic_profiles,
                    derived,
                    diagnostics,
                );
            }
            AtomicEffect::GrantFreeSpellCast {
                resource,
                cast_level,
            } => validate_free_spell_cast_effect(resource, *cast_level, resources, diagnostics),
            AtomicEffect::GrantSpellSlots { level, maximum } => {
                if *level == 0 {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-spell-slot-level",
                        message: "spell-slot grants must target level one or higher".to_owned(),
                        path: None,
                    });
                }
                validate_formula(
                    maximum,
                    abilities,
                    classes,
                    magic_profiles,
                    derived,
                    diagnostics,
                );
            }
            AtomicEffect::GrantChoice { category, .. }
                if !categories.contains(category.as_str()) =>
            {
                missing_reference("effect choice category", category, diagnostics);
            }
            AtomicEffect::GrantProficiency { domain, id }
                if *domain == storyforge_core::ProficiencyDomain::Skill
                    && !skills.contains(id.as_str()) =>
            {
                missing_reference("skill proficiency", id, diagnostics);
            }
            AtomicEffect::LearnSpell(spell) if !spells.contains(spell.as_str()) => {
                missing_reference("effect spell", spell, diagnostics);
            }
            AtomicEffect::GrantItem(item) if !items.contains(item.as_str()) => {
                missing_reference("effect inventory item", item, diagnostics);
            }
            AtomicEffect::AddModifier { value, .. } => {
                validate_formula(
                    value,
                    abilities,
                    classes,
                    magic_profiles,
                    derived,
                    diagnostics,
                );
            }
            AtomicEffect::SetHitDie { sides } if *sides < 2 => diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.invalid-hit-die",
                message: "hit die must have at least two sides".to_owned(),
                path: None,
            }),
            AtomicEffect::AdjustAbility { .. }
            | AtomicEffect::GrantProficiency { .. }
            | AtomicEffect::GrantFeature(_)
            | AtomicEffect::GrantChoice { .. }
            | AtomicEffect::GrantAbilityChoice { .. }
            | AtomicEffect::SetCastingAbility(_)
            | AtomicEffect::SetHitDie { .. }
            | AtomicEffect::LearnSpell(_)
            | AtomicEffect::GrantItem(_) => {}
        }
    }
}

fn validate_free_spell_cast_effect(
    resource: &ContentId,
    cast_level: u8,
    resources: &BTreeSet<&str>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    if !resources.contains(resource.as_str()) {
        missing_reference("free-spell-cast resource", resource, diagnostics);
    }
    if !(1..=9).contains(&cast_level) {
        diagnostics.push(Diagnostic {
            severity: Severity::Error,
            code: "ruleset.invalid-free-spell-cast-level",
            message: format!(
                "free spell cast for resource `{resource}` must use a slot level from one to nine"
            ),
            path: None,
        });
    }
}

fn validate_formula(
    formula: &RuleFormula,
    abilities: &BTreeSet<&str>,
    classes: &BTreeSet<&str>,
    magic_profiles: &BTreeSet<&str>,
    derived: &BTreeSet<&str>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    match formula {
        RuleFormula::AbilityModifier(id) if !abilities.contains(id.as_str()) => {
            missing_reference("formula ability", id, diagnostics);
        }
        RuleFormula::ClassLevel(id) | RuleFormula::ClassHitPoints(id)
            if !classes.contains(id.as_str()) =>
        {
            missing_reference("formula class", id, diagnostics);
        }
        RuleFormula::ClassMagicProgression(class_id, _) => {
            if !classes.contains(class_id.as_str()) {
                missing_reference("formula class", class_id, diagnostics);
            }
            if !magic_profiles.contains(class_id.as_str()) {
                missing_reference("formula class magic profile", class_id, diagnostics);
            }
        }
        RuleFormula::Derived(id) if !derived.contains(id.as_str()) => {
            missing_reference("formula derived value", id, diagnostics);
        }
        RuleFormula::Add(children) | RuleFormula::Multiply(children) if children.is_empty() => {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.empty-formula",
                message: "add and multiply formulas require at least one term".to_owned(),
                path: None,
            });
        }
        RuleFormula::Add(children) | RuleFormula::Multiply(children) => {
            for child in children {
                validate_formula(
                    child,
                    abilities,
                    classes,
                    magic_profiles,
                    derived,
                    diagnostics,
                );
            }
        }
        RuleFormula::Minimum(left, right) | RuleFormula::Maximum(left, right) => {
            validate_formula(
                left,
                abilities,
                classes,
                magic_profiles,
                derived,
                diagnostics,
            );
            validate_formula(
                right,
                abilities,
                classes,
                magic_profiles,
                derived,
                diagnostics,
            );
        }
        RuleFormula::Constant(_)
        | RuleFormula::ProficiencyBonus
        | RuleFormula::TotalLevel
        | RuleFormula::AbilityModifier(_)
        | RuleFormula::ClassLevel(_)
        | RuleFormula::ClassHitPoints(_)
        | RuleFormula::Derived(_) => {}
    }
}

fn validate_derived_cycles(
    definitions: &[storyforge_core::DerivedDefinition],
    diagnostics: &mut Vec<Diagnostic>,
) {
    let formulas = definitions
        .iter()
        .map(|definition| (definition.id.as_str(), &definition.formula))
        .collect::<BTreeMap<_, _>>();
    let mut visited = BTreeSet::new();
    for id in formulas.keys().copied() {
        validate_derived_path(id, &formulas, &mut visited, &mut Vec::new(), diagnostics);
    }
}

fn validate_derived_path<'a>(
    id: &'a str,
    formulas: &BTreeMap<&'a str, &'a RuleFormula>,
    visited: &mut BTreeSet<&'a str>,
    active: &mut Vec<&'a str>,
    diagnostics: &mut Vec<Diagnostic>,
) {
    if active.contains(&id) {
        let start = active
            .iter()
            .position(|candidate| *candidate == id)
            .unwrap_or(0);
        let mut cycle = active[start..].join(" -> ");
        cycle.push_str(" -> ");
        cycle.push_str(id);
        diagnostics.push(Diagnostic {
            severity: Severity::Error,
            code: "ruleset.derived-cycle",
            message: format!("derived formulas contain a cycle: {cycle}"),
            path: None,
        });
        return;
    }
    if !visited.insert(id) {
        return;
    }
    let Some(formula) = formulas.get(id) else {
        return;
    };
    active.push(id);
    for child in formula_derived_ids(formula) {
        if formulas.contains_key(child.as_str()) {
            validate_derived_path(child.as_str(), formulas, visited, active, diagnostics);
        }
    }
    active.pop();
}

fn formula_derived_ids(formula: &RuleFormula) -> Vec<&ContentId> {
    match formula {
        RuleFormula::Derived(id) => vec![id],
        RuleFormula::Add(children) | RuleFormula::Multiply(children) => {
            children.iter().flat_map(formula_derived_ids).collect()
        }
        RuleFormula::Minimum(left, right) | RuleFormula::Maximum(left, right) => {
            let mut ids = formula_derived_ids(left);
            ids.extend(formula_derived_ids(right));
            ids
        }
        RuleFormula::Constant(_)
        | RuleFormula::AbilityModifier(_)
        | RuleFormula::ProficiencyBonus
        | RuleFormula::TotalLevel
        | RuleFormula::ClassLevel(_)
        | RuleFormula::ClassHitPoints(_)
        | RuleFormula::ClassMagicProgression(_, _) => Vec::new(),
    }
}

fn missing_reference(label: &str, id: &ContentId, diagnostics: &mut Vec<Diagnostic>) {
    diagnostics.push(Diagnostic {
        severity: Severity::Error,
        code: "ruleset.missing-reference",
        message: format!("{label} references missing ID `{id}`"),
        path: None,
    });
}

#[cfg(test)]
mod tests {
    use std::{
        collections::BTreeSet,
        path::{Path, PathBuf},
    };

    use storyforge_core::{
        Ability, AbilityGenerationMethod, AtomicEffect, BonusSpellSourceKind, CharacterAggregate,
        CharacterChoiceKind, CharacterCreationState, CharacterIdentity, ContentId, CreationCatalog,
        CreationCommand, CreationEvent, CreationStage, CreationStepKind, DerivedDefinition,
        DiceGroup, EquipmentSlot, InventoryItemRules, ItemDefinition, ItemKind, LevelUpChoiceGrant,
        RuleFormula, RulePredicate, RulesEdition, SpellEffect, SpellPreparation,
        SpellSlotProgression, SpellTargets, ability_adjustment_grants, apply_creation_events,
        apply_option, complete_configured_character, configured_creation_problems,
        creation_predicate_matches, creation_step_is_available, derive_character,
        handle_creation_command_with_catalog,
    };

    use super::{Severity, load_ruleset, validate_ruleset};

    #[derive(Clone, Copy)]
    struct CastingStyleFixture {
        class_id: &'static str,
        hit_die: u16,
        armor_class: i32,
        skill_options: [&'static str; 2],
        expected_skills: [&'static str; 4],
    }

    fn wands_wizards_level_one_fixtures() -> [CastingStyleFixture; 3] {
        [
            CastingStyleFixture {
                class_id: "ww.casting.willpower",
                hit_die: 10,
                armor_class: 13,
                skill_options: ["ww.training.intimidation", "ww.training.survival"],
                expected_skills: [
                    "ww.skill.intimidation",
                    "ww.skill.survival",
                    "ww.skill.insight",
                    "ww.skill.performance",
                ],
            },
            CastingStyleFixture {
                class_id: "ww.casting.technique",
                hit_die: 6,
                armor_class: 10,
                skill_options: ["ww.training.perception", "ww.training.stealth"],
                expected_skills: [
                    "ww.skill.perception",
                    "ww.skill.stealth",
                    "ww.skill.insight",
                    "ww.skill.performance",
                ],
            },
            CastingStyleFixture {
                class_id: "ww.casting.intellect",
                hit_die: 8,
                armor_class: 10,
                skill_options: ["ww.training.medicine", "ww.training.muggle_studies"],
                expected_skills: [
                    "ww.skill.medicine",
                    "ww.skill.muggle_studies",
                    "ww.skill.insight",
                    "ww.skill.performance",
                ],
            },
        ]
    }

    fn is_conditional_wands_wizards_category(
        category: &storyforge_core::CreationCategoryDefinition,
    ) -> bool {
        matches!(
            category.id.as_str(),
            "ww.category.school_feature"
                | "ww.category.auror-training-skills"
                | "ww.category.natural-remedies-skill"
        )
    }

    fn add_first_school_feature(
        selections: &mut std::collections::BTreeMap<ContentId, Vec<ContentId>>,
    ) {
        selections.insert(
            ContentId::new("ww.category.school_feature").unwrap(),
            vec![ContentId::new("ww.school_feature.charms.called-shot").unwrap()],
        );
    }

    fn ruleset_path(name: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../rulesets")
            .join(name)
    }

    #[test]
    fn bundled_rulesets_should_load_without_diagnostics() {
        for name in ["dnd-5e-2014-srd", "dnd-5e-2024-srd", "wands-wizards"] {
            let ruleset = load_ruleset(&ruleset_path(name)).expect("bundled ruleset should load");
            assert_eq!(validate_ruleset(&ruleset), Vec::new(), "ruleset {name}");
        }
    }

    #[test]
    fn wands_wizards_packs_configure_technique_sorcery_restoration() {
        let academy_path =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo/ruleset");
        for path in [ruleset_path("wands-wizards"), academy_path] {
            let ruleset = load_ruleset(&path).expect("W&W ruleset should load");
            let sorcery_points = ruleset
                .catalog
                .resources
                .iter()
                .find(|resource| resource.id.as_str() == "ww.resource.sorcery_points")
                .expect("W&W should define Sorcery Points");
            assert_eq!(sorcery_points.recovery.as_deref(), Some("long-rest"));
            let recovery = sorcery_points
                .short_rest_recovery
                .as_ref()
                .expect("Technique should restore Sorcery Points after a short rest");
            assert_eq!(recovery.class_id.as_str(), "ww.casting.technique");
            assert_eq!(recovery.minimum_class_level, 20);
            assert_eq!(recovery.amount, 4);
        }
    }

    #[test]
    fn bundled_srd_rulesets_define_xp_thresholds_through_level_twenty() {
        for name in ["dnd-5e-2014-srd", "dnd-5e-2024-srd"] {
            let ruleset = load_ruleset(&ruleset_path(name)).unwrap();
            let experience = &ruleset.catalog.experience;
            assert_eq!(experience.threshold_for_level(1), Some(0));
            assert_eq!(experience.threshold_for_level(2), Some(300));
            assert_eq!(experience.threshold_for_level(20), Some(355_000));
            assert_eq!(experience.threshold_for_level(21), None);
        }
    }

    #[test]
    fn validates_xp_thresholds_and_positive_rewards() {
        let mut ruleset = load_ruleset(&ruleset_path("dnd-5e-2014-srd")).unwrap();
        let experience = &mut ruleset.catalog.experience;
        experience.thresholds[2] = experience.thresholds[1];
        experience
            .awards
            .insert(ContentId::new("test.xp.empty").unwrap(), 0);
        let diagnostics = validate_ruleset(&ruleset);
        assert!(
            diagnostics
                .iter()
                .any(|diagnostic| diagnostic.code == "ruleset.invalid-experience-thresholds")
        );
        assert!(
            diagnostics
                .iter()
                .any(|diagnostic| diagnostic.code == "ruleset.invalid-experience-award")
        );
    }

    #[test]
    fn ruleset_validation_rejects_malformed_spell_effect_dice() {
        let path = ruleset_path("wands-wizards");
        let mut ruleset = load_ruleset(&path).expect("the W&W ruleset should load");
        let spell_id = ruleset
            .catalog
            .spells
            .first()
            .expect("the W&W ruleset contains spells")
            .id
            .clone();
        let spell = ruleset
            .catalog
            .spells
            .first_mut()
            .expect("the W&W ruleset contains spells");
        spell.effects.push(SpellEffect::Damage {
            dice: vec![DiceGroup { count: 0, sides: 6 }],
            damage_type: ContentId::new("ww.damage.force").expect("valid damage ID"),
            double_damage_to_magic_resistance: false,
        });

        let diagnostics = validate_ruleset(&ruleset);

        assert!(diagnostics.iter().any(|diagnostic| {
            diagnostic.code == "ruleset.invalid-spell-effect"
                && diagnostic.message.contains(&spell_id.to_string())
        }));
    }

    #[test]
    fn ruleset_validation_rejects_invalid_auto_failed_saves_and_beast_slot_thresholds() {
        let mut ruleset =
            load_ruleset(&ruleset_path("wands-wizards")).expect("the W&W ruleset should load");
        let paralyzed = ruleset
            .catalog
            .conditions
            .iter_mut()
            .find(|condition| condition.id.as_str() == "ww.condition.petrificus-paralyzed")
            .expect("the paralyzed condition should exist");
        let strength = ContentId::new("core.ability.strength").expect("valid ability ID");
        paralyzed.auto_fail_saves = vec![strength.clone(), strength];

        let petrificus = ruleset
            .catalog
            .spells
            .iter_mut()
            .find(|spell| spell.id.as_str() == "ww.spell.petrificus-totalus")
            .expect("Petrificus Totalus should exist");
        if let SpellTargets::BeingOrBeastWithin {
            beasts_from_slot, ..
        } = &mut petrificus.casting.targets
        {
            *beasts_from_slot = 10;
        } else {
            panic!("Petrificus Totalus should define a beast slot threshold");
        }

        let diagnostics = validate_ruleset(&ruleset);

        assert!(diagnostics.iter().any(|diagnostic| {
            diagnostic.code == "ruleset.invalid-condition"
                && diagnostic
                    .message
                    .contains("ww.condition.petrificus-paralyzed")
        }));
        assert!(diagnostics.iter().any(|diagnostic| {
            diagnostic.code == "ruleset.invalid-spell-target-upcast"
                && diagnostic.message.contains("ww.spell.petrificus-totalus")
        }));

        let paralyzed = ruleset
            .catalog
            .conditions
            .iter_mut()
            .find(|condition| condition.id.as_str() == "ww.condition.petrificus-paralyzed")
            .expect("the paralyzed condition should exist");
        paralyzed.auto_fail_saves = vec![ContentId::new("core.ability.missing").unwrap()];
        assert!(validate_ruleset(&ruleset).iter().any(|diagnostic| {
            diagnostic.code == "ruleset.invalid-condition"
                && diagnostic
                    .message
                    .contains("ww.condition.petrificus-paralyzed")
        }));
    }

    #[test]
    fn ruleset_validation_rejects_invalid_on_hit_cantrip_scaling() {
        let path = ruleset_path("wands-wizards");
        let mut ruleset = load_ruleset(&path).expect("the W&W ruleset should load");
        let bombarda = ruleset
            .catalog
            .spells
            .iter_mut()
            .find(|spell| spell.id.as_str() == "ww.spell.bombarda")
            .expect("Bombarda should be in the W&W catalog");
        let [
            SpellEffect::RangedSpellAttack {
                on_hit_cantrip_scaling,
                ..
            },
        ] = bombarda.effects.as_mut_slice()
        else {
            panic!("Bombarda should have one ranged attack")
        };
        on_hit_cantrip_scaling.swap(0, 1);

        assert!(validate_ruleset(&ruleset).iter().any(|diagnostic| {
            diagnostic.code == "ruleset.invalid-spell-effect"
                && diagnostic.message.contains("ww.spell.bombarda")
        }));

        let mut ruleset = load_ruleset(&path).expect("the W&W ruleset should load");
        let bombarda_scale = ruleset
            .catalog
            .spells
            .iter()
            .find(|spell| spell.id.as_str() == "ww.spell.bombarda")
            .and_then(|spell| spell.effects.first())
            .and_then(|effect| match effect {
                SpellEffect::RangedSpellAttack {
                    on_hit_cantrip_scaling,
                    ..
                } => on_hit_cantrip_scaling.first().cloned(),
                _ => None,
            })
            .expect("Bombarda should define an on-hit scale");
        let stupefy = ruleset
            .catalog
            .spells
            .iter_mut()
            .find(|spell| spell.id.as_str() == "ww.spell.stupefy")
            .expect("Stupefy should be in the W&W catalog");
        if let [
            SpellEffect::RangedSpellAttack {
                on_hit_cantrip_scaling,
                ..
            },
        ] = stupefy.effects.as_mut_slice()
        {
            *on_hit_cantrip_scaling = vec![bombarda_scale];
        } else {
            panic!("Stupefy should have one ranged attack")
        }

        assert!(validate_ruleset(&ruleset).iter().any(|diagnostic| {
            diagnostic.code == "ruleset.invalid-spell-effect"
                && diagnostic.message.contains("ww.spell.stupefy")
        }));
    }

    #[test]
    fn ruleset_validation_rejects_a_zero_sided_spell_upcast_die() {
        let mut ruleset = load_ruleset(&ruleset_path("wands-wizards")).unwrap();
        let spell = ruleset
            .catalog
            .spells
            .iter_mut()
            .find(|spell| spell.id.as_str() == "ww.spell.episkey")
            .unwrap();
        let [
            SpellEffect::CastingAbilityHealing {
                extra_die_per_slot, ..
            },
        ] = spell.effects.as_mut_slice()
        else {
            panic!("Episkey should have one casting ability healing effect");
        };
        *extra_die_per_slot = Some(0);

        assert!(validate_ruleset(&ruleset).iter().any(|diagnostic| {
            diagnostic.code == "ruleset.invalid-spell-effect"
                && diagnostic.message.contains("ww.spell.episkey")
        }));
    }

    #[test]
    fn ruleset_validation_rejects_invalid_short_rest_resource_recovery() {
        let mut ruleset = load_ruleset(&ruleset_path("wands-wizards")).unwrap();
        {
            let resource = ruleset
                .catalog
                .resources
                .iter_mut()
                .find(|resource| resource.id.as_str() == "ww.resource.sorcery_points")
                .unwrap();
            resource.short_rest_recovery = Some(storyforge_core::ShortRestResourceRecovery {
                class_id: ContentId::new("ww.casting.technique").unwrap(),
                minimum_class_level: 21,
                amount: 0,
            });
        }
        let diagnostics = validate_ruleset(&ruleset);
        assert!(diagnostics.iter().any(|diagnostic| {
            diagnostic.code == "ruleset.invalid-short-rest-resource-recovery"
        }));

        ruleset
            .catalog
            .resources
            .iter_mut()
            .find(|resource| resource.id.as_str() == "ww.resource.sorcery_points")
            .unwrap()
            .short_rest_recovery = Some(storyforge_core::ShortRestResourceRecovery {
            class_id: ContentId::new("ww.casting.missing").unwrap(),
            minimum_class_level: 20,
            amount: 4,
        });
        assert!(
            validate_ruleset(&ruleset)
                .iter()
                .any(|diagnostic| diagnostic.code == "ruleset.missing-reference")
        );
    }

    #[test]
    fn ruleset_validation_rejects_invalid_ability_healing_parameters() {
        let mut ruleset = load_ruleset(&ruleset_path("wands-wizards")).unwrap();
        {
            let spell = ruleset
                .catalog
                .spells
                .iter_mut()
                .find(|spell| spell.id.as_str() == "ww.spell.ferula")
                .unwrap();
            let [
                SpellEffect::CastingAbilityHealing {
                    ability_modifier_multiplier,
                    ..
                },
            ] = spell.effects.as_mut_slice()
            else {
                panic!("Ferula should have one casting-ability healing effect");
            };
            *ability_modifier_multiplier = 0;
        }
        assert!(validate_ruleset(&ruleset).iter().any(|diagnostic| {
            diagnostic.code == "ruleset.invalid-spell-effect"
                && diagnostic.message.contains("ww.spell.ferula")
        }));

        {
            let spell = ruleset
                .catalog
                .spells
                .iter_mut()
                .find(|spell| spell.id.as_str() == "ww.spell.ferula")
                .unwrap();
            let [
                SpellEffect::CastingAbilityHealing {
                    ability_modifier_multiplier,
                    target_hp_at_most_percent,
                    ..
                },
            ] = spell.effects.as_mut_slice()
            else {
                panic!("Ferula should have one casting-ability healing effect");
            };
            *ability_modifier_multiplier = 2;
            *target_hp_at_most_percent = Some(101);
        }
        assert!(validate_ruleset(&ruleset).iter().any(|diagnostic| {
            diagnostic.code == "ruleset.invalid-spell-effect"
                && diagnostic.message.contains("ww.spell.ferula")
        }));
    }

    #[test]
    fn magic_profiles_reject_missing_classes_spells_and_duplicate_progression() {
        let mut ruleset = load_ruleset(&ruleset_path("wands-wizards"))
            .expect("Wands & Wizards ruleset should load");
        let profile = ruleset
            .catalog
            .magic_profiles
            .first_mut()
            .expect("Wands & Wizards should define class magic profiles");
        profile.class_id = ContentId::new("ww.casting.missing").expect("valid class ID");
        profile.maximum_spell_level = 10;
        profile.spell_grants[0].source =
            ContentId::new("ww.source.missing").expect("valid source ID");
        profile.spell_grants[0].spells[0] =
            ContentId::new("ww.spell.missing").expect("valid spell ID");
        profile.slot_progression.push(SpellSlotProgression {
            class_level: 1,
            maxima: profile.class_progression[0].slot_maxima,
        });
        let progression = profile.slot_progression[0].clone();
        profile.slot_progression.push(progression);
        profile.class_progression.clear();

        let codes = validate_ruleset(&ruleset)
            .into_iter()
            .map(|diagnostic| diagnostic.code)
            .collect::<Vec<_>>();

        assert!(codes.contains(&"ruleset.missing-magic-profile-class"));
        assert!(codes.contains(&"ruleset.invalid-magic-maximum-level"));
        assert!(codes.contains(&"ruleset.missing-magic-grant-source"));
        assert!(codes.contains(&"ruleset.missing-magic-grant-spell"));
        assert!(codes.contains(&"ruleset.invalid-magic-slot-progression"));
    }

    #[test]
    fn rejects_invalid_mending_tonic_dice_and_stack_profiles() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../campaigns/academy-demo/ruleset");
        let mut ruleset = load_ruleset(&path).unwrap();
        let index = ruleset
            .catalog
            .items
            .iter()
            .position(|item| item.id.as_str() == "academy.item.mending-tonic")
            .unwrap();
        let dose = &mut ruleset.catalog.items[index];
        assert_eq!(
            dose.use_effects[&storyforge_core::ItemQuality::Standard],
            dose.use_effects[&storyforge_core::ItemQuality::Exceptional],
        );
        let original = dose.clone();
        dose.use_effects
            .get_mut(&storyforge_core::ItemQuality::Flawed)
            .unwrap()
            .healing[0]
            .sides = 0;
        assert!(
            validate_ruleset(&ruleset)
                .iter()
                .any(|diagnostic| diagnostic.code == "ruleset.invalid-item-use")
        );
        ruleset.catalog.items[index] = original;
        ruleset.catalog.items[index]
            .inventory
            .as_mut()
            .unwrap()
            .stack_limit = Some(10);
        assert!(
            validate_ruleset(&ruleset)
                .iter()
                .any(|diagnostic| diagnostic.code == "ruleset.invalid-item-use")
        );
    }

    #[test]
    fn all_three_casting_styles_receive_the_source_flexible_casting_costs() {
        let academy = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../campaigns/academy-demo/ruleset");
        for path in [ruleset_path("wands-wizards"), academy] {
            let ruleset = load_ruleset(&path).unwrap();
            assert_eq!(ruleset.catalog.magic_profiles.len(), 3);
            for profile in &ruleset.catalog.magic_profiles {
                let flexible = profile
                    .flexible_casting
                    .as_ref()
                    .unwrap_or_else(|| panic!("{} should have Flexible Casting", profile.class_id));
                assert_eq!(flexible.minimum_class_level, 2);
                assert_eq!(
                    flexible.create_slot_costs,
                    [(1, 2), (2, 3), (3, 5), (4, 6), (5, 7)].into()
                );
            }
        }
    }

    #[test]
    fn wands_wizards_fixed_hit_point_growth_matches_each_class() {
        let mut ruleset =
            load_ruleset(&ruleset_path("wands-wizards")).expect("ruleset should load");
        let constitution = ContentId::new("core.ability.constitution").unwrap();
        let maximum = ContentId::new("core.derived.max_hit_points").unwrap();
        for (slug, die, gain) in [
            ("willpower", 10, 6),
            ("technique", 6, 4),
            ("intellect", 8, 5),
        ] {
            let id = ContentId::new(format!("ww.casting.{slug}")).unwrap();
            let mut character = storyforge_core::CharacterAggregate::new(
                ruleset.manifest.id.clone(),
                ruleset.fingerprint.clone(),
            );
            character.abilities.insert(constitution.clone(), 14);
            character.classes.push(storyforge_core::ClassLevel {
                class_id: id,
                level: 1,
                hit_die: die,
            });
            let first_level =
                storyforge_core::derive_character(&character, &ruleset.catalog).unwrap();
            assert_eq!(first_level.values[&maximum], i32::from(die) + 2);
            character.classes[0].level = 3;
            let later = storyforge_core::derive_character(&character, &ruleset.catalog).unwrap();
            assert_eq!(later.values[&maximum], i32::from(die) + 2 + 2 * (gain + 2));
        }
        ruleset.catalog.classes[0].hit_point_ability =
            Some(ContentId::new("test.ability.missing").unwrap());
        let diagnostics = validate_ruleset(&ruleset);
        assert!(
            diagnostics
                .iter()
                .any(|diagnostic| diagnostic.message.contains("class hit point ability"))
        );
    }

    #[test]
    fn fierce_spell_is_configured_only_for_willpower_from_the_source_feature() {
        let ruleset = load_ruleset(&ruleset_path("wands-wizards"))
            .expect("Wands & Wizards ruleset should load");
        let profile = |class_id: &str| {
            ruleset
                .catalog
                .magic_profiles
                .iter()
                .find(|profile| profile.class_id.as_str() == class_id)
                .expect("casting style should have a magic profile")
        };
        let fierce = profile("ww.casting.willpower")
            .fierce_spell
            .as_ref()
            .expect("Willpower should receive Fierce Spell");
        assert_eq!(fierce.minimum_class_level, 3);
        assert_eq!(fierce.maximum_level_increase, 2);
        assert_eq!(fierce.sorcery_points_per_level, 2);
        assert!(profile("ww.casting.technique").fierce_spell.is_none());
        assert!(profile("ww.casting.intellect").fierce_spell.is_none());
    }

    #[test]
    fn fierce_spell_validation_rejects_an_invalid_unlock_cost_and_resource() {
        let mut ruleset = load_ruleset(&ruleset_path("wands-wizards"))
            .expect("Wands & Wizards ruleset should load");
        let profile = ruleset
            .catalog
            .magic_profiles
            .iter_mut()
            .find(|profile| profile.class_id.as_str() == "ww.casting.willpower")
            .expect("Willpower should have a magic profile");
        let fierce = profile
            .fierce_spell
            .as_mut()
            .expect("Willpower should receive Fierce Spell");
        fierce.minimum_class_level = 0;
        fierce.maximum_level_increase = 0;
        fierce.sorcery_points_per_level = 0;
        ruleset
            .catalog
            .resources
            .retain(|resource| resource.id.as_str() != "ww.resource.sorcery_points");

        let codes = validate_ruleset(&ruleset)
            .into_iter()
            .map(|diagnostic| diagnostic.code)
            .collect::<Vec<_>>();
        assert!(codes.contains(&"ruleset.invalid-fierce-spell-unlock"));
        assert!(codes.contains(&"ruleset.invalid-fierce-spell-cost"));
        assert!(codes.contains(&"ruleset.fierce-spell-resource-count"));
    }

    #[test]
    fn flexible_casting_validation_rejects_bad_costs_and_missing_resource() {
        let mut ruleset = load_ruleset(&ruleset_path("wands-wizards"))
            .expect("Wands & Wizards ruleset should load");
        let profile = ruleset
            .catalog
            .magic_profiles
            .iter_mut()
            .find(|profile| profile.class_id.as_str() == "ww.casting.willpower")
            .expect("Willpower should have a magic profile");
        let flexible = profile
            .flexible_casting
            .as_mut()
            .expect("Willpower should receive Flexible Casting");
        flexible.create_slot_costs.insert(0, 0);
        ruleset
            .catalog
            .resources
            .retain(|resource| resource.id.as_str() != "ww.resource.sorcery_points");

        let codes = validate_ruleset(&ruleset)
            .into_iter()
            .map(|diagnostic| diagnostic.code)
            .collect::<Vec<_>>();
        assert!(codes.contains(&"ruleset.invalid-flexible-casting-cost"));
        assert!(codes.contains(&"ruleset.flexible-casting-resource-count"));
    }

    #[test]
    fn class_magic_progression_rejects_duplicate_and_missing_levels() {
        let mut ruleset = load_ruleset(&ruleset_path("wands-wizards"))
            .expect("Wands & Wizards ruleset should load");
        let profile = ruleset
            .catalog
            .magic_profiles
            .first_mut()
            .expect("Wands & Wizards should define class magic profiles");
        profile.class_progression[1].class_level = 1;

        let codes = validate_ruleset(&ruleset)
            .into_iter()
            .map(|diagnostic| diagnostic.code)
            .collect::<Vec<_>>();

        assert!(codes.contains(&"ruleset.invalid-class-magic-progression"));
        assert!(codes.contains(&"ruleset.incomplete-class-magic-progression"));
    }

    #[test]
    fn devicto_matches_source_attack_damage_and_scaling_in_both_wands_packs() {
        let roots = [
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../rulesets/wands-wizards"),
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo/ruleset"),
        ];
        for root in roots {
            let ruleset = load_ruleset(&root).expect("W&W pack should load");
            let spell = ruleset
                .catalog
                .spells
                .iter()
                .find(|spell| spell.id.as_str() == "ww.spell.devicto")
                .expect("W&W pack should include Devicto");
            assert_eq!(spell.level, 0);
            assert_eq!(spell.school, "Jinxes");
            assert_eq!(
                spell.casting.targets,
                SpellTargets::OpponentWithin { feet: 60 }
            );
            let [
                SpellEffect::RangedSpellAttack {
                    on_hit,
                    on_hit_cantrip_scaling,
                    on_hit_upcast,
                    ..
                },
            ] = spell.effects.as_slice()
            else {
                panic!("Devicto should make one ranged spell attack")
            };
            assert!(matches!(
                on_hit.as_slice(),
                [SpellEffect::Damage { dice, damage_type, .. }]
                    if dice == &[DiceGroup { count: 1, sides: 6 }]
                        && damage_type.as_str() == "ww.damage.force"
            ));
            assert_eq!(
                on_hit_cantrip_scaling
                    .iter()
                    .map(|scale| scale.character_level)
                    .collect::<Vec<_>>(),
                [5, 11, 17]
            );
            assert!(
                on_hit_cantrip_scaling
                    .iter()
                    .all(|scale| { scale.additional_effects == *on_hit })
            );
            assert!(on_hit_upcast.is_empty());
            assert!(spell.upcast.is_empty());
            assert!(
                spell
                    .description
                    .contains("Preventing reactions is not implemented yet")
            );
            assert!(ruleset.catalog.magic_profiles.iter().all(|profile| {
                profile.spell_grants.iter().any(|grant| {
                    grant
                        .spells
                        .iter()
                        .any(|id| id.as_str() == "ww.spell.devicto")
                })
            }));
        }
    }

    #[test]
    fn brackium_emendo_matches_source_healing_and_grants_in_both_wands_packs() {
        let roots = [
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../rulesets/wands-wizards"),
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo/ruleset"),
        ];
        for root in roots {
            let ruleset = load_ruleset(&root).expect("W&W pack should load");
            let spell = ruleset
                .catalog
                .spells
                .iter()
                .find(|spell| spell.id.as_str() == "ww.spell.brackium-emendo")
                .expect("W&W pack should include Brackium Emendo");
            assert_eq!(spell.level, 4);
            assert_eq!(spell.school, "Healing");
            assert_eq!(
                spell.casting.targets,
                SpellTargets::VisibleCreatureWithin { feet: 5 }
            );
            assert!(matches!(
                spell.effects.as_slice(),
                [SpellEffect::CastingAbilityHealing {
                    dice,
                    extra_die_per_slot: Some(10),
                    ability_modifier_multiplier: 1,
                    target_hp_at_most_percent: None,
                }] if dice == &[DiceGroup { count: 5, sides: 10 }]
            ));
            assert!(spell.upcast.is_empty());
            assert!(spell.description.contains("Exhaustion is not modeled yet"));

            assert_eq!(ruleset.catalog.magic_profiles.len(), 3);
            assert!(ruleset.catalog.magic_profiles.iter().all(|profile| {
                profile.spell_grants.iter().any(|grant| {
                    grant
                        .spells
                        .iter()
                        .any(|id| id.as_str() == "ww.spell.brackium-emendo")
                })
            }));
        }
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "checks both casting-style spell grants and the complete signature pool"
    )]
    fn wands_wizards_class_profiles_use_known_spells_and_source_progression() {
        let ruleset = load_ruleset(&ruleset_path("wands-wizards"))
            .expect("Wands & Wizards ruleset should load");
        assert_eq!(ruleset.catalog.magic_profiles.len(), 3);

        for class in &ruleset.catalog.classes {
            let profile = ruleset
                .catalog
                .magic_profiles
                .iter()
                .find(|profile| profile.class_id == class.id)
                .expect("each Casting Style should have its own magic profile");
            assert_eq!(profile.preparation, SpellPreparation::KnownSpells);
            assert_eq!(profile.maximum_spell_level, 9);
            assert_eq!(profile.class_progression.len(), 20);
            let metamagic_category = profile
                .metamagic_category
                .as_ref()
                .and_then(|id| {
                    ruleset
                        .catalog
                        .creation_categories
                        .iter()
                        .find(|category| &category.id == id)
                })
                .expect("each Casting Style should define a Metamagic choice category");
            assert_eq!(metamagic_category.kind, CharacterChoiceKind::Metamagic);
            assert_eq!(metamagic_category.options.len(), 8);
            assert_eq!(profile.spell_grants.len(), 1);
            assert_eq!(profile.spell_grants[0].spells.len(), 87);
            for spell_id in [
                "ww.spell.deprimo",
                "ww.spell.depulso",
                "ww.spell.dissonus-ululatus",
                "ww.spell.expecto-patronum",
                "ww.spell.fianto-duri",
                "ww.spell.fortissimum",
                "ww.spell.herbivicus",
                "ww.spell.lumos-maxima",
                "ww.spell.novum-spirare",
                "ww.spell.repello-inimicum",
                "ww.spell.confringo",
                "ww.spell.conjunctivia",
                "ww.spell.expulso",
                "ww.spell.impedimenta",
                "ww.spell.avis",
                "ww.spell.evanesco",
                "ww.spell.melofors",
                "ww.spell.revelio",
            ] {
                assert!(
                    profile.spell_grants[0]
                        .spells
                        .iter()
                        .any(|id| id.as_str() == spell_id)
                );
            }
            for spell_id in [
                "ww.spell.langlock",
                "ww.spell.ignis-laqueis",
                "ww.spell.intus-sunt",
                "ww.spell.legilimens",
            ] {
                assert!(
                    !profile.spell_grants[0]
                        .spells
                        .iter()
                        .any(|id| id.as_str() == spell_id)
                );
            }
            assert_eq!(
                profile.class_progression[0].slot_maxima[0], 2,
                "each level-one Casting Style gets two first-level slots"
            );
            assert_eq!(
                profile.class_progression[0].spell_replacements_on_level_up,
                0
            );
            assert_eq!(
                profile.class_progression[1].spell_replacements_on_level_up,
                2
            );
            let mut character = storyforge_core::CharacterAggregate::new(
                ruleset.manifest.id.clone(),
                ruleset.fingerprint.clone(),
            );
            character.classes.push(storyforge_core::ClassLevel {
                class_id: class.id.clone(),
                level: 1,
                hit_die: class.hit_die,
            });
            let derived = storyforge_core::derive_character(&character, &ruleset.catalog)
                .expect("class progression formulas should evaluate");
            assert_eq!(
                derived.resources[&ContentId::new("ww.resource.sorcery_points").unwrap()].maximum,
                i32::from(profile.class_progression[0].sorcery_points),
                "sorcery-point maximum should match the level-one class row for {}",
                class.id
            );
            assert!(
                profile
                    .spell_grants
                    .iter()
                    .any(|grant| grant.source == class.id && !grant.spells.is_empty())
            );
            let level_twenty = profile
                .class_progression
                .iter()
                .find(|row| row.class_level == 20)
                .expect("each Casting Style should define level 20");
            if class.id.as_str() == "ww.casting.willpower" {
                assert_eq!(level_twenty.feature_choices.len(), 1);
                let signature_spells = &level_twenty.feature_choices[0];
                assert_eq!(
                    signature_spells.category.as_str(),
                    "ww.category.signature_spells"
                );
                assert_eq!(signature_spells.minimum, 2);
                assert_eq!(signature_spells.maximum, 2);
                assert_eq!(signature_spells.spell_level, Some(3));
            } else {
                assert!(level_twenty.feature_choices.is_empty());
            }
        }

        let signature_category = ruleset
            .catalog
            .creation_categories
            .iter()
            .find(|category| category.id.as_str() == "ww.category.signature_spells")
            .expect("Signature Spells should be a ruleset-defined Spell category");
        assert_eq!(signature_category.kind, CharacterChoiceKind::Spell);
        assert_eq!(signature_category.minimum, 0);
        assert_eq!(signature_category.maximum, 2);
        assert_eq!(signature_category.options.len(), 22);
        assert!(signature_category.options.iter().all(|id| {
            ruleset
                .catalog
                .spells
                .iter()
                .any(|spell| spell.id == *id && spell.level == 3)
        }));

        let academy_root =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo/ruleset");
        let academy = load_ruleset(&academy_root).expect("Academy ruleset should load");
        for profile in &academy.catalog.magic_profiles {
            assert_eq!(profile.preparation, SpellPreparation::KnownSpells);
            assert!(profile.metamagic_category.is_some());
            assert_eq!(profile.spell_grants[0].spells.len(), 87);
            assert_eq!(profile.class_progression.len(), 20);
            assert_eq!(profile.class_progression[0].slot_maxima[0], 2);
        }
    }

    #[test]
    fn class_magic_progression_requires_a_metamagic_choice_category() {
        let mut ruleset = load_ruleset(&ruleset_path("wands-wizards"))
            .expect("Wands & Wizards ruleset should load");
        ruleset
            .catalog
            .magic_profiles
            .first_mut()
            .expect("a class magic profile should exist")
            .metamagic_category = None;

        assert!(
            validate_ruleset(&ruleset)
                .into_iter()
                .any(|diagnostic| { diagnostic.code == "ruleset.missing-metamagic-category" })
        );
    }

    #[test]
    fn class_progression_feature_choices_require_valid_non_metamagic_categories() {
        let mut ruleset = load_ruleset(&ruleset_path("wands-wizards"))
            .expect("Wands & Wizards ruleset should load");
        let profile = ruleset
            .catalog
            .magic_profiles
            .first_mut()
            .expect("a class magic profile should exist");
        profile.class_progression[1]
            .feature_choices
            .push(LevelUpChoiceGrant {
                category: ContentId::new("ww.category.missing-school").unwrap(),
                prerequisites: Vec::new(),
                minimum: 1,
                maximum: 1,
                spell_level: None,
            });

        let diagnostics = validate_ruleset(&ruleset);
        assert!(diagnostics.iter().any(|diagnostic| {
            diagnostic.code == "ruleset.missing-class-feature-choice-category"
        }));

        let profile = ruleset
            .catalog
            .magic_profiles
            .first_mut()
            .expect("a class magic profile should exist");
        profile.class_progression[1].feature_choices.clear();
        profile.class_progression[1]
            .feature_choices
            .push(LevelUpChoiceGrant {
                category: profile.metamagic_category.clone().unwrap(),
                prerequisites: Vec::new(),
                minimum: 1,
                maximum: 1,
                spell_level: None,
            });

        let diagnostics = validate_ruleset(&ruleset);
        assert!(
            diagnostics
                .iter()
                .any(|diagnostic| { diagnostic.code == "ruleset.invalid-class-feature-choice" })
        );
    }

    #[test]
    fn class_spell_choice_grants_require_matching_spell_level_and_category() {
        let mut ruleset = load_ruleset(&ruleset_path("wands-wizards"))
            .expect("Wands & Wizards ruleset should load");
        {
            let willpower = ruleset
                .catalog
                .magic_profiles
                .iter_mut()
                .find(|profile| profile.class_id.as_str() == "ww.casting.willpower")
                .expect("Willpower profile should exist");
            willpower
                .class_progression
                .iter_mut()
                .find(|row| row.class_level == 20)
                .expect("Willpower should define level 20")
                .feature_choices[0]
                .spell_level = Some(2);
        }

        assert!(
            validate_ruleset(&ruleset)
                .iter()
                .any(|diagnostic| { diagnostic.code == "ruleset.invalid-class-spell-choice" })
        );

        let willpower = ruleset
            .catalog
            .magic_profiles
            .iter_mut()
            .find(|profile| profile.class_id.as_str() == "ww.casting.willpower")
            .expect("Willpower profile should exist");
        willpower
            .class_progression
            .iter_mut()
            .find(|row| row.class_level == 20)
            .expect("Willpower should define level 20")
            .feature_choices[0]
            .spell_level = Some(3);
        let signature_category = ruleset
            .catalog
            .creation_categories
            .iter_mut()
            .find(|category| category.id.as_str() == "ww.category.signature_spells")
            .expect("Signature Spells category should exist");
        signature_category.kind = CharacterChoiceKind::Custom;
        assert!(
            validate_ruleset(&ruleset)
                .iter()
                .any(|diagnostic| { diagnostic.code == "ruleset.invalid-class-spell-choice" })
        );
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "checks source progression across both mirrored W&W catalogs"
    )]
    fn wands_wizards_school_feature_choices_match_source_progression() {
        let paths = [
            ruleset_path("wands-wizards"),
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo/ruleset"),
        ];
        let expected = [
            (6, "ww.category.school_feature_level_6", 12),
            (10, "ww.category.school_feature_level_10", 12),
            (14, "ww.category.school_feature_level_14", 12),
            (18, "ww.category.school_feature_level_18", 13),
        ];

        for path in paths {
            let ruleset = load_ruleset(&path).expect("the W&W ruleset should load");
            for (level, category_id, option_count) in expected {
                let category = ruleset
                    .catalog
                    .creation_categories
                    .iter()
                    .find(|category| category.id.as_str() == category_id)
                    .expect("the source-backed school feature category should exist");
                assert_eq!(category.kind, CharacterChoiceKind::Custom);
                assert_eq!((category.minimum, category.maximum), (0, 1));
                assert_eq!(category.options.len(), option_count);

                for option_id in &category.options {
                    let option = ruleset
                        .catalog
                        .options
                        .iter()
                        .find(|option| option.id == *option_id)
                        .expect("each school feature choice should exist");
                    assert_eq!(option.category, category.id);
                    let school = option_id
                        .as_str()
                        .split('.')
                        .nth(2)
                        .expect("school feature IDs include their school namespace");
                    assert!(
                        option.prerequisites.contains(&RulePredicate::HasOption(
                            ContentId::new(format!("ww.school.{school}"))
                                .expect("school IDs should be valid")
                        ))
                    );
                    assert_eq!(option.features.len(), 1);
                }

                for profile in &ruleset.catalog.magic_profiles {
                    let row = profile
                        .class_progression
                        .iter()
                        .find(|row| row.class_level == level)
                        .expect("each W&W class should have the source level");
                    assert_eq!(
                        row.feature_choices,
                        vec![LevelUpChoiceGrant {
                            category: ContentId::new(category_id)
                                .expect("category IDs should be valid"),
                            prerequisites: Vec::new(),
                            minimum: 1,
                            maximum: 1,
                            spell_level: None,
                        }],
                        "{} level {level}",
                        profile.class_id
                    );
                }
            }

            let intellect_features = ruleset
                .catalog
                .creation_categories
                .iter()
                .find(|category| {
                    category.id.as_str() == "ww.category.intellect_school_features_level_3"
                })
                .expect("Intellect should have a level-three Diverse Studies category");
            assert_eq!(intellect_features.kind, CharacterChoiceKind::Custom);
            assert_eq!(
                (intellect_features.minimum, intellect_features.maximum),
                (0, 2)
            );
            assert_eq!(intellect_features.options.len(), 12);
            for option_id in &intellect_features.options {
                let option = ruleset
                    .catalog
                    .options
                    .iter()
                    .find(|option| option.id == *option_id)
                    .expect("each Intellect school feature option should exist");
                let school = option_id
                    .as_str()
                    .split('.')
                    .nth(2)
                    .expect("Intellect school feature IDs include their school namespace");
                assert!(option.prerequisites.contains(&RulePredicate::All(vec![
                    RulePredicate::HasOption(ContentId::new("ww.casting.intellect").unwrap(),),
                    RulePredicate::HasOption(
                        ContentId::new(format!("ww.school.{school}")).unwrap(),
                    ),
                ])));
                let base_option = ruleset
                    .catalog
                    .options
                    .iter()
                    .find(|candidate| {
                        candidate.category.as_str() == "ww.category.school_feature"
                            && candidate.title == option.title
                            && candidate.features == option.features
                    })
                    .expect("the Intellect option should grant its matching level-one feature");
                assert_eq!(base_option.features, option.features);
            }

            for profile in &ruleset.catalog.magic_profiles {
                let level_three = profile
                    .progression_at(3)
                    .expect("every W&W casting style should define level 3");
                if profile.class_id.as_str() == "ww.casting.intellect" {
                    assert_eq!(
                        level_three.feature_choices,
                        vec![
                            LevelUpChoiceGrant {
                                category: ContentId::new(
                                    "ww.category.intellect_school_features_level_3",
                                )
                                .unwrap(),
                                prerequisites: Vec::new(),
                                minimum: 2,
                                maximum: 2,
                                spell_level: None,
                            },
                            LevelUpChoiceGrant {
                                category: ContentId::new("ww.category.auror-training-skills")
                                    .unwrap(),
                                prerequisites: vec![RulePredicate::HasFeature(
                                    ContentId::new("ww.feature.school.jinxes.auror-training")
                                        .unwrap(),
                                )],
                                minimum: 2,
                                maximum: 2,
                                spell_level: None,
                            },
                            LevelUpChoiceGrant {
                                category: ContentId::new("ww.category.natural-remedies-skill")
                                    .unwrap(),
                                prerequisites: vec![RulePredicate::HasFeature(
                                    ContentId::new("ww.feature.school.healing.natural-remedies")
                                        .unwrap(),
                                )],
                                minimum: 1,
                                maximum: 1,
                                spell_level: None,
                            },
                        ]
                    );
                } else {
                    assert!(level_three.feature_choices.is_empty());
                }
            }

            for (option_id, prerequisite_id) in [
                (
                    "ww.school_feature.jinxes.ward-breaker",
                    "ww.school_feature.jinxes.curse-breaking",
                ),
                (
                    "ww.school_feature.transfiguration.apex-predator",
                    "ww.school_feature.transfiguration.animagus-transformation",
                ),
                (
                    "ww.school_feature.divination.darting-eyes",
                    "ww.school_feature.divination.legilimency",
                ),
                (
                    "ww.school_feature.magizoology.draconic-empathy",
                    "ww.school_feature.magizoology.wizards-best-friend",
                ),
            ] {
                let option = ruleset
                    .catalog
                    .options
                    .iter()
                    .find(|option| option.id.as_str() == option_id)
                    .expect("the source prerequisite choice should exist");
                assert!(option.prerequisites.contains(&RulePredicate::HasOption(
                    ContentId::new(prerequisite_id).expect("prerequisite IDs should be valid")
                )));
            }

            assert!(
                validate_ruleset(&ruleset)
                    .iter()
                    .all(|diagnostic| diagnostic.severity != Severity::Error),
                "the updated school feature content should validate"
            );
        }
    }

    #[test]
    fn metamagic_category_rejects_duplicate_options() {
        let mut ruleset = load_ruleset(&ruleset_path("wands-wizards"))
            .expect("Wands & Wizards ruleset should load");
        let category = ruleset
            .catalog
            .creation_categories
            .iter_mut()
            .find(|category| category.id.as_str() == "ww.category.metamagic")
            .expect("Metamagic category should exist");
        category.options[1] = category.options[0].clone();

        assert!(
            validate_ruleset(&ruleset)
                .into_iter()
                .any(|diagnostic| { diagnostic.code == "ruleset.duplicate-metamagic-option" })
        );
    }

    #[test]
    fn class_magic_formula_rejects_missing_class_profiles() {
        let mut ruleset = load_ruleset(&ruleset_path("wands-wizards"))
            .expect("Wands & Wizards ruleset should load");
        let resource = ruleset
            .catalog
            .resources
            .iter_mut()
            .find(|resource| resource.id.as_str() == "ww.resource.sorcery_points")
            .expect("Sorcery Points resource should exist");
        resource.maximum = RuleFormula::ClassMagicProgression(
            ContentId::new("ww.casting.missing").expect("valid class ID"),
            storyforge_core::ClassMagicValue::SorceryPoints,
        );

        assert!(
            validate_ruleset(&ruleset)
                .into_iter()
                .any(|diagnostic| diagnostic.code == "ruleset.missing-reference")
        );
    }

    #[test]
    fn level_up_exchange_limit_counts_cantrips_only_when_the_profile_allows_them() {
        let mut ruleset = load_ruleset(&ruleset_path("wands-wizards")).unwrap();
        let profile = &mut ruleset.catalog.magic_profiles[0];
        assert!(profile.allow_cantrip_replacements);
        profile.class_progression[1].spell_replacements_on_level_up = 4;
        assert!(validate_ruleset(&ruleset).is_empty());
        ruleset.catalog.magic_profiles[0].allow_cantrip_replacements = false;
        assert!(
            validate_ruleset(&ruleset)
                .iter()
                .any(|diagnostic| diagnostic.code == "ruleset.invalid-class-magic-progression")
        );
    }

    #[test]
    fn wands_wizards_numeric_class_progression_matches_source_tables() {
        let expected = [
            (
                "ww.casting.willpower",
                [4, 4, 4, 5, 5, 5, 6, 6, 6, 7, 7, 7, 8, 8, 8, 8, 9, 9, 9, 9],
                [
                    3, 4, 5, 6, 8, 8, 10, 11, 13, 14, 15, 15, 17, 17, 18, 18, 20, 20, 20, 20,
                ],
                [
                    0, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20,
                ],
                [0, 0, 2, 2, 2, 2, 2, 2, 2, 3, 3, 3, 3, 3, 3, 3, 4, 4, 4, 4],
            ),
            (
                "ww.casting.technique",
                [4, 4, 4, 5, 5, 5, 6, 6, 6, 7, 7, 7, 8, 8, 8, 8, 9, 9, 9, 9],
                [
                    4, 5, 6, 7, 10, 11, 12, 13, 16, 17, 18, 18, 21, 21, 22, 22, 25, 25, 25, 25,
                ],
                [
                    0, 3, 4, 5, 7, 8, 9, 10, 12, 13, 14, 15, 17, 18, 19, 20, 22, 23, 24, 25,
                ],
                [0, 0, 2, 2, 3, 3, 4, 4, 5, 5, 5, 6, 6, 6, 7, 7, 7, 8, 8, 8],
            ),
            (
                "ww.casting.intellect",
                [
                    6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13, 13, 14, 14, 15, 15,
                ],
                [
                    6, 8, 10, 12, 16, 18, 20, 22, 26, 28, 30, 30, 34, 34, 36, 36, 40, 40, 40, 40,
                ],
                [
                    0, 2, 3, 4, 4, 5, 6, 7, 7, 8, 9, 10, 10, 11, 12, 13, 13, 14, 15, 15,
                ],
                [0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 2, 2, 3, 3, 3, 3, 3, 3, 3, 3],
            ),
        ];
        let slots = [
            [2, 0, 0, 0, 0, 0, 0, 0, 0],
            [3, 0, 0, 0, 0, 0, 0, 0, 0],
            [4, 2, 0, 0, 0, 0, 0, 0, 0],
            [4, 3, 0, 0, 0, 0, 0, 0, 0],
            [4, 3, 2, 0, 0, 0, 0, 0, 0],
            [4, 3, 3, 0, 0, 0, 0, 0, 0],
            [4, 3, 3, 1, 0, 0, 0, 0, 0],
            [4, 3, 3, 2, 0, 0, 0, 0, 0],
            [4, 3, 3, 3, 1, 0, 0, 0, 0],
            [4, 3, 3, 3, 2, 0, 0, 0, 0],
            [4, 3, 3, 3, 2, 1, 0, 0, 0],
            [4, 3, 3, 3, 2, 1, 0, 0, 0],
            [4, 3, 3, 3, 2, 1, 1, 0, 0],
            [4, 3, 3, 3, 2, 1, 1, 0, 0],
            [4, 3, 3, 3, 2, 1, 1, 1, 0],
            [4, 3, 3, 3, 2, 1, 1, 1, 0],
            [4, 3, 3, 3, 2, 1, 1, 1, 1],
            [4, 3, 3, 3, 3, 1, 1, 1, 1],
            [4, 3, 3, 3, 3, 2, 1, 1, 1],
            [4, 3, 3, 3, 3, 2, 2, 1, 1],
        ];
        let packs = [
            load_ruleset(&ruleset_path("wands-wizards"))
                .expect("standalone W&W ruleset should load"),
            load_ruleset(
                &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo/ruleset"),
            )
            .expect("Academy ruleset should load"),
        ];

        for ruleset in packs {
            for (class_id, cantrips, spells, sorcery, metamagic) in expected {
                let profile = ruleset
                    .catalog
                    .magic_profiles
                    .iter()
                    .find(|profile| profile.class_id.as_str() == class_id)
                    .unwrap_or_else(|| panic!("{} should define {class_id}", ruleset.manifest.id));
                assert_eq!(profile.class_progression.len(), 20, "{class_id}");
                assert!(profile.allow_cantrip_replacements, "{class_id} exchanges");
                for (index, row) in profile.class_progression.iter().enumerate() {
                    let class_level =
                        u8::try_from(index + 1).expect("the 20 class levels fit in u8");
                    let proficiency_bonus =
                        2 + u8::try_from(index / 4).expect("the proficiency step fits in u8");
                    assert_eq!(row.class_level, class_level, "{class_id} level");
                    assert_eq!(row.proficiency_bonus, proficiency_bonus, "{class_id} PB");
                    assert_eq!(row.cantrips_known, cantrips[index], "{class_id} cantrips");
                    assert_eq!(row.spells_known, spells[index], "{class_id} spells");
                    assert_eq!(row.slot_maxima, slots[index], "{class_id} slots");
                    assert_eq!(row.sorcery_points, sorcery[index], "{class_id} sorcery");
                    assert_eq!(
                        row.metamagic_options, metamagic[index],
                        "{class_id} metamagic"
                    );
                    assert_eq!(
                        row.spell_replacements_on_level_up,
                        u8::from(index > 0) * 2,
                        "{class_id} level-up replacements"
                    );
                }
            }
        }
    }

    #[test]
    fn wands_wizards_level_one_casting_styles_should_match_core_rules() {
        let ruleset = load_ruleset(&ruleset_path("wands-wizards"))
            .expect("Wands & Wizards ruleset should load");
        let base_selections = ruleset
            .catalog
            .creation_categories
            .iter()
            .filter(|category| {
                category.minimum > 0 && !is_conditional_wands_wizards_category(category)
            })
            .map(|category| (category.id.clone(), vec![category.options[0].clone()]))
            .collect::<std::collections::BTreeMap<_, _>>();
        let skills_category = ruleset
            .catalog
            .creation_categories
            .iter()
            .find(|category| category.kind == CharacterChoiceKind::Skill)
            .expect("Wands & Wizards should define a skill-choice category");
        let class_category = ruleset
            .catalog
            .creation_categories
            .iter()
            .find(|category| category.kind == CharacterChoiceKind::Class)
            .expect("Wands & Wizards should define a Casting Style category");
        let abilities = ruleset
            .catalog
            .abilities
            .iter()
            .map(|ability| (ability.id.clone(), 10))
            .collect::<std::collections::BTreeMap<_, _>>();

        for fixture in wands_wizards_level_one_fixtures() {
            let mut selections = base_selections.clone();
            selections.insert(
                skills_category.id.clone(),
                fixture
                    .skill_options
                    .into_iter()
                    .map(|id| ContentId::new(id).unwrap())
                    .collect(),
            );
            selections.insert(
                class_category.id.clone(),
                vec![ContentId::new(fixture.class_id).unwrap()],
            );
            if fixture.class_id != "ww.casting.intellect" {
                add_first_school_feature(&mut selections);
            }
            let character = CharacterAggregate::from_configured_selections(
                ruleset.manifest.id.clone(),
                ruleset.fingerprint.clone(),
                CharacterIdentity {
                    name: "Test Wizard".to_owned(),
                    pronouns: "they/them".to_owned(),
                },
                abilities.clone(),
                selections,
                &ruleset.catalog,
                &ruleset.manifest.capabilities,
            )
            .expect("level-one class selections should build");
            let derived = derive_character(&character, &ruleset.catalog)
                .expect("level-one class statistics should derive");
            let hp_id = ContentId::new("core.derived.max_hit_points").unwrap();
            let ac_id = ContentId::new("core.derived.armor_class").unwrap();
            let sorcery_id = ContentId::new("ww.resource.sorcery_points").unwrap();

            assert_eq!(
                character.classes[0].hit_die, fixture.hit_die,
                "{}",
                fixture.class_id
            );
            let expected_skills = fixture
                .expected_skills
                .into_iter()
                .map(|id| ContentId::new(id).unwrap())
                .collect::<std::collections::BTreeSet<_>>();
            assert_eq!(
                character
                    .proficiencies
                    .get(&storyforge_core::ProficiencyDomain::Skill),
                Some(&expected_skills),
                "{} grants only the selected Casting Style skills",
                fixture.class_id
            );
            assert_eq!(
                derived.values[&hp_id],
                i32::from(fixture.hit_die),
                "{}",
                fixture.class_id
            );
            assert_eq!(
                derived.values[&ac_id], fixture.armor_class,
                "{}",
                fixture.class_id
            );
            assert_eq!(derived.spell_slots[&1].maximum, 2, "{}", fixture.class_id);
            assert_eq!(
                derived.resources[&sorcery_id].maximum, 0,
                "{}",
                fixture.class_id
            );
        }
    }

    #[test]
    fn edition_profiles_should_keep_distinct_multiclass_capabilities() {
        let classic = load_ruleset(&ruleset_path("dnd-5e-2014-srd")).unwrap();
        let revised = load_ruleset(&ruleset_path("dnd-5e-2024-srd")).unwrap();
        let wizarding = load_ruleset(&ruleset_path("wands-wizards")).unwrap();

        assert_eq!(classic.manifest.edition, RulesEdition::Dnd5e2014);
        assert_eq!(revised.manifest.edition, RulesEdition::Dnd5e2024);
        assert!(classic.manifest.capabilities.multiclass);
        assert!(revised.manifest.capabilities.multiclass);
        assert!(!wizarding.manifest.capabilities.multiclass);
    }

    #[test]
    fn wizarding_skills_should_use_configured_abilities_and_canonical_names() {
        let ruleset = load_ruleset(&ruleset_path("wands-wizards")).unwrap();
        let herbology = ruleset.skill("Herbology").unwrap();
        let potion_making = ruleset.skill("Potion-making").unwrap();
        let history = ruleset.skill("History of Magic").unwrap();

        assert_eq!(herbology.ability.as_str(), "core.ability.intelligence");
        assert_eq!(potion_making.ability.as_str(), "core.ability.wisdom");
        assert_eq!(history.id.as_str(), "ww.skill.history_of_magic");
        assert_eq!(ruleset.catalog.skills.len(), 18);
    }

    #[test]
    fn validation_should_report_a_missing_inventory_item_reference() {
        let mut ruleset = load_ruleset(&ruleset_path("wands-wizards")).unwrap();
        ruleset.catalog.options[0]
            .effects
            .push(AtomicEffect::GrantItem(
                ContentId::new("ww.item.missing").unwrap(),
            ));

        let diagnostics = validate_ruleset(&ruleset);

        assert!(diagnostics.iter().any(|diagnostic| {
            diagnostic.code == "ruleset.missing-reference"
                && diagnostic.message.contains("ww.item.missing")
        }));
    }

    #[test]
    fn validation_should_report_an_inventory_item_without_a_title() {
        let mut ruleset = load_ruleset(&ruleset_path("wands-wizards")).unwrap();
        ruleset.catalog.items.push(ItemDefinition {
            id: ContentId::new("ww.item.untitled").unwrap(),
            title: "  ".to_owned(),
            kind: ItemKind::Equipment,
            description: String::new(),
            tags: std::collections::BTreeSet::new(),
            modifiers: std::collections::BTreeMap::new(),
            use_effects: std::collections::BTreeMap::new(),
            inventory: None,
        });

        let diagnostics = validate_ruleset(&ruleset);

        assert!(diagnostics.iter().any(|diagnostic| {
            diagnostic.code == "ruleset.invalid-item"
                && diagnostic.message.contains("ww.item.untitled")
        }));
    }

    #[test]
    fn validation_should_reject_invalid_item_inventory_profile() {
        let mut ruleset = load_ruleset(&ruleset_path("wands-wizards")).unwrap();
        let item_id = ruleset.catalog.items[0].id.clone();
        ruleset.catalog.items[0].inventory = Some(InventoryItemRules {
            slot_cost: 0,
            stack_limit: Some(0),
            quest_item: false,
            equipment_slot: Some(EquipmentSlot::Robe),
            equipment_requirements: Vec::new(),
            requires_attunement: false,
            attunement_requirements: Vec::new(),
            incompatible_equipment_tags: BTreeSet::new(),
        });

        let diagnostics = validate_ruleset(&ruleset);

        assert!(diagnostics.iter().any(|diagnostic| {
            diagnostic.code == "ruleset.invalid-item-inventory"
                && diagnostic.message.contains(item_id.as_str())
        }));
    }

    #[test]
    fn validation_should_reject_compatibility_rules_for_unknown_equipment_tags() {
        let mut ruleset = load_ruleset(&ruleset_path("wands-wizards")).unwrap();
        ruleset.catalog.items[0].inventory = Some(InventoryItemRules {
            slot_cost: 1,
            stack_limit: None,
            quest_item: false,
            equipment_slot: Some(EquipmentSlot::Wand),
            equipment_requirements: Vec::new(),
            requires_attunement: false,
            attunement_requirements: Vec::new(),
            incompatible_equipment_tags: [ContentId::new("ww.item-tag.missing-equipment").unwrap()]
                .into(),
        });

        let diagnostics = validate_ruleset(&ruleset);

        assert!(diagnostics.iter().any(|diagnostic| {
            diagnostic.code == "ruleset.unknown-equipment-compatibility-tag"
                && diagnostic.message.contains("ww.item-tag.missing-equipment")
        }));
    }

    #[test]
    fn validation_should_reject_attunement_without_a_pack_limit() {
        let mut ruleset = load_ruleset(&ruleset_path("wands-wizards")).unwrap();
        let item_id = ruleset.catalog.items[0].id.clone();
        ruleset.catalog.items[0].inventory = Some(InventoryItemRules {
            slot_cost: 1,
            stack_limit: None,
            quest_item: false,
            equipment_slot: Some(EquipmentSlot::Wand),
            equipment_requirements: Vec::new(),
            requires_attunement: true,
            attunement_requirements: Vec::new(),
            incompatible_equipment_tags: BTreeSet::new(),
        });

        let diagnostics = validate_ruleset(&ruleset);

        assert!(diagnostics.iter().any(|diagnostic| {
            diagnostic.code == "ruleset.invalid-item-inventory"
                && diagnostic.message.contains(&item_id.to_string())
                && diagnostic.message.contains("does not define attunement")
        }));
    }

    #[test]
    fn validation_should_check_attunement_limit_and_predicate_references() {
        let mut ruleset = load_ruleset(&ruleset_path("wands-wizards")).unwrap();
        ruleset.manifest.capabilities.attunement_limit = Some(1);
        ruleset.catalog.items[0].inventory = Some(InventoryItemRules {
            slot_cost: 1,
            stack_limit: None,
            quest_item: false,
            equipment_slot: Some(EquipmentSlot::Wand),
            equipment_requirements: Vec::new(),
            requires_attunement: true,
            attunement_requirements: vec![RulePredicate::HasFeature(
                ContentId::new("ww.feature.missing-attunement-training").unwrap(),
            )],
            incompatible_equipment_tags: BTreeSet::new(),
        });

        let diagnostics = validate_ruleset(&ruleset);

        assert!(diagnostics.iter().any(|diagnostic| {
            diagnostic.code == "ruleset.missing-reference"
                && diagnostic
                    .message
                    .contains("ww.feature.missing-attunement-training")
        }));

        ruleset.manifest.capabilities.attunement_limit = Some(0);
        let diagnostics = validate_ruleset(&ruleset);
        assert!(
            diagnostics
                .iter()
                .any(|diagnostic| { diagnostic.code == "ruleset.invalid-attunement-limit" })
        );
    }

    #[test]
    fn validation_should_report_missing_equipment_requirement_references() {
        let mut ruleset = load_ruleset(&ruleset_path("wands-wizards")).unwrap();
        ruleset.catalog.items[0].inventory = Some(InventoryItemRules {
            slot_cost: 1,
            stack_limit: None,
            quest_item: false,
            equipment_slot: Some(EquipmentSlot::Wand),
            equipment_requirements: vec![RulePredicate::HasFeature(
                ContentId::new("ww.feature.missing-equipment-training").unwrap(),
            )],
            requires_attunement: false,
            attunement_requirements: Vec::new(),
            incompatible_equipment_tags: BTreeSet::new(),
        });

        let diagnostics = validate_ruleset(&ruleset);

        assert!(diagnostics.iter().any(|diagnostic| {
            diagnostic.code == "ruleset.missing-reference"
                && diagnostic
                    .message
                    .contains("ww.feature.missing-equipment-training")
        }));
    }

    #[test]
    fn validation_should_report_invalid_equipment_modifier_references() {
        let mut ruleset = load_ruleset(&ruleset_path("wands-wizards")).unwrap();
        ruleset.catalog.items[0].modifiers.insert(
            ContentId::new("ww.derived.missing-defense").unwrap(),
            vec![RuleFormula::AbilityModifier(
                ContentId::new("ww.ability.missing-focus").unwrap(),
            )],
        );

        let diagnostics = validate_ruleset(&ruleset);

        assert!(diagnostics.iter().any(|diagnostic| {
            diagnostic.code == "ruleset.missing-reference"
                && diagnostic.message.contains("equipment modifier target")
                && diagnostic.message.contains("ww.derived.missing-defense")
        }));
        assert!(diagnostics.iter().any(|diagnostic| {
            diagnostic.code == "ruleset.missing-reference"
                && diagnostic.message.contains("formula ability")
                && diagnostic.message.contains("ww.ability.missing-focus")
        }));
    }

    #[test]
    fn loaded_ruleset_should_build_runtime_inventory_rules() {
        let mut ruleset = load_ruleset(&ruleset_path("wands-wizards")).unwrap();
        let item_id = ruleset.catalog.items[0].id.clone();
        let equipment_tag = ContentId::new("ww.item-tag.training-focus").unwrap();
        ruleset.catalog.items[0].tags.insert(equipment_tag.clone());
        let profile = InventoryItemRules {
            slot_cost: 1,
            stack_limit: Some(20),
            quest_item: false,
            equipment_slot: Some(EquipmentSlot::Robe),
            equipment_requirements: vec![RulePredicate::MinimumLevel(3)],

            requires_attunement: false,
            attunement_requirements: Vec::new(),
            incompatible_equipment_tags: BTreeSet::new(),
        };
        ruleset.catalog.items[0].inventory = Some(profile.clone());

        let inventory_rules = ruleset
            .inventory_rules()
            .expect("validated ruleset should produce runtime inventory rules");

        assert_eq!(inventory_rules.get(&item_id), Some(&profile));
        assert_eq!(
            inventory_rules.item_tags(&item_id),
            Some(&[equipment_tag].into())
        );
    }

    #[test]
    fn every_background_option_should_grant_its_typed_items() {
        let campaign_ruleset_path =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo/ruleset");
        let rulesets = [
            load_ruleset(&campaign_ruleset_path).expect("Academy ruleset should load"),
            load_ruleset(&ruleset_path("wands-wizards")).expect("W&W ruleset should load"),
        ];

        for ruleset in rulesets {
            let category = ruleset
                .catalog
                .creation_categories
                .iter()
                .find(|category| category.kind == CharacterChoiceKind::Background)
                .expect("the ruleset should define a Background category");
            for option_id in &category.options {
                let option = ruleset
                    .catalog
                    .options
                    .iter()
                    .find(|option| &option.id == option_id)
                    .expect("each Background category option should be defined");
                let expected_items: Vec<_> = option
                    .effects
                    .iter()
                    .filter_map(|effect| match effect {
                        AtomicEffect::GrantItem(item) => Some(item.clone()),
                        _ => None,
                    })
                    .collect();
                assert!(
                    !expected_items.is_empty(),
                    "background {} should define at least one item grant",
                    option.id
                );

                let mut character = CharacterAggregate::new(
                    ruleset.manifest.id.clone(),
                    ruleset.fingerprint.clone(),
                );
                apply_option(&mut character, option, &ruleset.catalog)
                    .unwrap_or_else(|error| panic!("background {}: {error}", option.id));
                assert_eq!(
                    character.inventory, expected_items,
                    "background {} should grant its declared items in order",
                    option.id
                );
            }
        }
    }

    #[test]
    fn academy_spell_choice_categories_should_match_wands_and_wizards_level_one_counts() {
        fn predicate_has_option(predicates: &[RulePredicate], option_id: &str) -> bool {
            predicates.iter().any(|predicate| match predicate {
                RulePredicate::HasOption(id) => id.as_str() == option_id,
                RulePredicate::All(children) | RulePredicate::Any(children) => {
                    predicate_has_option(children, option_id)
                }
                RulePredicate::Not(child) => {
                    predicate_has_option(std::slice::from_ref(child.as_ref()), option_id)
                }
                RulePredicate::HasFeature(_)
                | RulePredicate::MinimumAbility { .. }
                | RulePredicate::MinimumLevel(_) => false,
            })
        }

        let path =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo/ruleset");
        let ruleset = load_ruleset(&path).expect("the Academy ruleset should load");
        let style_counts = [
            ("willpower", 4, 3),
            ("technique", 4, 4),
            ("intellect", 6, 6),
        ];

        for (style, cantrip_count, spell_count) in style_counts {
            let cantrips = ruleset
                .catalog
                .creation_categories
                .iter()
                .find(|category| category.id.as_str() == format!("ww.category.{style}_cantrips"))
                .expect("each Casting Style should have a cantrip category");
            let spells = ruleset
                .catalog
                .creation_categories
                .iter()
                .find(|category| category.id.as_str() == format!("ww.category.{style}_spells"))
                .expect("each Casting Style should have a spell category");

            assert_eq!(cantrips.kind, CharacterChoiceKind::Spell);
            assert_eq!(cantrips.minimum, cantrip_count);
            assert_eq!(cantrips.maximum, cantrip_count);
            assert_eq!(cantrips.options.len(), 39);
            assert_eq!(spells.kind, CharacterChoiceKind::Spell);
            assert_eq!(spells.minimum, spell_count);
            assert_eq!(spells.maximum, spell_count);
            assert_eq!(spells.options.len(), 29);

            for (category, expected_level) in [(cantrips, 0), (spells, 1)] {
                for option_id in &category.options {
                    let option = ruleset
                        .catalog
                        .options
                        .iter()
                        .find(|option| &option.id == option_id)
                        .expect("spell choice should resolve to a catalog option");
                    let [AtomicEffect::LearnSpell(spell_id)] = option.effects.as_slice() else {
                        panic!("{} should teach exactly one spell", option.id);
                    };
                    let spell = ruleset
                        .catalog
                        .spells
                        .iter()
                        .find(|spell| &spell.id == spell_id)
                        .expect("spell choice should resolve to a spell definition");
                    assert_eq!(
                        spell.level, expected_level,
                        "{} should only list spells at level {expected_level}",
                        option.id
                    );
                    assert!(
                        predicate_has_option(&option.prerequisites, &format!("ww.casting.{style}")),
                        "{} should be limited to its selected Casting Style",
                        option.id
                    );
                }
            }
        }

        for (spell_id, expected_level) in [
            ("ww.spell.engorgio", 2),
            ("ww.spell.expelliarmus", 2),
            ("ww.spell.incendio", 1),
            ("ww.spell.locomotor", 1),
            ("ww.spell.stupefy", 2),
        ] {
            let spell = ruleset
                .catalog
                .spells
                .iter()
                .find(|spell| spell.id.as_str() == spell_id)
                .expect("source spell should be present");
            assert_eq!(spell.level, expected_level, "{spell_id}");
        }
    }

    #[test]
    fn academy_spell_choices_should_be_the_last_creation_choices_before_review() {
        let path =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo/ruleset");
        let ruleset = load_ruleset(&path).expect("the Academy ruleset should load");
        let steps = &ruleset.catalog.creation_steps;
        let position = |id: &str| {
            steps
                .iter()
                .position(|step| step.id.as_str() == id)
                .unwrap_or_else(|| panic!("creation step `{id}` should exist"))
        };
        let spell_positions = steps
            .iter()
            .enumerate()
            .filter_map(|(index, step)| match &step.kind {
                CreationStepKind::Category(category)
                    if category.as_str().ends_with("_cantrips")
                        || category.as_str().ends_with("_spells") =>
                {
                    Some(index)
                }
                CreationStepKind::Identity
                | CreationStepKind::AbilityScores
                | CreationStepKind::AbilityAdjustments
                | CreationStepKind::Category(_)
                | CreationStepKind::Review => None,
            })
            .collect::<Vec<_>>();
        let first_spell = *spell_positions
            .first()
            .expect("spell choice steps should be configured");
        let last_spell = *spell_positions
            .last()
            .expect("spell choice steps should be configured");

        assert!(position("ww.step.wand") < first_spell);
        assert!(position("ww.step.identity") < first_spell);
        assert!(position("ww.step.abilities") < first_spell);
        assert!(position("ww.step.ability-adjustments") < first_spell);
        assert!(spell_positions.iter().copied().eq(first_spell..=last_spell));
        assert_eq!(last_spell + 1, position("ww.step.review"));

        for (style, step_id) in [
            ("ww.casting.willpower", "ww.step.willpower-cantrips"),
            ("ww.casting.technique", "ww.step.technique-cantrips"),
            ("ww.casting.intellect", "ww.step.intellect-cantrips"),
        ] {
            let mut creation = CharacterCreationState::new(7);
            creation.draft.selections.insert(
                ContentId::new("ww.category.casting_style").unwrap(),
                vec![ContentId::new(style).unwrap()],
            );
            let step = &steps[position(step_id)];
            assert!(
                !creation_step_is_available(&creation, step, &ruleset.catalog.options),
                "{step_id} should stay hidden until a wand is selected"
            );

            creation.draft.selections.insert(
                ContentId::new("ww.category.wand").unwrap(),
                vec![ContentId::new("ww.wand.pine-unicorn").unwrap()],
            );
            assert!(creation_step_is_available(
                &creation,
                step,
                &ruleset.catalog.options
            ));
        }
    }

    #[test]
    fn wands_and_wizards_spell_levels_should_match_the_source_list() {
        let academy_path =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo/ruleset");
        let packs = [
            load_ruleset(&ruleset_path("wands-wizards"))
                .expect("the standalone W&W ruleset should load"),
            load_ruleset(&academy_path).expect("the Academy ruleset should load"),
        ];

        for ruleset in packs {
            assert_eq!(
                ruleset
                    .catalog
                    .spells
                    .iter()
                    .filter(|spell| spell.level == 0)
                    .count(),
                40,
                "{} indexed cantrips",
                ruleset.manifest.id
            );
            assert_eq!(
                ruleset
                    .catalog
                    .spells
                    .iter()
                    .filter(|spell| spell.level == 1)
                    .count(),
                29,
                "{} level-one spells including the documented Calvorio exception",
                ruleset.manifest.id
            );
            assert_eq!(
                ruleset
                    .catalog
                    .spells
                    .iter()
                    .filter(|spell| spell.level == 3)
                    .count(),
                22,
                "{} third-level spells",
                ruleset.manifest.id
            );
            for (spell_id, level, school) in [
                ("ww.spell.anapneo", 0, "Healing"),
                ("ww.spell.lumos", 0, "Charms"),
                ("ww.spell.calvorio", 1, "Jinxes"),
                ("ww.spell.incendio", 1, "Transfiguration"),
                ("ww.spell.locomotor", 1, "Charms"),
                ("ww.spell.protego", 1, "Charms"),
                ("ww.spell.engorgio", 2, "Charms"),
                ("ww.spell.expelliarmus", 2, "Charms"),
                ("ww.spell.stupefy", 2, "Charms"),
                ("ww.spell.deprimo", 3, "Charms"),
                ("ww.spell.depulso", 3, "Charms"),
                ("ww.spell.dissonus-ululatus", 3, "Charms"),
                ("ww.spell.expecto-patronum", 3, "Charms"),
                ("ww.spell.fianto-duri", 3, "Charms"),
                ("ww.spell.fortissimum", 3, "Charms"),
                ("ww.spell.herbivicus", 3, "Charms"),
                ("ww.spell.lumos-maxima", 3, "Charms"),
                ("ww.spell.novum-spirare", 3, "Charms"),
                ("ww.spell.repello-inimicum", 3, "Charms"),
                ("ww.spell.confringo", 3, "Jinxes"),
                ("ww.spell.conjunctivia", 3, "Jinxes"),
                ("ww.spell.expulso", 3, "Jinxes"),
                ("ww.spell.impedimenta", 3, "Jinxes"),
                ("ww.spell.langlock", 3, "Jinxes"),
                ("ww.spell.avis", 3, "Transfiguration"),
                ("ww.spell.evanesco", 3, "Transfiguration"),
                ("ww.spell.ignis-laqueis", 3, "Transfiguration"),
                ("ww.spell.melofors", 3, "Transfiguration"),
                ("ww.spell.intus-sunt", 3, "Healing"),
                ("ww.spell.legilimens", 3, "Divination"),
                ("ww.spell.revelio", 3, "Divination"),
                ("ww.spell.muffliato", 2, "Charms"),
                ("ww.spell.capacious-extremis", 4, "Charms"),
                ("ww.spell.obliviate", 5, "Charms"),
                ("ww.spell.piertotum-locomotor", 5, "Charms"),
                ("ww.spell.sectumsempra", 4, "Jinxes"),
                ("ww.spell.nullum-effugium", 5, "Jinxes"),
                ("ww.spell.omnifracto", 5, "Jinxes"),
                ("ww.spell.orbis", 2, "Transfiguration"),
                ("ww.spell.reparifarge", 2, "Transfiguration"),
                ("ww.spell.lapifors", 4, "Transfiguration"),
                ("ww.spell.protego-totalum", 6, "Healing"),
                ("ww.spell.vulnera-sanentur", 6, "Healing"),
                ("ww.spell.fidelius-mysteria-celare", 9, "Charms"),
            ] {
                let spell = ruleset
                    .catalog
                    .spells
                    .iter()
                    .find(|spell| spell.id.as_str() == spell_id)
                    .unwrap_or_else(|| panic!("{} should define {spell_id}", ruleset.manifest.id));
                assert_eq!(spell.level, level, "{spell_id}: level");
                assert_eq!(spell.school, school, "{spell_id}: school");
            }
        }
    }

    fn expected_wands_and_wizards_school_spell_grants()
    -> BTreeSet<(&'static str, &'static str, u8, &'static str)> {
        BTreeSet::from([
            ("ww.school.charms", "selection", 2, "ww.spell.muffliato"),
            (
                "ww.school.charms",
                "selection",
                4,
                "ww.spell.capacious-extremis",
            ),
            ("ww.school.charms", "selection", 5, "ww.spell.obliviate"),
            (
                "ww.school.charms",
                "selection",
                5,
                "ww.spell.piertotum-locomotor",
            ),
            ("ww.school.jinxes", "selection", 3, "ww.spell.langlock"),
            ("ww.school.jinxes", "selection", 4, "ww.spell.sectumsempra"),
            (
                "ww.school.jinxes",
                "selection",
                5,
                "ww.spell.nullum-effugium",
            ),
            ("ww.school.jinxes", "selection", 5, "ww.spell.omnifracto"),
            (
                "ww.school.transfiguration",
                "selection",
                2,
                "ww.spell.orbis",
            ),
            (
                "ww.school.transfiguration",
                "selection",
                2,
                "ww.spell.reparifarge",
            ),
            (
                "ww.school.transfiguration",
                "selection",
                3,
                "ww.spell.ignis-laqueis",
            ),
            (
                "ww.school.transfiguration",
                "selection",
                4,
                "ww.spell.lapifors",
            ),
            ("ww.school.healing", "selection", 0, "ww.spell.anapneo"),
            ("ww.school.healing", "selection", 3, "ww.spell.intus-sunt"),
            (
                "ww.school.healing",
                "selection",
                6,
                "ww.spell.protego-totalum",
            ),
            (
                "ww.school.healing",
                "selection",
                6,
                "ww.spell.vulnera-sanentur",
            ),
            (
                "ww.feature.school.divination.legilimency",
                "feature",
                3,
                "ww.spell.legilimens",
            ),
            (
                "ww.feature.school.charms.secret-keeper",
                "feature",
                0,
                "ww.spell.fidelius-mysteria-celare",
            ),
        ])
    }

    #[test]
    fn wands_and_wizards_school_spell_grants_match_the_source_tables() {
        let academy_path =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo/ruleset");
        let packs = [
            load_ruleset(&ruleset_path("wands-wizards"))
                .expect("the standalone W&W ruleset should load"),
            load_ruleset(&academy_path).expect("the Academy ruleset should load"),
        ];
        let expected = expected_wands_and_wizards_school_spell_grants();

        for ruleset in packs {
            let actual = ruleset
                .catalog
                .bonus_spell_grants
                .iter()
                .flat_map(|grant| {
                    grant.spells.iter().map(|spell| {
                        (
                            grant.source.as_str(),
                            match grant.source_kind {
                                BonusSpellSourceKind::Selection => "selection",
                                BonusSpellSourceKind::Feature => "feature",
                            },
                            grant.slot_level.unwrap_or_default(),
                            spell.as_str(),
                        )
                    })
                })
                .collect::<BTreeSet<_>>();
            assert_eq!(
                actual, expected,
                "{} school spell table",
                ruleset.manifest.id
            );
        }
    }

    #[test]
    fn school_bonus_spells_are_not_manual_class_or_creation_picks() {
        let academy_path =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo/ruleset");
        let packs = [
            load_ruleset(&ruleset_path("wands-wizards"))
                .expect("the standalone W&W ruleset should load"),
            load_ruleset(&academy_path).expect("the Academy ruleset should load"),
        ];
        let bonus_ids = expected_wands_and_wizards_school_spell_grants()
            .iter()
            .map(|(_, _, _, spell)| *spell)
            .collect::<BTreeSet<_>>();

        for ruleset in packs {
            assert!(ruleset.catalog.bonus_spell_grants.iter().any(|grant| {
                grant.source.as_str() == "ww.feature.school.charms.secret-keeper"
                    && grant.slot_level.is_none()
                    && grant
                        .spells
                        .iter()
                        .any(|spell| spell.as_str() == "ww.spell.fidelius-mysteria-celare")
            }));

            for profile in &ruleset.catalog.magic_profiles {
                assert!(profile.spell_grants.iter().all(|grant| {
                    grant
                        .spells
                        .iter()
                        .all(|spell| !bonus_ids.contains(spell.as_str()))
                }));
            }
            for option in &ruleset.catalog.options {
                assert!(option.effects.iter().all(|effect| {
                    !matches!(effect, AtomicEffect::LearnSpell(spell) if bonus_ids.contains(spell.as_str()))
                }));
            }
        }
    }

    #[test]
    fn bonus_spell_grants_reject_missing_sources_and_slot_level_mismatches() {
        let mut ruleset = load_ruleset(&ruleset_path("wands-wizards"))
            .expect("the standalone W&W ruleset should load");
        let grant = ruleset
            .catalog
            .bonus_spell_grants
            .first_mut()
            .expect("the ruleset should define school spell grants");
        grant.source = ContentId::new("ww.school.missing").unwrap();
        grant.slot_level = Some(3);

        let diagnostics = validate_ruleset(&ruleset);
        assert!(
            diagnostics
                .iter()
                .any(|diagnostic| { diagnostic.code == "ruleset.missing-bonus-spell-source" })
        );
        assert!(
            diagnostics
                .iter()
                .any(|diagnostic| { diagnostic.code == "ruleset.bonus-spell-level-mismatch" })
        );
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "the source assertions cover both W&W spell catalogs in one load pass"
    )]
    fn stupefy_and_rennervate_use_the_source_ranges_durations_and_counter_effect() {
        let roots = [
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../rulesets/wands-wizards"),
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo/ruleset"),
        ];
        for root in roots {
            let ruleset = load_ruleset(&root).expect("W&W pack should load");
            let find_spell = |id: &str| {
                ruleset
                    .catalog
                    .spells
                    .iter()
                    .find(|spell| spell.id.as_str() == id)
                    .unwrap_or_else(|| panic!("{} should include {id}", ruleset.manifest.id))
            };
            let stupefy = find_spell("ww.spell.stupefy");
            assert_eq!(
                stupefy.casting.targets,
                SpellTargets::OpponentWithin { feet: 60 }
            );
            assert!(matches!(
                stupefy.effects.as_slice(),
                [SpellEffect::RangedSpellAttack {
                    on_hit,
                    on_hit_upcast,
                    on_hit_cantrip_scaling,
                    ..
                }]
                    if matches!(on_hit.as_slice(), [SpellEffect::ApplyCondition { condition, rounds: 100, .. }]
                        if condition.as_str() == "ww.condition.unconscious")
                        && on_hit_upcast.len() == 2
                        && on_hit_upcast[0].slot_level == 3
                        && matches!(on_hit_upcast[0].additional_effects.as_slice(),
                            [SpellEffect::ApplyCondition { rounds: 600, .. }])
                        && on_hit_upcast[1].slot_level == 4
                        && matches!(on_hit_upcast[1].additional_effects.as_slice(),
                            [SpellEffect::ApplyCondition { rounds: 4800, .. }])
                        && on_hit_cantrip_scaling.is_empty()
            ));
            assert!(stupefy.upcast.is_empty());

            let rennervate = find_spell("ww.spell.rennervate");
            assert_eq!(
                rennervate.casting.targets,
                SpellTargets::VisibleLivingWithin { feet: 10 }
            );
            assert!(matches!(
                rennervate.effects.as_slice(),
                [SpellEffect::RemoveCondition { condition }]
                    if condition.as_str() == "ww.condition.unconscious"
            ));
            let reparifors = find_spell("ww.spell.reparifors");
            assert_eq!(
                reparifors.casting.targets,
                SpellTargets::VisibleCreatureWithin { feet: 5 }
            );
            assert!(matches!(
                reparifors.effects.as_slice(),
                [
                    SpellEffect::Healing { dice },
                    SpellEffect::RemoveOneCondition { conditions }
                ] if dice == &[DiceGroup { count: 1, sides: 8 }]
                    && conditions.iter().map(ContentId::as_str).collect::<Vec<_>>()
                        == [
                            "ww.condition.conjunctivia",
                            "ww.condition.deafened",
                            "ww.condition.petrificus-paralyzed",
                            "ww.condition.poisoned",
                        ]
            ));
            assert_eq!(reparifors.upcast.len(), 8);
            assert!(reparifors.upcast.iter().all(|step| {
                matches!(
                    step.additional_effects.as_slice(),
                    [SpellEffect::Healing { dice }]
                        if dice == &[DiceGroup { count: 1, sides: 8 }]
                )
            }));
            let ferula = find_spell("ww.spell.ferula");
            assert_eq!(
                ferula.casting.targets,
                SpellTargets::VisibleCreatureWithin { feet: 30 }
            );
            assert!(matches!(
                ferula.effects.as_slice(),
                [SpellEffect::CastingAbilityHealing {
                    dice,
                    ability_modifier_multiplier: 2,
                    target_hp_at_most_percent: Some(50),
                    ..
                }] if dice.is_empty()
            ));
            assert!(
                ferula.description.contains(
                    "Bandaging and Medicine stabilization benefits are not supported yet"
                )
            );
            assert!(ruleset.catalog.conditions.iter().any(|condition| {
                condition.id.as_str() == "ww.condition.unconscious"
                    && condition.prevents_actions
                    && condition.attack_rolls_against == Some(storyforge_core::RollMode::Advantage)
            }));
        }
    }

    #[test]
    fn academy_reparifors_character_choice_summaries_include_the_condition_cure() {
        let root =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo/ruleset");
        let ruleset = load_ruleset(&root).expect("Academy W&W ruleset should load");
        for id in [
            "ww.magic.willpower-reparifors",
            "ww.magic.technique-reparifors",
            "ww.magic.intellect-reparifors",
        ] {
            let option = ruleset
                .catalog
                .options
                .iter()
                .find(|option| option.id.as_str() == id)
                .unwrap_or_else(|| panic!("Academy should include option {id}"));
            assert!(option.description.contains("1d8"), "{id}");
            assert!(option.description.contains("remove one active"), "{id}");
            for condition in ["Blinded", "Deafened", "Paralyzed", "Poisoned"] {
                assert!(option.description.contains(condition), "{id}: {condition}");
            }
            assert!(
                option.description.contains("Disease cures are not modeled"),
                "{id}"
            );
        }
    }

    #[test]
    fn bombarda_matches_source_attack_and_scaling_in_both_wands_packs() {
        let roots = [
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../rulesets/wands-wizards"),
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo/ruleset"),
        ];
        for root in roots {
            let ruleset = load_ruleset(&root).expect("W&W pack should load");
            let bombarda = ruleset
                .catalog
                .spells
                .iter()
                .find(|spell| spell.id.as_str() == "ww.spell.bombarda")
                .expect("W&W pack should include Bombarda");
            assert_eq!(bombarda.level, 0);
            assert_eq!(bombarda.school, "Jinxes");
            assert_eq!(
                bombarda.casting.targets,
                SpellTargets::OpponentWithin { feet: 60 }
            );
            let [
                SpellEffect::RangedSpellAttack {
                    on_hit,
                    on_hit_cantrip_scaling,
                    on_hit_upcast,
                    ..
                },
            ] = bombarda.effects.as_slice()
            else {
                panic!("Bombarda should make one ranged attack")
            };
            assert!(matches!(
                on_hit.as_slice(),
                [SpellEffect::Damage { dice, damage_type, .. }]
                    if dice == &[DiceGroup { count: 1, sides: 10 }]
                        && damage_type.as_str() == "ww.damage.bludgeoning"
            ));
            assert_eq!(
                on_hit_cantrip_scaling
                    .iter()
                    .map(|scale| scale.character_level)
                    .collect::<Vec<_>>(),
                [5, 11, 17]
            );
            assert!(
                on_hit_cantrip_scaling
                    .iter()
                    .all(|scale| scale.additional_effects == *on_hit)
            );
            assert!(on_hit_upcast.is_empty());
            assert!(bombarda.cantrip_scaling.is_empty());
            assert!(bombarda.upcast.is_empty());
        }
    }

    #[test]
    fn furnunculus_matches_source_attack_condition_and_scaling_in_both_wands_packs() {
        let roots = [
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../rulesets/wands-wizards"),
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo/ruleset"),
        ];
        for root in roots {
            let ruleset = load_ruleset(&root).expect("W&W pack should load");
            let furnunculus = ruleset
                .catalog
                .spells
                .iter()
                .find(|spell| spell.id.as_str() == "ww.spell.furnunculus")
                .expect("W&W pack should include Furnunculus");
            assert_eq!(furnunculus.level, 0);
            assert_eq!(furnunculus.school, "Jinxes");
            assert_eq!(
                furnunculus.casting.targets,
                SpellTargets::OpponentWithin { feet: 60 }
            );
            let [
                SpellEffect::RangedSpellAttack {
                    on_hit,
                    on_hit_cantrip_scaling,
                    on_hit_upcast,
                    ..
                },
            ] = furnunculus.effects.as_slice()
            else {
                panic!("Furnunculus should make one ranged attack")
            };
            assert!(matches!(
                on_hit.as_slice(),
                [
                    SpellEffect::Damage { dice, damage_type, .. },
                    SpellEffect::ApplyCondition { condition, rounds: 1, .. }
                ] if dice == &[DiceGroup { count: 1, sides: 4 }]
                    && damage_type.as_str() == "ww.damage.psychic"
                    && condition.as_str() == "ww.condition.furnunculus"
            ));
            assert_eq!(
                on_hit_cantrip_scaling
                    .iter()
                    .map(|scale| scale.character_level)
                    .collect::<Vec<_>>(),
                [5, 11, 17]
            );
            assert!(on_hit_cantrip_scaling.iter().all(|scale| {
                matches!(scale.additional_effects.as_slice(), [SpellEffect::Damage { dice, damage_type, .. }]
                    if dice == &[DiceGroup { count: 1, sides: 4 }]
                        && damage_type.as_str() == "ww.damage.psychic")
            }));
            assert!(on_hit_upcast.is_empty());
            assert!(furnunculus.cantrip_scaling.is_empty());
            assert!(furnunculus.upcast.is_empty());
            assert!(ruleset.catalog.conditions.iter().any(|condition| {
                condition.id.as_str() == "ww.condition.furnunculus"
                    && !condition.prevents_actions
                    && condition.attack_rolls_by == Some(storyforge_core::RollMode::Disadvantage)
            }));
        }
    }

    #[test]
    fn rictusempra_matches_source_attack_and_incapacitation_in_both_wands_packs() {
        let roots = [
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../rulesets/wands-wizards"),
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo/ruleset"),
        ];
        for root in roots {
            let ruleset = load_ruleset(&root).expect("W&W pack should load");
            let spell = ruleset
                .catalog
                .spells
                .iter()
                .find(|spell| spell.id.as_str() == "ww.spell.rictusempra")
                .expect("W&W pack should include Rictusempra");
            assert_eq!(spell.level, 1);
            assert_eq!(spell.school, "Charms");
            assert_eq!(
                spell.casting.targets,
                SpellTargets::OpponentWithin { feet: 60 }
            );
            let [
                SpellEffect::RangedSpellAttack {
                    on_hit,
                    on_hit_cantrip_scaling,
                    on_hit_upcast,
                    ..
                },
            ] = spell.effects.as_slice()
            else {
                panic!("Rictusempra should make one ranged spell attack")
            };
            assert!(matches!(
                on_hit.as_slice(),
                [SpellEffect::ApplyCondition { condition, rounds: 1, .. }]
                    if condition.as_str() == "ww.condition.rictusempra"
            ));
            assert!(on_hit_cantrip_scaling.is_empty());
            assert!(on_hit_upcast.is_empty());
            assert!(ruleset.catalog.conditions.iter().any(|condition| {
                condition.id.as_str() == "ww.condition.rictusempra"
                    && condition.prevents_actions
                    && condition.attack_rolls_against.is_none()
                    && condition.attack_rolls_by.is_none()
            }));
            assert!(ruleset.catalog.magic_profiles.iter().all(|profile| {
                profile.spell_grants.iter().any(|grant| {
                    grant
                        .spells
                        .iter()
                        .any(|id| id.as_str() == "ww.spell.rictusempra")
                })
            }));
        }
    }

    #[test]
    fn densaugeo_matches_source_attack_damage_condition_and_upcasting_in_both_wands_packs() {
        let roots = [
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../rulesets/wands-wizards"),
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo/ruleset"),
        ];
        for root in roots {
            let ruleset = load_ruleset(&root).expect("W&W pack should load");
            let spell = ruleset
                .catalog
                .spells
                .iter()
                .find(|spell| spell.id.as_str() == "ww.spell.densaugeo")
                .expect("W&W pack should include Densaugeo");
            assert_eq!(spell.level, 1);
            assert_eq!(spell.school, "Jinxes");
            assert_eq!(
                spell.casting.targets,
                SpellTargets::OpponentWithin { feet: 60 }
            );
            let [
                SpellEffect::RangedSpellAttack {
                    on_hit,
                    on_hit_cantrip_scaling,
                    on_hit_upcast,
                    ..
                },
            ] = spell.effects.as_slice()
            else {
                panic!("Densaugeo should make one ranged spell attack")
            };
            assert!(matches!(
                on_hit.as_slice(),
                [
                    SpellEffect::Damage { dice, damage_type, .. },
                    SpellEffect::ApplyCondition { condition, rounds: 1, .. }
                ] if dice == &[DiceGroup { count: 2, sides: 8 }]
                    && damage_type.as_str() == "ww.damage.psychic"
                    && condition.as_str() == "ww.condition.densaugeo"
            ));
            assert!(on_hit_cantrip_scaling.is_empty());
            assert_eq!(
                on_hit_upcast
                    .iter()
                    .map(|step| step.slot_level)
                    .collect::<Vec<_>>(),
                [2, 3, 4, 5, 6, 7, 8, 9]
            );
            assert!(on_hit_upcast.iter().all(|step| matches!(
                step.additional_effects.as_slice(),
                [SpellEffect::Damage { dice, damage_type, .. }]
                    if dice == &[DiceGroup { count: 1, sides: 8 }]
                        && damage_type.as_str() == "ww.damage.psychic"
            )));
            assert!(spell.upcast.is_empty());
            assert!(ruleset.catalog.conditions.iter().any(|condition| {
                condition.id.as_str() == "ww.condition.densaugeo"
                    && !condition.prevents_actions
                    && condition.attack_rolls_by == Some(storyforge_core::RollMode::Disadvantage)
            }));
            assert!(ruleset.catalog.magic_profiles.iter().all(|profile| {
                profile.spell_grants.iter().any(|grant| {
                    grant
                        .spells
                        .iter()
                        .any(|id| id.as_str() == "ww.spell.densaugeo")
                })
            }));
        }
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "the fixture walks the ordered creation steps and save boundaries together"
    )]
    fn academy_creation_should_complete_every_house_casting_style_and_student_pack() {
        let campaign_ruleset_path =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo/ruleset");
        let ruleset =
            load_ruleset(&campaign_ruleset_path).expect("the Academy campaign ruleset should load");
        let diagnostics = validate_ruleset(&ruleset);
        assert!(
            diagnostics.is_empty(),
            "the Academy ruleset should be strict-valid: {diagnostics:?}"
        );
        let creation_catalog = CreationCatalog {
            steps: &ruleset.catalog.creation_steps,
            categories: &ruleset.catalog.creation_categories,
            options: &ruleset.catalog.options,
            abilities: &ruleset.catalog.abilities,
            features: &ruleset.catalog.features,
            ..CreationCatalog::default()
        };
        let houses = ruleset
            .catalog
            .creation_categories
            .iter()
            .find(|category| category.kind == CharacterChoiceKind::House)
            .expect("the Academy ruleset should define Houses")
            .options
            .clone();
        let casting_styles = ruleset
            .catalog
            .creation_categories
            .iter()
            .find(|category| category.kind == CharacterChoiceKind::Class)
            .expect("the Academy ruleset should define Casting Styles")
            .options
            .clone();
        let student_packs = ruleset
            .catalog
            .creation_categories
            .iter()
            .find(|category| category.kind == CharacterChoiceKind::Equipment)
            .expect("the Academy ruleset should define Student's Packs")
            .options
            .clone();

        for house in houses {
            for casting_style in &casting_styles {
                for student_pack in &student_packs {
                    let case = format!(
                        "House {house} with Casting Style {casting_style} and Student's Pack {student_pack}"
                    );
                    let mut state = CharacterCreationState::new(42);
                    state.stage = CreationStage::Configured;

                    for step in &ruleset.catalog.creation_steps {
                        if !creation_step_is_available(&state, step, &ruleset.catalog.options) {
                            continue;
                        }
                        match &step.kind {
                            CreationStepKind::Category(category_id) => {
                                let category = ruleset
                                    .catalog
                                    .creation_categories
                                    .iter()
                                    .find(|category| &category.id == category_id)
                                    .expect("creation steps should reference a category");
                                let desired = match &category.kind {
                                    CharacterChoiceKind::House => Some(&house),
                                    CharacterChoiceKind::Class => Some(casting_style),
                                    CharacterChoiceKind::Equipment => Some(student_pack),
                                    _ => None,
                                };
                                let mut accepted = 0;
                                for option in desired
                                    .into_iter()
                                    .chain(category.options.iter().filter(|_| desired.is_none()))
                                {
                                    if accepted == usize::from(category.minimum) {
                                        break;
                                    }
                                    let command = CreationCommand::ChooseConfiguredOption {
                                        category: category.id.clone(),
                                        option: option.clone(),
                                    };
                                    let events = handle_creation_command_with_catalog(
                                        &state,
                                        &command,
                                        creation_catalog,
                                    );
                                    if events.iter().any(|event| {
                                        matches!(event, CreationEvent::CreationRejected { .. })
                                    }) {
                                        continue;
                                    }
                                    apply_creation_events(&mut state, &events);
                                    accepted += 1;
                                }
                                assert_eq!(
                                    accepted,
                                    usize::from(category.minimum),
                                    "{case}: could not satisfy category {}",
                                    category.title
                                );
                            }
                            CreationStepKind::Identity => {
                                apply_creation_command(
                                    &mut state,
                                    &CreationCommand::SetName {
                                        name: "Aster Vale".to_owned(),
                                    },
                                    creation_catalog,
                                    &case,
                                );
                                apply_creation_command(
                                    &mut state,
                                    &CreationCommand::SetPronouns {
                                        pronouns: "they/them".to_owned(),
                                    },
                                    creation_catalog,
                                    &case,
                                );
                            }
                            CreationStepKind::AbilityScores => {
                                apply_creation_command(
                                    &mut state,
                                    &CreationCommand::ChooseAbilityMethod {
                                        method: AbilityGenerationMethod::PointBuy,
                                    },
                                    creation_catalog,
                                    &case,
                                );
                                let scores = [
                                    (Ability::Strength, 15),
                                    (Ability::Dexterity, 14),
                                    (Ability::Constitution, 13),
                                    (Ability::Intelligence, 12),
                                    (Ability::Wisdom, 9),
                                    (Ability::Charisma, 9),
                                ];
                                for (ability, target) in scores {
                                    for _ in 8..target {
                                        apply_creation_command(
                                            &mut state,
                                            &CreationCommand::AdjustPointBuy { ability, delta: 1 },
                                            creation_catalog,
                                            &case,
                                        );
                                    }
                                }
                                apply_creation_command(
                                    &mut state,
                                    &CreationCommand::ConfirmAbilityScores,
                                    creation_catalog,
                                    &case,
                                );
                            }
                            CreationStepKind::AbilityAdjustments => {
                                for grant in ability_adjustment_grants(
                                    &state.draft.selections,
                                    &ruleset.catalog,
                                ) {
                                    for _ in 0..grant.count {
                                        let ability = ruleset
                                            .catalog
                                            .abilities
                                            .first()
                                            .expect("the ruleset should define abilities")
                                            .id
                                            .clone();
                                        apply_creation_command(
                                            &mut state,
                                            &CreationCommand::ChooseAbilityAdjustment {
                                                source: grant.source.clone(),
                                                ability,
                                            },
                                            creation_catalog,
                                            &case,
                                        );
                                    }
                                }
                            }
                            CreationStepKind::Review => {
                                assert!(
                                    configured_creation_problems(&state, creation_catalog)
                                        .is_empty(),
                                    "{case}: review should have no missing choices"
                                );
                                apply_creation_command(
                                    &mut state,
                                    &CreationCommand::ConfirmCharacter,
                                    creation_catalog,
                                    &case,
                                );
                                assert_eq!(state.stage, CreationStage::Complete, "{case}");
                                let saved = ron::to_string(&state)
                                    .expect("completed creation state should serialize");
                                let resumed: CharacterCreationState = ron::from_str(&saved)
                                    .expect("completed creation state should resume");
                                assert_eq!(resumed, state, "{case}: review should round-trip");
                                state = resumed;
                                continue;
                            }
                        }

                        apply_creation_command(
                            &mut state,
                            &CreationCommand::AdvanceStage,
                            creation_catalog,
                            &case,
                        );
                        let saved = ron::to_string(&state)
                            .expect("configured creation state should serialize");
                        let resumed: CharacterCreationState =
                            ron::from_str(&saved).expect("configured creation state should resume");
                        assert_eq!(resumed, state, "{case}: step boundary should round-trip");
                        state = resumed;
                    }

                    let outcome = complete_configured_character(
                        &state,
                        ruleset.manifest.id.clone(),
                        ruleset.fingerprint.clone(),
                        &ruleset.catalog,
                        &ruleset.manifest.capabilities,
                        ContentId::new("academy.scene.arrival").unwrap(),
                    )
                    .unwrap_or_else(|error| panic!("{case}: {error}"));
                    let aggregate = outcome.aggregate;
                    assert_eq!(aggregate.total_level(), 1, "{case}");
                    assert!(
                        aggregate
                            .selections
                            .values()
                            .flatten()
                            .any(|selected| selected == &house),
                        "{case}: House selection should be retained"
                    );
                    assert!(
                        aggregate
                            .selections
                            .get(&ContentId::new("ww.category.equipment").unwrap())
                            .is_some_and(|selected| selected.contains(student_pack)),
                        "{case}: Student's Pack selection should be retained"
                    );
                    assert!(
                        aggregate
                            .classes
                            .iter()
                            .any(|class| &class.class_id == casting_style),
                        "{case}: Casting Style should become the level-one class"
                    );
                    let selected_school = aggregate
                        .selections
                        .get(&ContentId::new("ww.category.school").unwrap())
                        .and_then(|selected| selected.first())
                        .expect("the completed character should select a School of Magic");
                    let school_feature_count = aggregate
                        .selections
                        .get(&ContentId::new("ww.category.school_feature").unwrap())
                        .map_or(0, Vec::len);
                    assert_eq!(
                        school_feature_count,
                        usize::from(casting_style.as_str() != "ww.casting.intellect"),
                        "{case}: only Willpower and Technique choose a level-one school feature"
                    );
                    if let Some(selected_feature) = aggregate
                        .selections
                        .get(&ContentId::new("ww.category.school_feature").unwrap())
                        .and_then(|selected| selected.first())
                    {
                        let option = ruleset
                            .catalog
                            .options
                            .iter()
                            .find(|option| &option.id == selected_feature)
                            .expect("the selected school feature should be a catalog option");
                        for feature in &option.features {
                            assert!(
                                aggregate.features.contains(feature),
                                "{case}: selected feature {feature} should appear on the character"
                            );
                        }
                    }
                    let auror_skill_count = aggregate
                        .selections
                        .get(&ContentId::new("ww.category.auror-training-skills").unwrap())
                        .map_or(0, Vec::len);
                    assert_eq!(
                        auror_skill_count,
                        usize::from(
                            casting_style.as_str() != "ww.casting.intellect"
                                && selected_school.as_str() == "ww.school.jinxes"
                        ) * 2,
                        "{case}: Auror Training supplies two skill choices"
                    );
                    let remedies_skill_count = aggregate
                        .selections
                        .get(&ContentId::new("ww.category.natural-remedies-skill").unwrap())
                        .map_or(0, Vec::len);
                    assert_eq!(
                        remedies_skill_count,
                        usize::from(
                            casting_style.as_str() != "ww.casting.intellect"
                                && selected_school.as_str() == "ww.school.healing"
                        ),
                        "{case}: Natural Remedies supplies one skill choice"
                    );
                    let (expected_hit_die, expected_cantrips, expected_spells, base_ac) =
                        match casting_style.as_str() {
                            "ww.casting.willpower" => (10, 4, 3, 13),
                            "ww.casting.technique" => (6, 4, 4, 10),
                            "ww.casting.intellect" => (8, 6, 6, 10),
                            other => panic!("unexpected Casting Style {other}"),
                        };
                    let class = aggregate
                        .classes
                        .first()
                        .expect("the completed character should have one class");
                    assert_eq!(class.hit_die, expected_hit_die, "{case}: hit die");
                    let count_spells_at_level =
                        |level| {
                            aggregate
                                .spellcasting
                                .known_spells
                                .iter()
                                .filter(|known| {
                                    !aggregate.spellcasting.bonus_spells.contains(*known)
                                        && ruleset.catalog.spells.iter().any(|spell| {
                                            &spell.id == *known && spell.level == level
                                        })
                                })
                                .count()
                        };
                    let expected_bonus_spells = if selected_school.as_str() == "ww.school.healing" {
                        vec![ContentId::new("ww.spell.anapneo").unwrap()]
                    } else {
                        Vec::new()
                    };
                    assert_eq!(
                        aggregate.spellcasting.bonus_spells, expected_bonus_spells,
                        "{case}: automatic School of Magic spells"
                    );
                    assert_eq!(
                        count_spells_at_level(0),
                        expected_cantrips,
                        "{case}: level-one cantrips against the class table"
                    );
                    assert_eq!(
                        count_spells_at_level(1),
                        expected_spells,
                        "{case}: level-one spells against the class table"
                    );
                    let first_level_slot = aggregate
                        .spellcasting
                        .slots
                        .get(&1)
                        .expect("each Casting Style should grant first-level slots");
                    assert_eq!(first_level_slot.current, 2, "{case}: current slots");
                    assert_eq!(first_level_slot.maximum, 2, "{case}: maximum slots");
                    let sorcery_id = ContentId::new("ww.resource.sorcery_points").unwrap();
                    assert_eq!(aggregate.resources[&sorcery_id].maximum, 0, "{case}");

                    let derived = derive_character(&aggregate, &ruleset.catalog)
                        .unwrap_or_else(|error| panic!("{case}: {error}"));
                    let score = |id: &str| {
                        i32::from(
                            *aggregate
                                .abilities
                                .get(&ContentId::new(id).unwrap())
                                .expect("completed character should have each ability"),
                        )
                    };
                    let modifier = |score: i32| (score - 10).div_euclid(2);
                    let hit_points_id = ContentId::new("core.derived.max_hit_points").unwrap();
                    assert_eq!(
                        derived.values[&hit_points_id],
                        i32::from(expected_hit_die) + modifier(score("core.ability.constitution")),
                        "{case}: level-one hit points should use the class hit die"
                    );
                    let armor_class_id = ContentId::new("core.derived.armor_class").unwrap();
                    assert_eq!(
                        derived.values[&armor_class_id],
                        base_ac + modifier(score("core.ability.dexterity")),
                        "{case}: level-one Armor Class"
                    );
                    let pack_definition = ruleset
                        .catalog
                        .options
                        .iter()
                        .find(|option| &option.id == student_pack)
                        .expect("the selected Student's Pack should have an option definition");
                    let expected_items: Vec<_> = pack_definition
                        .effects
                        .iter()
                        .filter_map(|effect| match effect {
                            AtomicEffect::GrantItem(item) => Some(item),
                            _ => None,
                        })
                        .collect();
                    for (index, item) in expected_items.iter().enumerate() {
                        if expected_items[..index].contains(item) {
                            continue;
                        }
                        let expected_count = expected_items
                            .iter()
                            .filter(|candidate| *candidate == item)
                            .count();
                        let actual_count = aggregate
                            .inventory
                            .iter()
                            .filter(|actual| actual.as_str() == item.as_str())
                            .count();
                        assert!(
                            actual_count >= expected_count,
                            "{case}: inventory should contain {expected_count} copies of {item}"
                        );
                    }
                    derive_character(&aggregate, &ruleset.catalog)
                        .unwrap_or_else(|error| panic!("{case}: {error}"));

                    let saved = ron::to_string(&aggregate)
                        .expect("completed character aggregate should serialize");
                    let resumed: CharacterAggregate =
                        ron::from_str(&saved).expect("completed character aggregate should resume");
                    assert_eq!(resumed, aggregate, "{case}: character should round-trip");
                }
            }
        }
    }

    #[test]
    fn switching_to_intellect_should_remove_level_one_school_feature_choices() {
        let path =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo/ruleset");
        let ruleset = load_ruleset(&path).expect("the Academy ruleset should load");
        let catalog = CreationCatalog {
            steps: &ruleset.catalog.creation_steps,
            categories: &ruleset.catalog.creation_categories,
            options: &ruleset.catalog.options,
            abilities: &ruleset.catalog.abilities,
            features: &ruleset.catalog.features,
            ..CreationCatalog::default()
        };
        let mut state = CharacterCreationState::new(42);
        state.stage = CreationStage::Configured;
        state.configured_step = 1;
        state.draft.selections.insert(
            ContentId::new("ww.category.casting_style").unwrap(),
            vec![ContentId::new("ww.casting.willpower").unwrap()],
        );
        state.draft.selections.insert(
            ContentId::new("ww.category.school").unwrap(),
            vec![ContentId::new("ww.school.jinxes").unwrap()],
        );
        state.draft.selections.insert(
            ContentId::new("ww.category.school_feature").unwrap(),
            vec![ContentId::new("ww.school_feature.jinxes.auror-training").unwrap()],
        );
        state.draft.selections.insert(
            ContentId::new("ww.category.auror-training-skills").unwrap(),
            vec![
                ContentId::new("ww.school_feature.auror-skill.investigation").unwrap(),
                ContentId::new("ww.school_feature.auror-skill.stealth").unwrap(),
            ],
        );
        state.draft.selections.insert(
            ContentId::new("ww.category.willpower_cantrips").unwrap(),
            vec![ContentId::new("ww.magic.willpower-accio").unwrap()],
        );
        state.draft.selections.insert(
            ContentId::new("ww.category.willpower_spells").unwrap(),
            vec![ContentId::new("ww.magic.willpower-arresto-momentum").unwrap()],
        );

        let events = handle_creation_command_with_catalog(
            &state,
            &CreationCommand::ChooseConfiguredOption {
                category: ContentId::new("ww.category.casting_style").unwrap(),
                option: ContentId::new("ww.casting.intellect").unwrap(),
            },
            catalog,
        );
        assert!(
            events
                .iter()
                .all(|event| !matches!(event, CreationEvent::CreationRejected { .. })),
            "switching casting style should be accepted: {events:?}"
        );
        apply_creation_events(&mut state, &events);

        assert!(
            state
                .draft
                .selections
                .get(&ContentId::new("ww.category.school_feature").unwrap())
                .is_none_or(Vec::is_empty)
        );
        assert!(
            state
                .draft
                .selections
                .get(&ContentId::new("ww.category.auror-training-skills").unwrap())
                .is_none_or(Vec::is_empty)
        );
        assert!(
            state
                .draft
                .selections
                .get(&ContentId::new("ww.category.willpower_cantrips").unwrap())
                .is_none_or(Vec::is_empty),
            "changing Casting Style should remove its spell picks"
        );
        assert!(
            state
                .draft
                .selections
                .get(&ContentId::new("ww.category.willpower_spells").unwrap())
                .is_none_or(Vec::is_empty),
            "changing Casting Style should remove its spell picks"
        );
        let school_feature_step = ruleset
            .catalog
            .creation_steps
            .iter()
            .find(|step| step.id.as_str() == "ww.step.school-feature")
            .expect("the Academy should define the conditional school-feature step");
        assert!(!creation_step_is_available(
            &state,
            school_feature_step,
            &ruleset.catalog.options
        ));
    }

    #[test]
    fn each_school_should_offer_two_level_one_features_to_willpower_and_technique() {
        let path =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo/ruleset");
        let ruleset = load_ruleset(&path).expect("the Academy ruleset should load");
        let school_category = ruleset
            .catalog
            .creation_categories
            .iter()
            .find(|category| category.id.as_str() == "ww.category.school")
            .expect("the Academy should define Schools of Magic");
        let feature_category = ruleset
            .catalog
            .creation_categories
            .iter()
            .find(|category| category.id.as_str() == "ww.category.school_feature")
            .expect("the Academy should define level-one school features");

        for casting_style in [
            "ww.casting.willpower",
            "ww.casting.technique",
            "ww.casting.intellect",
        ] {
            for school in &school_category.options {
                let mut state = CharacterCreationState::new(42);
                state.stage = CreationStage::Configured;
                state.draft.selections.insert(
                    ContentId::new("ww.category.casting_style").unwrap(),
                    vec![ContentId::new(casting_style).unwrap()],
                );
                state
                    .draft
                    .selections
                    .insert(school_category.id.clone(), vec![school.clone()]);
                let available = feature_category
                    .options
                    .iter()
                    .filter(|option_id| {
                        let option = ruleset
                            .catalog
                            .options
                            .iter()
                            .find(|option| &option.id == *option_id)
                            .expect("school-feature categories should reference options");
                        option.prerequisites.iter().all(|predicate| {
                            creation_predicate_matches(&state, predicate, &ruleset.catalog.options)
                        })
                    })
                    .count();
                let expected = usize::from(casting_style != "ww.casting.intellect") * 2;
                assert_eq!(
                    available, expected,
                    "{casting_style} with {school} should expose the source-defined choices"
                );
            }
        }
    }

    fn apply_creation_command(
        state: &mut CharacterCreationState,
        command: &CreationCommand,
        catalog: CreationCatalog<'_>,
        case: &str,
    ) {
        let events = handle_creation_command_with_catalog(state, command, catalog);
        assert!(
            events
                .iter()
                .all(|event| !matches!(event, CreationEvent::CreationRejected { .. })),
            "{case}: command {command:?} should be accepted; got {events:?}"
        );
        apply_creation_events(state, &events);
    }

    #[test]
    fn validation_should_report_a_missing_skill_ability() {
        let mut ruleset = load_ruleset(&ruleset_path("wands-wizards")).unwrap();
        ruleset.catalog.skills[0].ability =
            storyforge_core::ContentId::new("missing.ability").unwrap();

        let diagnostics = validate_ruleset(&ruleset);

        assert!(
            diagnostics
                .iter()
                .any(|diagnostic| diagnostic.code == "ruleset.missing-skill-ability")
        );
    }

    #[test]
    fn diffindo_matches_the_creature_save_damage_rule_in_both_wands_packs() {
        let roots = [
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../rulesets/wands-wizards"),
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo/ruleset"),
        ];
        for root in roots {
            let ruleset = load_ruleset(&root).expect("W&W pack should load");
            let spell = ruleset
                .catalog
                .spells
                .iter()
                .find(|spell| spell.id.as_str() == "ww.spell.diffindo")
                .expect("W&W pack should include Diffindo");
            assert_eq!(spell.level, 1);
            assert_eq!(spell.school, "Charms");
            assert_eq!(
                spell.casting.targets,
                SpellTargets::VisibleCreatureWithin { feet: 30 }
            );
            let [
                SpellEffect::SavingThrow {
                    ability,
                    on_success,
                    on_failure,
                    half_damage_on_success,
                    ..
                },
            ] = spell.effects.as_slice()
            else {
                panic!("Diffindo should use one Dexterity saving throw")
            };
            assert_eq!(ability.as_str(), "core.ability.dexterity");
            assert!(*half_damage_on_success);
            for branch in [on_success, on_failure] {
                assert!(matches!(
                    branch.as_slice(),
                    [SpellEffect::Damage { dice, damage_type, .. }]
                        if dice == &[DiceGroup { count: 4, sides: 4 }]
                            && damage_type.as_str() == "ww.damage.slashing"
                ));
            }
            assert!(ruleset.catalog.magic_profiles.iter().all(|profile| {
                profile.spell_grants.iter().any(|grant| {
                    grant
                        .spells
                        .iter()
                        .any(|id| id.as_str() == "ww.spell.diffindo")
                })
            }));
        }
    }

    #[test]
    fn flipendo_matches_source_save_damage_knockback_and_discloses_prone_limit_in_both_wands_packs()
    {
        let roots = [
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../rulesets/wands-wizards"),
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo/ruleset"),
        ];
        for root in roots {
            let ruleset = load_ruleset(&root).expect("W&W pack should load");
            let spell = ruleset
                .catalog
                .spells
                .iter()
                .find(|spell| spell.id.as_str() == "ww.spell.flipendo")
                .expect("W&W pack should include Flipendo");
            assert_eq!(spell.level, 1);
            assert_eq!(spell.school, "Jinxes");
            assert_eq!(
                spell.casting.targets,
                SpellTargets::VisibleCreatureWithin { feet: 60 }
            );
            assert!(
                spell
                    .description
                    .contains("Failure pushes it 5 feet per spellcasting modifier")
            );
            assert!(spell.description.contains("Prone is not modeled"));
            let [
                SpellEffect::SavingThrow {
                    ability,
                    on_success,
                    on_failure,
                    half_damage_on_success,
                    ..
                },
            ] = spell.effects.as_slice()
            else {
                panic!("Flipendo should use one Strength saving throw")
            };
            assert_eq!(ability.as_str(), "core.ability.strength");
            assert!(*half_damage_on_success);
            assert!(matches!(
                on_success.as_slice(),
                [
                    SpellEffect::Damage { dice, damage_type, .. },
                    SpellEffect::Knockback { base_feet: 5, casting_modifier_multiplier: 0 }
                ] if dice == &[DiceGroup { count: 1, sides: 10 }]
                    && damage_type.as_str() == "ww.damage.bludgeoning"
            ));
            assert!(matches!(
                on_failure.as_slice(),
                [
                    SpellEffect::Damage { dice, damage_type, .. },
                    SpellEffect::Knockback { base_feet: 0, casting_modifier_multiplier: 5 }
                ] if dice == &[DiceGroup { count: 1, sides: 10 }]
                    && damage_type.as_str() == "ww.damage.bludgeoning"
            ));
            assert!(ruleset.catalog.magic_profiles.iter().all(|profile| {
                profile.spell_grants.iter().any(|grant| {
                    grant
                        .spells
                        .iter()
                        .any(|id| id.as_str() == "ww.spell.flipendo")
                })
            }));
        }
    }

    #[test]
    fn deprimo_matches_source_save_damage_and_upcasting_in_both_wands_packs() {
        let roots = [
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../rulesets/wands-wizards"),
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo/ruleset"),
        ];
        for root in roots {
            let ruleset = load_ruleset(&root).expect("W&W pack should load");
            let spell = ruleset
                .catalog
                .spells
                .iter()
                .find(|spell| spell.id.as_str() == "ww.spell.deprimo")
                .expect("W&W pack should include Deprimo");
            assert_eq!(spell.level, 3);
            assert_eq!(spell.school, "Charms");
            assert_eq!(
                spell.casting.targets,
                SpellTargets::VisibleCreatureWithin { feet: 120 }
            );
            assert!(
                spell
                    .description
                    .contains("Ritual casting, prone, and flat-surface collapse are not modeled")
            );
            let [
                SpellEffect::SavingThrow {
                    ability,
                    on_success,
                    on_failure,
                    half_damage_on_success,
                    upcast,
                },
            ] = spell.effects.as_slice()
            else {
                panic!("Deprimo should use one Strength saving throw")
            };
            assert_eq!(ability.as_str(), "core.ability.strength");
            assert!(*half_damage_on_success);
            for branch in [on_success, on_failure] {
                assert!(matches!(
                    branch.as_slice(),
                    [SpellEffect::Damage { dice, damage_type, .. }]
                        if dice == &[DiceGroup { count: 5, sides: 8 }]
                            && damage_type.as_str() == "ww.damage.bludgeoning"
                ));
            }
            assert_eq!(upcast.len(), 6);
            for (step, slot_level) in upcast.iter().zip(4..=9) {
                assert_eq!(step.slot_level, slot_level);
                assert!(matches!(
                    step.additional_effects.as_slice(),
                    [SpellEffect::Damage { dice, damage_type, .. }]
                        if dice == &[DiceGroup { count: 1, sides: 8 }]
                            && damage_type.as_str() == "ww.damage.bludgeoning"
                ));
            }
            assert!(ruleset.catalog.magic_profiles.iter().all(|profile| {
                profile.spell_grants.iter().any(|grant| {
                    grant
                        .spells
                        .iter()
                        .any(|id| id.as_str() == "ww.spell.deprimo")
                })
            }));
        }
    }

    #[test]
    fn validation_should_reject_a_missing_spell_save_ability() {
        let mut ruleset = load_ruleset(&ruleset_path("wands-wizards")).unwrap();
        let spell = ruleset
            .catalog
            .spells
            .iter_mut()
            .find(|spell| spell.id.as_str() == "ww.spell.diffindo")
            .expect("Diffindo should be in the W&W catalog");
        let [SpellEffect::SavingThrow { ability, .. }] = spell.effects.as_mut_slice() else {
            panic!("Diffindo should use a saving throw")
        };
        *ability = ContentId::new("missing.ability.dexterity").unwrap();

        assert!(
            validate_ruleset(&ruleset)
                .iter()
                .any(|diagnostic| { diagnostic.code == "ruleset.missing-spell-save-ability" })
        );
    }

    #[test]
    fn validation_should_reject_a_missing_condition_end_save_ability() {
        let mut ruleset = load_ruleset(&ruleset_path("wands-wizards")).unwrap();
        let spell = ruleset
            .catalog
            .spells
            .iter_mut()
            .find(|spell| spell.id.as_str() == "ww.spell.conjunctivia")
            .expect("Conjunctivia should be in the W&W catalog");
        let [SpellEffect::RangedSpellAttack { on_hit, .. }] = spell.effects.as_mut_slice() else {
            panic!("Conjunctivia should use a ranged spell attack")
        };
        let [_, SpellEffect::ApplyCondition { ends_on_save, .. }, ..] = on_hit.as_mut_slice()
        else {
            panic!("Conjunctivia should apply its save-ended condition")
        };
        *ends_on_save = Some(ContentId::new("missing.ability.constitution").unwrap());

        assert!(
            validate_ruleset(&ruleset)
                .iter()
                .any(|diagnostic| { diagnostic.code == "ruleset.missing-spell-save-ability" })
        );
    }

    #[test]
    fn both_wands_wizards_packs_keep_conjunctivia_rules_typed() {
        let roots = [
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../rulesets/wands-wizards"),
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo/ruleset"),
        ];
        let constitution = ContentId::new("core.ability.constitution").unwrap();
        let necrotic = ContentId::new("ww.damage.necrotic").unwrap();

        for root in roots {
            let ruleset = load_ruleset(&root).expect("W&W pack should load");
            let spell = ruleset
                .catalog
                .spells
                .iter()
                .find(|spell| spell.id.as_str() == "ww.spell.conjunctivia")
                .expect("Conjunctivia should be present");
            assert_eq!(
                spell.casting.targets,
                SpellTargets::OpponentWithin { feet: 90 }
            );
            let [
                SpellEffect::RangedSpellAttack {
                    on_hit,
                    on_hit_upcast,
                    ..
                },
            ] = spell.effects.as_slice()
            else {
                panic!("Conjunctivia should use a ranged spell attack")
            };
            assert!(matches!(
                on_hit.as_slice(),
                [
                    SpellEffect::Damage {
                        dice,
                        damage_type,
                        double_damage_to_magic_resistance: true,
                    },
                    SpellEffect::ApplyCondition {
                        rounds: 10,
                        ends_on_save: Some(ability),
                        ..
                    }
                ] if dice == &[DiceGroup { count: 4, sides: 8 }]
                    && damage_type == &necrotic
                    && ability == &constitution
            ));
            assert_eq!(on_hit_upcast.len(), 6);
            assert!(on_hit_upcast.iter().all(|step| {
                matches!(
                    step.additional_effects.as_slice(),
                    [SpellEffect::Damage {
                        dice,
                        damage_type,
                        double_damage_to_magic_resistance: true,
                    }] if dice == &[DiceGroup { count: 1, sides: 8 }]
                        && damage_type == &necrotic
                )
            }));
        }
    }

    #[test]
    fn both_wands_wizards_packs_keep_sagittario_arrows_typed() {
        let roots = [
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../rulesets/wands-wizards"),
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo/ruleset"),
        ];
        let piercing = ContentId::new("ww.damage.piercing").unwrap();

        for root in roots {
            let ruleset = load_ruleset(&root).expect("W&W pack should load");
            let spell = ruleset
                .catalog
                .spells
                .iter()
                .find(|spell| spell.id.as_str() == "ww.spell.sagittario")
                .expect("Sagittario should be present");
            assert_eq!(spell.level, 1);
            assert_eq!(spell.school, "Transfiguration");
            assert_eq!(
                spell.casting.targets,
                SpellTargets::OpponentWithin { feet: 150 }
            );
            assert!(
                spell
                    .description
                    .contains("all arrows at the one selected opponent")
            );
            let [
                SpellEffect::RangedSpellAttack {
                    on_hit,
                    additional_attacks_upcast,
                    ..
                },
            ] = spell.effects.as_slice()
            else {
                panic!("Sagittario should use a ranged spell attack")
            };
            assert!(matches!(
                on_hit.as_slice(),
                [SpellEffect::CastingAbilityDamage {
                    dice,
                    damage_type,
                    ability_modifier_multiplier: 1,
                    double_damage_to_magic_resistance: false,
                }] if dice == &[DiceGroup { count: 1, sides: 8 }]
                    && damage_type == &piercing
            ));
            assert_eq!(
                additional_attacks_upcast
                    .iter()
                    .map(|step| (step.slot_level, step.additional_attacks))
                    .collect::<Vec<_>>(),
                (2..=9)
                    .map(|slot_level| (slot_level, 1))
                    .collect::<Vec<_>>()
            );
        }
    }

    #[test]
    fn ruleset_validation_rejects_zero_additional_sagittario_attacks() {
        let mut ruleset = load_ruleset(&ruleset_path("wands-wizards")).unwrap();
        let spell = ruleset
            .catalog
            .spells
            .iter_mut()
            .find(|spell| spell.id.as_str() == "ww.spell.sagittario")
            .expect("Sagittario should be in the W&W catalog");
        let [
            SpellEffect::RangedSpellAttack {
                additional_attacks_upcast,
                ..
            },
        ] = spell.effects.as_mut_slice()
        else {
            panic!("Sagittario should use a ranged spell attack")
        };
        additional_attacks_upcast[0].additional_attacks = 0;

        assert!(
            validate_ruleset(&ruleset)
                .iter()
                .any(|diagnostic| diagnostic.code == "ruleset.invalid-spell-effect")
        );
    }

    #[test]
    fn validation_should_report_missing_conditions_and_zero_spell_ranges() {
        let mut ruleset = load_ruleset(&ruleset_path("wands-wizards")).unwrap();
        let spell = ruleset
            .catalog
            .spells
            .iter_mut()
            .find(|spell| spell.id.as_str() == "ww.spell.stupefy")
            .expect("Stupefy should be in the W&W catalog");
        spell.casting.targets = SpellTargets::OpponentWithin { feet: 0 };
        spell.effects = vec![SpellEffect::RangedSpellAttack {
            on_hit: vec![SpellEffect::ApplyCondition {
                condition: ContentId::new("missing.condition").unwrap(),
                rounds: 1,
                ends_on_save: None,
            }],
            on_hit_cantrip_scaling: Vec::new(),
            on_hit_upcast: Vec::new(),
            additional_attacks_upcast: Vec::new(),
        }];

        let diagnostics = validate_ruleset(&ruleset);

        assert!(
            diagnostics
                .iter()
                .any(|diagnostic| { diagnostic.code == "ruleset.invalid-spell-target-range" })
        );
        assert!(
            diagnostics
                .iter()
                .any(|diagnostic| { diagnostic.code == "ruleset.missing-spell-condition" })
        );
    }

    #[test]
    fn validation_should_report_derived_formula_cycles() {
        let mut ruleset = load_ruleset(&ruleset_path("dnd-5e-2014-srd")).unwrap();
        let first = ContentId::new("test.derived.first").unwrap();
        let second = ContentId::new("test.derived.second").unwrap();
        ruleset.catalog.derived = vec![
            DerivedDefinition {
                id: first.clone(),
                title: "First".to_owned(),
                formula: RuleFormula::Derived(second.clone()),
            },
            DerivedDefinition {
                id: second,
                title: "Second".to_owned(),
                formula: RuleFormula::Derived(first),
            },
        ];

        let diagnostics = validate_ruleset(&ruleset);
        assert!(
            diagnostics
                .iter()
                .any(|diagnostic| diagnostic.code == "ruleset.derived-cycle")
        );
    }
}

#[cfg(test)]
mod metamagic_metadata_tests {
    use std::path::Path;

    use storyforge_core::{ContentId, MetamagicPointCost, MetamagicTransformation};

    use super::{load_ruleset, validate_ruleset};

    #[test]
    fn both_wands_wizards_packs_declare_typed_costs_and_empowered_pairing() {
        let roots = [
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../rulesets/wands-wizards"),
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo/ruleset"),
        ];
        let expected = [
            ("ww.metamagic.careful-spell", MetamagicPointCost::Fixed(1)),
            ("ww.metamagic.distant-spell", MetamagicPointCost::Fixed(1)),
            ("ww.metamagic.empowered-spell", MetamagicPointCost::Fixed(1)),
            ("ww.metamagic.extended-spell", MetamagicPointCost::Fixed(1)),
            (
                "ww.metamagic.heightened-spell",
                MetamagicPointCost::Fixed(3),
            ),
            ("ww.metamagic.quickened-spell", MetamagicPointCost::Fixed(2)),
            ("ww.metamagic.subtle-spell", MetamagicPointCost::Fixed(1)),
            (
                "ww.metamagic.twinned-spell",
                MetamagicPointCost::SpellLevelMinimumOne,
            ),
        ];

        for root in roots {
            let ruleset = load_ruleset(&root).expect("W&W ruleset should load");
            for (id, expected_cost) in expected {
                let option = ruleset
                    .catalog
                    .options
                    .iter()
                    .find(|option| option.id.as_str() == id)
                    .expect("Metamagic option should exist");
                let rules = option
                    .metamagic
                    .as_ref()
                    .expect("Metamagic cost rules should be typed");
                assert_eq!(rules.cost, expected_cost, "{id}");
                if id == "ww.metamagic.empowered-spell" {
                    assert_eq!(rules.compatible_with.len(), 7);
                } else {
                    assert!(rules.compatible_with.is_empty(), "{id}");
                }
                if id == "ww.metamagic.extended-spell" {
                    assert_eq!(
                        rules.transformations,
                        [MetamagicTransformation::DoubleConditionDuration {
                            minimum_rounds: 10,
                            maximum_rounds: 14_400,
                        }]
                    );
                } else {
                    assert!(rules.transformations.is_empty(), "{id}");
                }
            }
        }
    }

    #[test]
    fn invalid_metamagic_costs_and_pairing_references_fail_validation() {
        let root =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo/ruleset");
        let mut ruleset = load_ruleset(&root).expect("Academy ruleset should load");
        let option = ruleset
            .catalog
            .options
            .iter_mut()
            .find(|option| option.id.as_str() == "ww.metamagic.empowered-spell")
            .expect("Empowered Spell should exist");
        let rules = option
            .metamagic
            .as_mut()
            .expect("Empowered Spell should define typed rules");
        rules.cost = MetamagicPointCost::Fixed(0);
        rules.transformations = vec![MetamagicTransformation::DoubleConditionDuration {
            minimum_rounds: 0,
            maximum_rounds: 0,
        }];
        rules
            .compatible_with
            .push(ContentId::new("ww.metamagic.missing").expect("test ID should be valid"));
        ruleset
            .catalog
            .options
            .iter_mut()
            .find(|option| option.id.as_str() == "ww.metamagic.careful-spell")
            .expect("Careful Spell should exist")
            .metamagic = None;

        let diagnostics = validate_ruleset(&ruleset);
        assert!(
            diagnostics
                .iter()
                .any(|diagnostic| diagnostic.code == "ruleset.missing-metamagic-rules")
        );
        assert!(
            diagnostics
                .iter()
                .any(|diagnostic| { diagnostic.code == "ruleset.invalid-metamagic-cost" })
        );
        assert!(
            diagnostics
                .iter()
                .any(|diagnostic| { diagnostic.code == "ruleset.invalid-metamagic-compatibility" })
        );
        assert!(
            diagnostics.iter().any(|diagnostic| {
                diagnostic.code == "ruleset.invalid-metamagic-transformation"
            })
        );
    }
}
