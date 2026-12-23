use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
};

use serde::Deserialize;
use storyforge_core::{
    Ability, AtomicEffect, BonusSpellSourceKind, CharacterChoiceKind, CharacterSheetDefinition,
    ClassMagicProfile, ClassMagicProgression, ConditionTag, ContentId, CreationCategoryDefinition,
    ExhaustionPenaltyEffect, ExhaustionRules, InventoryError, InventoryRules, LevelUpChoiceGrant,
    MetamagicPointCost, MetamagicTransformation, PreparedSpellCapacity, RollMode, RuleFormula,
    RulePredicate, RulesEdition, RulesetCapabilities, RulesetCatalog, SpellEffect,
    SpellReactionTrigger, SpellTargets,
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
        RuleFormula::HalfRoundedDown(child) => formula_uses_sorcery_points(child, class_id),
        RuleFormula::Minimum(left, right) | RuleFormula::Maximum(left, right) => {
            formula_uses_sorcery_points(left, class_id)
                || formula_uses_sorcery_points(right, class_id)
        }
        RuleFormula::Constant(_)
        | RuleFormula::AbilityModifier(_)
        | RuleFormula::ProficiencyBonus
        | RuleFormula::TotalLevel
        | RuleFormula::ClassLevel(_)
        | RuleFormula::ClassLevelTable(_, _)
        | RuleFormula::ClassHitPoints(_)
        | RuleFormula::ClassMagicProgression(_, _)
        | RuleFormula::Derived(_) => false,
    }
}

fn spell_effect_condition_ids(effects: &[SpellEffect], ids: &mut Vec<ContentId>) {
    for effect in effects {
        match effect {
            SpellEffect::ApplyCondition { condition, .. }
            | SpellEffect::ApplyTemporaryExhaustionCondition { condition, .. }
            | SpellEffect::HitPointBudgetAreaCondition { condition, .. }
            | SpellEffect::RemoveCondition { condition }
            | SpellEffect::InterruptHostileSpell { condition, .. } => {
                ids.push(condition.clone());
            }
            SpellEffect::ApplyConditionOnSaveFailureBy { effect, .. } => {
                spell_effect_condition_ids(std::slice::from_ref(effect.as_ref()), ids);
            }
            SpellEffect::RemoveOneCondition { conditions, .. } => {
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
            SpellEffect::Area { effects, .. } => spell_effect_condition_ids(effects, ids),
            SpellEffect::Damage { .. }
            | SpellEffect::CastingAbilityDamage { .. }
            | SpellEffect::Healing { .. }
            | SpellEffect::CastingAbilityHealing { .. }
            | SpellEffect::RestoreResource { .. }
            | SpellEffect::Knockback { .. }
            | SpellEffect::PullTogether { .. }
            | SpellEffect::DropHeldObject { .. }
            | SpellEffect::ProtectHeldObjectAgainstDisarm { .. }
            | SpellEffect::AddExhaustion { .. }
            | SpellEffect::DispelSpell { .. }
            | SpellEffect::DispelAllSpells
            | SpellEffect::DispelSpellsByConditionTag { .. }
            | SpellEffect::SceneFlag { .. }
            | SpellEffect::CreateCombatArea { .. }
            | SpellEffect::PointWandNorth
            | SpellEffect::PriorIncantato
            | SpellEffect::Stabilize => {}
        }
    }
}

fn spell_effect_condition_tags(effects: &[SpellEffect], tags: &mut BTreeSet<ConditionTag>) {
    for effect in effects {
        match effect {
            SpellEffect::DispelSpellsByConditionTag { tag } => {
                tags.insert(*tag);
            }
            SpellEffect::RangedSpellAttack {
                on_hit,
                on_hit_cantrip_scaling,
                on_hit_upcast,
                ..
            } => {
                spell_effect_condition_tags(on_hit, tags);
                for scale in on_hit_cantrip_scaling {
                    spell_effect_condition_tags(&scale.additional_effects, tags);
                }
                for step in on_hit_upcast {
                    spell_effect_condition_tags(&step.additional_effects, tags);
                }
            }
            SpellEffect::SavingThrow {
                on_success,
                on_failure,
                upcast,
                ..
            } => {
                spell_effect_condition_tags(on_success, tags);
                spell_effect_condition_tags(on_failure, tags);
                for step in upcast {
                    spell_effect_condition_tags(&step.additional_effects, tags);
                }
            }
            SpellEffect::Area { effects, .. } => spell_effect_condition_tags(effects, tags),
            SpellEffect::ApplyConditionOnSaveFailureBy { effect, .. } => {
                spell_effect_condition_tags(std::slice::from_ref(effect.as_ref()), tags);
            }
            _ => {}
        }
    }
}

fn spell_effect_automatic_success_feature_ids(effects: &[SpellEffect], ids: &mut Vec<ContentId>) {
    for effect in effects {
        match effect {
            SpellEffect::DispelSpell {
                automatic_success_feature: Some(feature),
                ..
            } => ids.push(feature.clone()),
            SpellEffect::RangedSpellAttack {
                on_hit,
                on_hit_cantrip_scaling,
                on_hit_upcast,
                ..
            } => {
                spell_effect_automatic_success_feature_ids(on_hit, ids);
                for scale in on_hit_cantrip_scaling {
                    spell_effect_automatic_success_feature_ids(&scale.additional_effects, ids);
                }
                for step in on_hit_upcast {
                    spell_effect_automatic_success_feature_ids(&step.additional_effects, ids);
                }
            }
            SpellEffect::SavingThrow {
                on_success,
                on_failure,
                upcast,
                ..
            } => {
                spell_effect_automatic_success_feature_ids(on_success, ids);
                spell_effect_automatic_success_feature_ids(on_failure, ids);
                for step in upcast {
                    spell_effect_automatic_success_feature_ids(&step.additional_effects, ids);
                }
            }
            SpellEffect::Area { effects, .. } => {
                spell_effect_automatic_success_feature_ids(effects, ids);
            }
            SpellEffect::ApplyConditionOnSaveFailureBy { effect, .. } => {
                spell_effect_automatic_success_feature_ids(
                    std::slice::from_ref(effect.as_ref()),
                    ids,
                );
            }
            SpellEffect::Damage { .. }
            | SpellEffect::CastingAbilityDamage { .. }
            | SpellEffect::Healing { .. }
            | SpellEffect::CastingAbilityHealing { .. }
            | SpellEffect::ApplyCondition { .. }
            | SpellEffect::ApplyTemporaryExhaustionCondition { .. }
            | SpellEffect::HitPointBudgetAreaCondition { .. }
            | SpellEffect::InterruptHostileSpell { .. }
            | SpellEffect::RemoveCondition { .. }
            | SpellEffect::RemoveOneCondition { .. }
            | SpellEffect::DispelSpell { .. }
            | SpellEffect::DispelAllSpells
            | SpellEffect::DispelSpellsByConditionTag { .. }
            | SpellEffect::Knockback { .. }
            | SpellEffect::PullTogether { .. }
            | SpellEffect::DropHeldObject { .. }
            | SpellEffect::ProtectHeldObjectAgainstDisarm { .. }
            | SpellEffect::AddExhaustion { .. }
            | SpellEffect::RestoreResource { .. }
            | SpellEffect::SceneFlag { .. }
            | SpellEffect::CreateCombatArea { .. }
            | SpellEffect::PointWandNorth
            | SpellEffect::PriorIncantato
            | SpellEffect::Stabilize => {}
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
            SpellEffect::Area { effects, .. } => spell_effect_ability_ids(effects, ids),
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
            SpellEffect::ApplyTemporaryExhaustionCondition { ends_on_save, .. } => {
                ids.push(ends_on_save.clone());
            }
            SpellEffect::ApplyConditionOnSaveFailureBy { effect, .. } => {
                spell_effect_ability_ids(std::slice::from_ref(effect.as_ref()), ids);
            }
            SpellEffect::Damage { .. }
            | SpellEffect::CastingAbilityDamage { .. }
            | SpellEffect::Healing { .. }
            | SpellEffect::CastingAbilityHealing { .. }
            | SpellEffect::HitPointBudgetAreaCondition { .. }
            | SpellEffect::RemoveCondition { .. }
            | SpellEffect::RemoveOneCondition { .. }
            | SpellEffect::InterruptHostileSpell { .. }
            | SpellEffect::DispelSpell { .. }
            | SpellEffect::DispelAllSpells
            | SpellEffect::DispelSpellsByConditionTag { .. }
            | SpellEffect::Knockback { .. }
            | SpellEffect::PullTogether { .. }
            | SpellEffect::DropHeldObject { .. }
            | SpellEffect::ProtectHeldObjectAgainstDisarm { .. }
            | SpellEffect::AddExhaustion { .. }
            | SpellEffect::RestoreResource { .. }
            | SpellEffect::SceneFlag { .. }
            | SpellEffect::CreateCombatArea { .. }
            | SpellEffect::PointWandNorth
            | SpellEffect::PriorIncantato
            | SpellEffect::Stabilize => {}
        }
    }
}

fn spell_effects_use_strength_contest(effects: &[SpellEffect]) -> bool {
    effects.iter().any(|effect| match effect {
        SpellEffect::Knockback {
            contest_strength_modifier: Some(_),
            ..
        } => true,
        SpellEffect::RangedSpellAttack { on_hit, .. } => spell_effects_use_strength_contest(on_hit),
        SpellEffect::SavingThrow {
            on_success,
            on_failure,
            upcast,
            ..
        } => {
            spell_effects_use_strength_contest(on_success)
                || spell_effects_use_strength_contest(on_failure)
                || upcast
                    .iter()
                    .any(|step| spell_effects_use_strength_contest(&step.additional_effects))
        }
        SpellEffect::Area { effects, .. } => spell_effects_use_strength_contest(effects),
        SpellEffect::ApplyConditionOnSaveFailureBy { effect, .. } => {
            spell_effects_use_strength_contest(std::slice::from_ref(effect.as_ref()))
        }
        _ => false,
    })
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
                if item
                    .weapon_profile
                    .as_ref()
                    .is_some_and(|weapon| weapon.light && weapon.normal_range_feet.is_none())
                {
                    rules.set_offhand_eligible(item.id.clone())?;
                }
                if item
                    .weapon_profile
                    .as_ref()
                    .is_some_and(|weapon| weapon.two_handed)
                {
                    rules.set_two_handed(item.id.clone())?;
                }
            }
        }
        rules.set_item_weights(self.catalog.inventory_weights_half_pounds.clone())?;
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
    crate::pack_path::check_pack(root)?;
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

    let catalog_path = crate::pack_path::relative_path(root, &manifest.files.catalog)?;
    let mut catalog: RulesetCatalog = load_ruleset_data(&catalog_path)?;
    catalog.runtime_capabilities = Some(manifest.capabilities.clone());
    let sheet_path = crate::pack_path::relative_path(root, &manifest.files.sheet)?;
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

fn valid_travel_check_modifiers(
    rules: &storyforge_core::TravelPaceRules,
    skills: &BTreeSet<&str>,
) -> bool {
    let mut seen = BTreeSet::new();
    rules.check_modifiers.iter().all(|modifier| {
        modifier.mode != RollMode::Normal
            && !modifier.skills.is_empty()
            && modifier.skills.iter().all(|skill| {
                skills.contains(skill.as_str())
                    && seen.insert((modifier.pace, modifier.ability, skill.as_str()))
            })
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
    if ruleset.catalog.aging_year_days == Some(0) {
        diagnostics.push(Diagnostic {
            severity: Severity::Error,
            code: "ruleset.invalid-aging-year",
            message: "a natural year must contain at least one day".into(),
            path: Some(ruleset.root.join("catalog.ron")),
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
    if ruleset
        .catalog
        .cover
        .as_ref()
        .is_some_and(|profile| !profile.is_valid())
    {
        diagnostics.push(Diagnostic {
            severity: Severity::Error,
            code: "ruleset.invalid-cover-profile",
            message: "cover bonuses must be between 1 and 10, with three-quarters cover greater than partial cover".to_owned(),
            path: Some(ruleset.root.join("catalog.ron")),
        });
    }
    if ruleset
        .catalog
        .exhaustion
        .as_ref()
        .is_some_and(|profile| !valid_exhaustion_profile(profile))
    {
        diagnostics.push(Diagnostic {
            severity: Severity::Error,
            code: "ruleset.invalid-exhaustion-profile",
            message: "exhaustion levels, recovery, and penalties must fit the configured profile."
                .to_owned(),
            path: Some(ruleset.root.join("catalog.ron")),
        });
    }
    if ruleset.catalog.exhaustion.is_none()
        && ruleset.catalog.features.iter().any(|feature| {
            feature
                .effects
                .iter()
                .any(|effect| matches!(effect, AtomicEffect::LunarRecovery { .. }))
        })
    {
        diagnostics.push(Diagnostic {
            severity: Severity::Error,
            code: "ruleset.missing-lunar-exhaustion-profile",
            message: "lunar recovery requires an exhaustion profile".to_owned(),
            path: Some(ruleset.root.join("catalog.ron")),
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
    if let Some(carrying) = &ruleset.catalog.carrying {
        if !ability_ids.contains(carrying.strength_ability.as_str())
            || carrying.pounds_per_strength == 0
            || carrying.push_drag_lift_multiplier == 0
        {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.invalid-carrying-rules",
                message: "carrying rules require a known ability and positive multipliers"
                    .to_owned(),
                path: Some(ruleset.root.join("catalog.ron")),
            });
        }
    } else if ruleset.catalog.features.iter().any(|feature| {
        feature
            .effects
            .iter()
            .any(|effect| matches!(effect, AtomicEffect::IncreaseCarryingSize(_)))
    }) {
        diagnostics.push(Diagnostic {
            severity: Severity::Error,
            code: "ruleset.missing-carrying-rules",
            message: "carrying size features require carrying rules".to_owned(),
            path: Some(ruleset.root.join("catalog.ron")),
        });
    }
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

    let tool_ids = ruleset
        .catalog
        .items
        .iter()
        .filter(|item| item.kind == storyforge_core::ItemKind::Tool)
        .map(|item| item.id.as_str())
        .collect::<BTreeSet<_>>();
    let skill_ids = unique_ids(
        ruleset.catalog.skills.iter().map(|skill| &skill.id),
        "skill",
        &mut diagnostics,
    );
    if let Some(pace) = &ruleset.catalog.travel_pace {
        if !skill_ids.contains(pace.perception_skill.as_str())
            || !(1..=100).contains(&pace.fast_time_percent)
            || !(100..=400).contains(&pace.slow_time_percent)
            || pace.fast_passive_penalty > 20
            || (pace.fast_passive_penalty == 0 && pace.check_modifiers.is_empty())
            || !valid_travel_check_modifiers(pace, &skill_ids)
        {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.invalid-travel-pace",
                message: "travel pace requires known skills, valid time percentages, and a passive penalty or unique skill modifiers".into(),
                path: Some(ruleset.root.join("catalog.ron")),
            });
        }
    } else if ruleset.catalog.features.iter().any(|feature| {
        feature
            .effects
            .iter()
            .any(|effect| matches!(effect, AtomicEffect::IgnoreFastTravelPassivePenalty))
    }) {
        diagnostics.push(Diagnostic {
            severity: Severity::Error,
            code: "ruleset.missing-travel-pace",
            message: "fast-travel features require travel pace rules".into(),
            path: Some(ruleset.root.join("catalog.ron")),
        });
    }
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
    let metamagic_option_ids = ruleset
        .catalog
        .options
        .iter()
        .filter(|option| option.metamagic.is_some())
        .map(|option| option.id.as_str())
        .collect::<BTreeSet<_>>();
    validate_metamagic_option_metadata(&ruleset.catalog, &mut diagnostics);
    let item_ids = unique_ids(
        ruleset.catalog.items.iter().map(|item| &item.id),
        "inventory item",
        &mut diagnostics,
    );
    if !ruleset.catalog.inventory_weights_half_pounds.is_empty() {
        let weights = &ruleset.catalog.inventory_weights_half_pounds;
        let missing = ruleset
            .catalog
            .items
            .iter()
            .any(|item| item.inventory.is_some() && !weights.contains_key(&item.id));
        let unknown = weights.keys().any(|id| {
            !ruleset
                .catalog
                .items
                .iter()
                .any(|item| item.id == *id && item.inventory.is_some())
        });
        if ruleset.catalog.carrying.is_none() || missing || unknown {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.invalid-inventory-weights",
                message: "inventory weights require carrying rules and one weight for every inventory item".to_owned(),
                path: Some(ruleset.root.join("catalog.ron")),
            });
        }
    }
    let mut inventory_rules =
        InventoryRules::with_attunement_limit(ruleset.manifest.capabilities.attunement_limit)
            .unwrap_or_default();
    for item in &ruleset.catalog.items {
        if let Some(requirement) = &item.armor_strength_requirement
            && (item.armor_proficiency.is_none()
                || item.inventory.as_ref().is_none_or(|profile| {
                    profile.stack_limit.is_some()
                        || profile.equipment_slot != Some(storyforge_core::EquipmentSlot::Robe)
                })
                || requirement.minimum_score <= 0
                || requirement.speed_penalty_feet == 0
                || !ruleset.catalog.abilities.iter().any(|ability| {
                    ability.id == requirement.ability
                        && (ability.minimum..=ability.maximum).contains(&requirement.minimum_score)
                }))
        {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.invalid-armor-strength-requirement",
                message: format!("item `{}` needs armor proficiency, a valid ability score, and a positive speed penalty", item.id),
                path: None,
            });
        }
        if let Some(skill) = &item.equipped_skill_disadvantage
            && (item
                .inventory
                .as_ref()
                .is_none_or(|profile| profile.equipment_slot.is_none())
                || !ruleset
                    .catalog
                    .skills
                    .iter()
                    .any(|definition| definition.id == *skill))
        {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.invalid-equipped-skill-disadvantage",
                message: format!("item `{}` needs an equipment slot and a known skill for its check disadvantage", item.id),
                path: None,
            });
        }
        if item.armor_proficiency.is_some()
            && !item.inventory.as_ref().is_some_and(|profile| {
                profile.stack_limit.is_none()
                    && matches!(
                        profile.equipment_slot,
                        Some(
                            storyforge_core::EquipmentSlot::Robe
                                | storyforge_core::EquipmentSlot::Shield
                        )
                    )
            })
        {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.invalid-armor-proficiency-profile",
                message: format!(
                    "item `{}` needs a unique armor or shield slot for an armor proficiency",
                    item.id
                ),
                path: None,
            });
        }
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
                    "item `{}` requires a unique consumable profile and valid use effects",
                    item.id
                ),
                path: None,
            });
        }
        let occupies_weapon_slot = item.inventory.as_ref().is_some_and(|profile| {
            profile.stack_limit.is_none()
                && profile.equipment_slot == Some(storyforge_core::EquipmentSlot::Weapon)
        });
        if occupies_weapon_slot != item.weapon_profile.is_some()
            || item.weapon_profile.as_ref().is_some_and(|profile| {
                profile.reach_feet == 0
                    || (profile.light && profile.two_handed)
                    || profile
                        .normal_range_feet
                        .is_some_and(|range| range == 0 || range > profile.reach_feet)
                    || profile.damage_dice.is_empty()
                    || profile
                        .damage_dice
                        .iter()
                        .any(|die| die.count == 0 || die.sides == 0)
            })
        {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.invalid-item-weapon-profile",
                message: format!(
                    "item `{}` must pair a valid weapon profile with a unique Weapon-slot inventory profile",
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
        if item.use_effects.values().any(|effect| {
            effect.timed_condition.as_ref().is_some_and(|timed| {
                ruleset.catalog.conditions.iter().any(|condition| {
                    condition.id == timed.condition
                        && condition
                            .tags
                            .contains(&storyforge_core::ConditionTag::UntilDispelled)
                })
            })
        }) {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.nonfinite-item-condition",
                message: format!(
                    "item `{}` requires a condition with a finite duration",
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
                &skill_ids,
                &tool_ids,
                &mut diagnostics,
            );
            validate_predicates(
                &profile.attunement_requirements,
                &ability_ids,
                &option_ids,
                &feature_ids,
                &skill_ids,
                &tool_ids,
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
    validate_magic_item_identifications(&ruleset.catalog, &mut diagnostics);
    let condition_tags = ruleset
        .catalog
        .conditions
        .iter()
        .flat_map(|condition| condition.tags.iter().copied())
        .collect::<BTreeSet<_>>();
    for option in &ruleset.catalog.options {
        for effect in &option.effects {
            if let AtomicEffect::GrantAtWillSpellCast {
                spell,
                requires_action,
                exchange_on_long_rest,
                ..
            } = effect
            {
                let definition = ruleset
                    .catalog
                    .spells
                    .iter()
                    .find(|entry| &entry.id == spell);
                let spell_choice = ruleset.catalog.creation_categories.iter().any(|category| {
                    category.id == option.category && category.kind == CharacterChoiceKind::Spell
                });
                if !spell_choice
                    || &option.id != spell
                    || (*exchange_on_long_rest
                        && (option.effects.len() != 1
                            || !option.features.is_empty()
                            || !option.values.is_empty()))
                    || !definition.is_some_and(|entry| {
                        entry.level > 0
                            && (!requires_action
                                || (entry.casting.time
                                    == storyforge_core::SpellCastingTime::Action
                                    && entry.casting.reaction_trigger.is_none()))
                    })
                {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-at-will-spell",
                        message: format!(
                            "option `{}` must identify an eligible leveled spell choice",
                            option.id
                        ),
                        path: None,
                    });
                }
            }
            let AtomicEffect::GrantFreeSpellCast {
                resource,
                cast_level,
                always_prepared,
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
                    spell.level > 0
                        && *cast_level >= spell.level
                        && *cast_level <= 9
                        && (!always_prepared || *cast_level == spell.level)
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
    for item in &ruleset.catalog.items {
        if item.use_effects.values().any(|effect| {
            effect
                .removes_magical_condition
                .as_ref()
                .is_some_and(|condition| !condition_ids.contains(condition.as_str()))
                || effect
                    .timed_condition
                    .as_ref()
                    .is_some_and(|timed| !condition_ids.contains(timed.condition.as_str()))
        }) {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.unknown-item-condition",
                message: format!("item `{}` refers to an unknown condition", item.id),
                path: None,
            });
        }
    }
    let rest_recovery_resource_ids = ruleset
        .catalog
        .resources
        .iter()
        .filter(|resource| {
            matches!(
                resource.recovery.as_deref(),
                Some("long-rest" | "short-or-long-rest")
            )
        })
        .map(|resource| resource.id.as_str())
        .collect::<BTreeSet<_>>();
    for condition in &ruleset.catalog.conditions {
        let mut tags = BTreeSet::new();
        let mut saving_throw_advantage_tags = BTreeSet::new();
        let invalid_save_ability = [&condition.auto_fail_saves, &condition.disadvantage_on_saves]
            .into_iter()
            .any(|abilities| {
                let mut seen = BTreeSet::new();
                abilities.iter().any(|ability| {
                    !ability_ids.contains(ability.as_str()) || !seen.insert(ability.as_str())
                })
            })
            || condition
                .saving_throw_modifiers
                .keys()
                .any(|ability| !ability_ids.contains(ability.as_str()))
            || condition
                .action_escape_ability
                .as_ref()
                .is_some_and(|ability| !ability_ids.contains(ability.as_str()));
        let invalid_save_damage_adjustment = condition
            .saving_throw_damage_adjustment
            .as_ref()
            .is_some_and(|adjustment| {
                let mut seen = BTreeSet::new();
                adjustment.abilities.is_empty()
                    || adjustment.abilities.iter().any(|ability| {
                        !ability_ids.contains(ability.as_str()) || !seen.insert(ability.as_str())
                    })
            });
        let duplicate_tag = condition.tags.iter().any(|tag| !tags.insert(*tag));
        let saving_throw_penalty_dice = condition
            .tags
            .iter()
            .filter_map(|tag| match tag {
                storyforge_core::ConditionTag::SavingThrowPenaltyDie { sides } => Some(*sides),
                _ => None,
            })
            .collect::<Vec<_>>();
        let invalid_saving_throw_penalty = saving_throw_penalty_dice.len() > 1
            || saving_throw_penalty_dice
                .iter()
                .any(|sides| !(2..=100).contains(sides));
        let delay_thresholds = condition
            .tags
            .iter()
            .filter_map(|tag| match tag {
                storyforge_core::ConditionTag::DelayActionSpell { minimum_roll } => {
                    Some(*minimum_roll)
                }
                _ => None,
            })
            .collect::<Vec<_>>();
        let invalid_spell_delay = delay_thresholds.len() > 1
            || delay_thresholds
                .iter()
                .any(|minimum| !(1..=20).contains(minimum));
        let light_profiles = condition
            .tags
            .iter()
            .filter_map(|tag| match tag {
                storyforge_core::ConditionTag::EmitsLight {
                    bright_cone_feet,
                    dim_extension_feet,
                } => Some((*bright_cone_feet, *dim_extension_feet)),
                _ => None,
            })
            .collect::<Vec<_>>();
        let invalid_light_profile = light_profiles.len() > 1
            || light_profiles
                .iter()
                .any(|(bright, dim)| *bright == 0 || *dim == 0);
        let invalid_grapple_contest = condition
            .tags
            .contains(&storyforge_core::ConditionTag::GrappleContest)
            && (!condition
                .tags
                .contains(&storyforge_core::ConditionTag::Grappled)
                || !condition
                    .tags
                    .contains(&storyforge_core::ConditionTag::ActionRemovable)
                || !condition
                    .tags
                    .contains(&storyforge_core::ConditionTag::UntilDispelled)
                || condition.action_escape_ability.is_none()
                || condition.movement_restriction
                    != Some(storyforge_core::MovementRestriction::Stopped));
        let invalid_grapple_pin = condition
            .tags
            .contains(&storyforge_core::ConditionTag::GrapplePin)
            && (!condition
                .tags
                .contains(&storyforge_core::ConditionTag::UntilDispelled)
                || condition.movement_restriction
                    != Some(storyforge_core::MovementRestriction::Stopped)
                || condition.attack_rolls_against != Some(RollMode::Advantage)
                || condition.attack_rolls_by != Some(RollMode::Disadvantage)
                || condition.action_escape_ability.is_some());
        let invalid_saving_throw_advantage_tag =
            condition.saving_throw_advantage_against.iter().any(|tag| {
                !saving_throw_advantage_tags.insert(*tag)
                    || !ruleset
                        .catalog
                        .conditions
                        .iter()
                        .any(|candidate| candidate.tags.contains(tag))
            });
        let invalid_sustained_action = condition.sustained_action.as_ref().is_some_and(|action| {
            action.title.trim().is_empty()
                || !ability_ids.contains(action.save_ability.as_str())
                || !ability_ids.contains(action.escape_ability.as_str())
                || action.dice.count == 0
                || action.dice.sides == 0
                || action.extra_die_per_level == Some(0)
                || i32::from(action.dice.count) * i32::from(action.dice.sides)
                    + 9 * i32::from(action.extra_die_per_level.unwrap_or(0))
                    > i32::from(i16::MAX)
        });
        let invalid_movement_trigger = condition.movement_trigger.as_ref().is_some_and(|trigger| {
            let damage_dice = &trigger.damage_on_failure.dice;
            !ability_ids.contains(trigger.ability.as_str())
                || !condition_ids.contains(trigger.condition_on_failure.as_str())
                || trigger.condition_rounds == 0
                || damage_dice.is_empty()
                || damage_dice
                    .iter()
                    .any(|dice| dice.count == 0 || dice.sides == 0)
                || damage_dice
                    .iter()
                    .try_fold(0_i32, |total, dice| {
                        total.checked_add(i32::from(dice.count) * i32::from(dice.sides))
                    })
                    .is_none_or(|total| total > i32::from(i16::MAX))
        });
        let invalid_stabilization_check =
            condition.stabilization_check.as_ref().is_some_and(|check| {
                let ability_id = match check.ability {
                    storyforge_core::Ability::Strength => "core.ability.strength",
                    storyforge_core::Ability::Dexterity => "core.ability.dexterity",
                    storyforge_core::Ability::Constitution => "core.ability.constitution",
                    storyforge_core::Ability::Intelligence => "core.ability.intelligence",
                    storyforge_core::Ability::Wisdom => "core.ability.wisdom",
                    storyforge_core::Ability::Charisma => "core.ability.charisma",
                };
                !ability_ids.contains(ability_id)
                    || !skill_ids.contains(check.skill.as_str())
                    || !ruleset.catalog.skills.iter().any(|skill| {
                        skill.id == check.skill && skill.ability.as_str() == ability_id
                    })
                    || !(1..=30).contains(&check.dc)
                    || check.hit_points_on_success == 0
            });
        if condition.title.trim().is_empty()
            || condition.description.trim().is_empty()
            || condition.movement_restriction
                == Some(storyforge_core::MovementRestriction::ReducedBy(0))
            || condition.attack_rolls_against == Some(RollMode::Normal)
            || invalid_save_ability
            || invalid_save_damage_adjustment
            || duplicate_tag
            || invalid_saving_throw_penalty
            || invalid_spell_delay
            || invalid_light_profile
            || invalid_grapple_contest
            || invalid_grapple_pin
            || invalid_saving_throw_advantage_tag
            || invalid_sustained_action
            || invalid_movement_trigger
            || invalid_stabilization_check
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
    let mut condition_ability_floors = BTreeSet::new();
    for floor in &ruleset.catalog.condition_ability_score_floors {
        if !condition_ids.contains(floor.condition.as_str())
            || !ability_ids.contains(floor.ability.as_str())
            || !(3..=30).contains(&floor.minimum)
            || !condition_ability_floors.insert((floor.condition.as_str(), floor.ability.as_str()))
        {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.invalid-condition-ability-floor",
                message: format!(
                    "condition ability floor for `{}` and `{}` is unknown, repeated, or outside 3–30",
                    floor.condition, floor.ability
                ),
                path: None,
            });
        }
    }
    let mut condition_skill_advantages = BTreeSet::new();
    for advantage in &ruleset.catalog.condition_skill_check_advantages {
        if !condition_ids.contains(advantage.condition.as_str())
            || !skill_ids.contains(advantage.skill.as_str())
            || !condition_skill_advantages.insert((
                advantage.condition.as_str(),
                advantage.ability,
                advantage.skill.as_str(),
            ))
        {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.invalid-condition-skill-advantage",
                message: format!(
                    "condition skill advantage for `{}` and `{}` is unknown or repeated",
                    advantage.condition, advantage.skill
                ),
                path: None,
            });
        }
    }
    let mut condition_skill_disadvantages = BTreeSet::new();
    for rule in &ruleset.catalog.condition_skill_check_disadvantages {
        if !condition_ids.contains(rule.condition.as_str())
            || !skill_ids.contains(rule.skill.as_str())
            || !condition_skill_disadvantages.insert((
                rule.condition.as_str(),
                rule.ability,
                rule.skill.as_str(),
            ))
        {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.invalid-condition-skill-disadvantage",
                message: format!(
                    "condition skill disadvantage for `{}` and `{}` is unknown or repeated",
                    rule.condition, rule.skill
                ),
                path: None,
            });
        }
    }
    let mut condition_check_disadvantages = BTreeSet::new();
    for rule in &ruleset.catalog.condition_ability_check_disadvantages {
        if !condition_ids.contains(rule.condition.as_str())
            || !condition_check_disadvantages.insert((rule.condition.as_str(), rule.ability))
        {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.invalid-condition-check-disadvantage",
                message: format!(
                    "condition check disadvantage for `{}` and `{:?}` is unknown or repeated",
                    rule.condition, rule.ability
                ),
                path: None,
            });
        }
    }
    let mut condition_save_advantages = BTreeSet::new();
    for rule in &ruleset.catalog.condition_saving_throw_advantage_excepts {
        if !condition_ids.contains(rule.condition.as_str())
            || rule.condition_tag == rule.excluded_tag
            || !condition_save_advantages.insert((
                rule.condition.as_str(),
                rule.condition_tag,
                rule.excluded_tag,
            ))
        {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.invalid-condition-save-advantage",
                message: format!(
                    "condition saving throw advantage for `{}` has an unknown condition, identical tags, or a repeated rule",
                    rule.condition
                ),
                path: None,
            });
        }
    }
    let mut condition_damage_resistances = BTreeSet::new();
    for resistance in &ruleset.catalog.condition_damage_resistances {
        if !condition_ids.contains(resistance.condition.as_str()) {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.missing-condition-damage-resistance-condition",
                message: format!(
                    "damage resistance references undefined condition `{}`",
                    resistance.condition
                ),
                path: None,
            });
        }
        if !condition_damage_resistances.insert((
            resistance.condition.as_str(),
            resistance.damage_type.as_str(),
        )) {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.duplicate-condition-damage-resistance",
                message: format!(
                    "condition `{}` repeats resistance to damage type `{}`",
                    resistance.condition, resistance.damage_type
                ),
                path: None,
            });
        }
    }
    let mut condition_damage_immunities = BTreeSet::new();
    for immunity in &ruleset.catalog.condition_damage_immunities {
        if !condition_ids.contains(immunity.condition.as_str()) {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.missing-condition-damage-immunity-condition",
                message: format!(
                    "damage immunity references undefined condition `{}`",
                    immunity.condition
                ),
                path: None,
            });
        }
        if !condition_damage_immunities
            .insert((immunity.condition.as_str(), immunity.damage_type.as_str()))
        {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.duplicate-condition-damage-immunity",
                message: format!(
                    "condition `{}` repeats immunity to damage type `{}`",
                    immunity.condition, immunity.damage_type
                ),
                path: None,
            });
        }
    }
    let mut condition_damage_vulnerabilities = BTreeSet::new();
    for vulnerability in &ruleset.catalog.condition_damage_vulnerabilities {
        if !condition_ids.contains(vulnerability.condition.as_str()) {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.missing-condition-damage-vulnerability-condition",
                message: format!(
                    "damage vulnerability references undefined condition `{}`",
                    vulnerability.condition
                ),
                path: None,
            });
        }
        if !condition_damage_vulnerabilities.insert((
            vulnerability.condition.as_str(),
            vulnerability.damage_type.as_str(),
        )) {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.duplicate-condition-damage-vulnerability",
                message: format!(
                    "condition `{}` repeats vulnerability to damage type `{}`",
                    vulnerability.condition, vulnerability.damage_type
                ),
                path: None,
            });
        }
    }
    for spell in &ruleset.catalog.spells {
        if spell_effects_use_strength_contest(&spell.effects)
            && !ruleset.catalog.skills.iter().any(|skill| {
                skill.title.eq_ignore_ascii_case("Athletics")
                    && skill.ability.as_str() == "core.ability.strength"
                    && ability_ids.contains(skill.ability.as_str())
            })
        {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.knockback-contest-requires-athletics",
                message: format!(
                    "spell `{}` has a Strength contest but the ruleset does not define Strength (Athletics)",
                    spell.id
                ),
                path: None,
            });
        }
        if matches!(
            spell.casting.reaction_trigger,
            Some(SpellReactionTrigger::WhenHitByAttack)
        ) && (spell.casting.targets != SpellTargets::SelfOnly
            || !spell
                .effects
                .iter()
                .any(|effect| matches!(effect, SpellEffect::ApplyCondition { .. })))
        {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.invalid-spell-reaction",
                message: format!(
                    "reaction spell `{}` must target the caster and apply a condition",
                    spell.id
                ),
                path: None,
            });
        }
        if (spell.casting.concentration || spell.casting.dedication)
            && !ability_ids.contains("core.ability.constitution")
        {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.missing-concentration-ability",
                message: format!(
                    "spell `{}` requires a configured Constitution ability for concentration or dedication saves",
                    spell.id
                ),
                path: None,
            });
        }
        if let Some(required_through) = spell.casting.concentration_required_through_slot_level
            && (!spell.casting.concentration
                || spell.level == 0
                || required_through < spell.level
                || required_through > 8)
        {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.invalid-concentration-slot-level",
                message: format!(
                    "spell `{}` must require concentration and set its highest concentration slot from its level through 8th",
                    spell.id
                ),
                path: None,
            });
        }
        let invalid_effect = !spell.has_valid_effects();
        if invalid_effect {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.invalid-spell-effect",
                message: format!("spell `{}` contains an invalid typed effect", spell.id),
                path: None,
            });
        }
        if spell.casting.cantrip_slot_upcast && spell.level != 0 {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.invalid-spell-upcast",
                message: format!(
                    "spell `{}` enables cantrip slot upcasting but is not a cantrip",
                    spell.id
                ),
                path: None,
            });
        }
        if matches!(
            spell.casting.targets,
            SpellTargets::VisibleLivingWithin { feet: 0 }
                | SpellTargets::VisibleBeingWithin { feet: 0 }
                | SpellTargets::VisibleCreatureWithin { feet: 0 }
                | SpellTargets::VisibleCreatureExceptUndeadWithin { feet: 0 }
                | SpellTargets::VisibleHumanoidWithin { feet: 0 }
                | SpellTargets::VisibleCreatureWithinRangeBySlot { base_feet: 0, .. }
                | SpellTargets::VisibleCreatureWearingShoesWithin { feet: 0 }
                | SpellTargets::VisibleCreatureWithinSizeBySlot { feet: 0, .. }
                | SpellTargets::PointWithin { feet: 0 }
                | SpellTargets::OpponentWithin { feet: 0 }
                | SpellTargets::VisibleGroundedOpponentAtMostSizeWithin { feet: 0, .. }
                | SpellTargets::BeingOrBeastWithin { feet: 0, .. }
        ) {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.invalid-spell-target-range",
                message: format!("spell `{}` must have a positive target range", spell.id),
                path: None,
            });
        }
        if matches!(spell.casting.targets, SpellTargets::PointWithin { .. })
            && !spell.effects.iter().any(|effect| {
                matches!(
                    effect,
                    SpellEffect::Area { .. } | SpellEffect::CreateCombatArea { .. }
                )
            })
        {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.invalid-spell-point-target",
                message: format!(
                    "spell `{}` requires an area effect for point targeting",
                    spell.id
                ),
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
        if !spell.casting.targets.has_valid_size_upcast(spell.level) {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.invalid-spell-target-upcast",
                message: format!(
                    "spell `{}` has an invalid slot-based target-size rule",
                    spell.id
                ),
                path: None,
            });
        }
        if !spell.casting.targets.has_valid_range_upcast(spell.level) {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.invalid-spell-target-upcast",
                message: format!(
                    "spell `{}` has an invalid slot-based target-range rule",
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
        let mut referenced_condition_tags = BTreeSet::new();
        spell_effect_condition_tags(&spell.effects, &mut referenced_condition_tags);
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
            spell_effect_condition_tags(effects, &mut referenced_condition_tags);
        }
        for tag in referenced_condition_tags {
            if !condition_tags.contains(&tag) {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "ruleset.missing-spell-condition-tag",
                    message: format!(
                        "spell `{}` references condition tag `{tag:?}` with no matching condition",
                        spell.id
                    ),
                    path: None,
                });
            }
        }
        let mut referenced_features = Vec::new();
        spell_effect_automatic_success_feature_ids(&spell.effects, &mut referenced_features);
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
            spell_effect_automatic_success_feature_ids(effects, &mut referenced_features);
        }
        for feature in referenced_features {
            if !feature_ids.contains(feature.as_str()) {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "ruleset.missing-spell-effect-feature",
                    message: format!(
                        "spell `{}` references missing automatic-success feature `{feature}`",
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
        validate_short_rest_slot_recovery(
            profile,
            &ruleset.catalog,
            ruleset.manifest.capabilities.maximum_level,
            &mut diagnostics,
        );
        if let Some(level) = profile.short_rest_prepared_exchange_minimum_level
            && (level == 0
                || level > ruleset.manifest.capabilities.maximum_level
                || !matches!(
                    profile.preparation,
                    storyforge_core::SpellPreparation::Prepared { .. }
                )
                || !profile
                    .class_progression
                    .iter()
                    .any(|row| row.class_level == level))
        {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.invalid-short-rest-spell-exchange",
                message: format!(
                    "magic profile for `{}` has an invalid short-rest spell exchange level",
                    profile.class_id
                ),
                path: None,
            });
        }
        if let Some(capacity) = &profile.preparation_capacity {
            let valid = matches!(
                profile.preparation,
                storyforge_core::SpellPreparation::Prepared { .. }
            );
            if !valid {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "ruleset.invalid-preparation-capacity",
                    message: format!(
                        "magic profile for `{}` configures capacity without preparing spells",
                        profile.class_id
                    ),
                    path: None,
                });
            }
            match capacity {
                PreparedSpellCapacity::Formula(formula) => {
                    validate_formula(
                        formula,
                        &ability_ids,
                        &class_ids,
                        &magic_profile_class_ids,
                        &derived_ids,
                        &mut diagnostics,
                    );
                    if matches!(formula, RuleFormula::Constant(value) if !(1..=255).contains(value))
                    {
                        diagnostics.push(Diagnostic {
                            severity: Severity::Error,
                            code: "ruleset.invalid-preparation-capacity",
                            message: format!("magic profile for `{}` has a nonpositive or excessive preparation capacity", profile.class_id),
                            path: None,
                        });
                    }
                }
                PreparedSpellCapacity::ClassLevelTable(table) => {
                    if table.len() != usize::from(ruleset.manifest.capabilities.maximum_level)
                        || table.contains(&0)
                    {
                        diagnostics.push(Diagnostic {
                            severity: Severity::Error,
                            code: "ruleset.invalid-preparation-capacity",
                            message: format!("magic profile for `{}` must define a positive preparation capacity for every class level", profile.class_id),
                            path: None,
                        });
                    }
                }
            }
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
        if let Some(resistant) = &profile.resistant_spell {
            if resistant.minimum_class_level == 0
                || !profile.class_progression.iter().any(|row| {
                    row.class_level == resistant.minimum_class_level && row.sorcery_points > 0
                })
            {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "ruleset.invalid-resistant-spell-unlock",
                    message: format!(
                        "Resistant Spell for `{}` must unlock at a class level with Sorcery Points",
                        profile.class_id
                    ),
                    path: None,
                });
            }
            if resistant.sorcery_points_per_level == 0 {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "ruleset.invalid-resistant-spell-cost",
                    message: format!(
                        "Resistant Spell for `{}` must define a positive per-level cost",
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
                    code: "ruleset.resistant-spell-resource-count",
                    message: format!(
                        "Resistant Spell for `{}` requires exactly one Sorcery Point resource; found {sorcery_resources}",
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
            &skill_ids,
            &tool_ids,
            &mut diagnostics,
        );
        validate_predicates(
            &class.multiclass_prerequisites,
            &ability_ids,
            &option_ids,
            &feature_ids,
            &skill_ids,
            &tool_ids,
            &mut diagnostics,
        );
    }

    unique_ids(
        ruleset
            .catalog
            .multiclass_entries
            .iter()
            .map(|entry| &entry.class_id),
        "multiclass entry",
        &mut diagnostics,
    );
    for entry in &ruleset.catalog.multiclass_entries {
        if !class_ids.contains(entry.class_id.as_str()) {
            missing_reference("multiclass entry class", &entry.class_id, &mut diagnostics);
        }
        if !ruleset.catalog.magic_profiles.iter().any(|profile| {
            profile.class_id == entry.class_id && profile.progression_at(1).is_some()
        }) {
            missing_reference(
                "multiclass entry progression",
                &entry.class_id,
                &mut diagnostics,
            );
        }
        validate_effects(
            &entry.effects,
            &ability_ids,
            &category_ids,
            &metamagic_option_ids,
            &feature_ids,
            &resource_ids,
            &rest_recovery_resource_ids,
            &skill_ids,
            &spell_ids,
            &item_ids,
            &ruleset.catalog.conditions,
            &condition_ids,
            &derived_ids,
            &class_ids,
            &magic_profile_class_ids,
            &condition_tags,
            false,
            &mut diagnostics,
        );
    }

    for category in &ruleset.catalog.creation_categories {
        if category.creation_minimum.is_some_and(|minimum| {
            minimum < category.minimum
                || minimum > category.maximum
                || !ruleset.catalog.creation_steps.iter().any(|step| {
                    matches!(&step.kind, storyforge_core::CreationStepKind::Category(id) if id == &category.id)
                })
        }) {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.invalid-creation-minimum",
                message: format!("category `{}` has an invalid creation minimum", category.id),
                path: None,
            });
        }
        validate_predicates(
            &category.prerequisites,
            &ability_ids,
            &option_ids,
            &feature_ids,
            &skill_ids,
            &tool_ids,
            &mut diagnostics,
        );
        if category.deferred_feature_choice
            && (category.deferred_recipe_choice
                || !matches!(
                    category.kind,
                    CharacterChoiceKind::Custom | CharacterChoiceKind::Spell
                )
                || category.minimum != 0
                || category.maximum == 0
                || !ruleset.catalog.magic_profiles.iter().any(|profile| {
                    profile.class_progression.iter().any(|row| {
                        row.feature_choices.iter().any(|grant| {
                            grant.category == category.id
                                && grant.minimum == category.maximum
                                && grant.maximum == category.maximum
                                && match category.kind {
                                    CharacterChoiceKind::Custom => grant.spell_level.is_none(),
                                    CharacterChoiceKind::Spell => grant.spell_level.is_some(),
                                    _ => false,
                                }
                        })
                    })
                }))
        {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.invalid-deferred-feature-choice",
                message: format!(
                    "category `{}` must be granted as a complete class-feature choice",
                    category.id
                ),
                path: None,
            });
        }
        if category.deferred_recipe_choice
            && (category.kind != storyforge_core::CharacterChoiceKind::Custom
                || category.minimum == 0
                || category.minimum != category.maximum
                || category.options.iter().any(|id| {
                    !ruleset.catalog.options.iter().any(|option| {
                        &option.id == id
                            && option.category == category.id
                            && option.features.is_empty()
                            && option.values.is_empty()
                            && matches!(
                                option.effects.as_slice(),
                                [storyforge_core::AtomicEffect::LearnRecipe(_)]
                            )
                    })
                }))
        {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.invalid-deferred-recipe-choice",
                message: format!("category `{}` must contain only recipe grants with a fixed positive choice count", category.id),
                path: None,
            });
        }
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
            &skill_ids,
            &tool_ids,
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
            &skill_ids,
            &tool_ids,
            &mut diagnostics,
        );
        validate_effects(
            &option.effects,
            &ability_ids,
            &category_ids,
            &metamagic_option_ids,
            &feature_ids,
            &resource_ids,
            &rest_recovery_resource_ids,
            &skill_ids,
            &spell_ids,
            &item_ids,
            &ruleset.catalog.conditions,
            &condition_ids,
            &derived_ids,
            &class_ids,
            &magic_profile_class_ids,
            &condition_tags,
            false,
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
            &skill_ids,
            &tool_ids,
            &mut diagnostics,
        );
        validate_effects(
            &feature.effects,
            &ability_ids,
            &category_ids,
            &metamagic_option_ids,
            &feature_ids,
            &resource_ids,
            &rest_recovery_resource_ids,
            &skill_ids,
            &spell_ids,
            &item_ids,
            &ruleset.catalog.conditions,
            &condition_ids,
            &derived_ids,
            &class_ids,
            &magic_profile_class_ids,
            &condition_tags,
            true,
            &mut diagnostics,
        );
    }
    if let Some(profile) = &ruleset.catalog.hit_dice {
        if !resource_ids.contains(profile.resource.as_str()) {
            missing_reference("Hit Dice resource", &profile.resource, &mut diagnostics);
        }
        if !ability_ids.contains(profile.ability.as_str()) {
            missing_reference(
                "Hit Dice healing ability",
                &profile.ability,
                &mut diagnostics,
            );
        }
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

fn validate_magic_item_identifications(
    catalog: &RulesetCatalog,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let mut seen = BTreeSet::new();
    for profile in &catalog.magic_item_identifications {
        let item_valid = catalog.items.iter().any(|item| {
            item.id == profile.item
                && item.kind == storyforge_core::ItemKind::Consumable
                && item.weapon_profile.is_none()
                && item
                    .inventory
                    .as_ref()
                    .is_some_and(|inventory| inventory.stack_limit.is_none())
        });
        let spell_valid = catalog.spells.iter().any(|spell| {
            spell.id == profile.spell
                && spell.level > 0
                && spell.effects.is_empty()
                && spell.upcast.is_empty()
                && spell.cantrip_scaling.is_empty()
        });
        let provenance_valid = profile
            .created_by
            .iter()
            .chain(&profile.affecting_spells)
            .all(|id| catalog.spells.iter().any(|spell| &spell.id == id));
        let mut affecting = BTreeSet::new();
        let unique_spells = profile
            .affecting_spells
            .iter()
            .all(|id| affecting.insert(id));
        if !seen.insert(&profile.item)
            || !item_valid
            || !spell_valid
            || !provenance_valid
            || !unique_spells
            || profile.properties.is_empty()
            || profile
                .properties
                .iter()
                .any(|property| property.trim().is_empty())
            || profile.usage.trim().is_empty()
        {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.invalid-magic-item-identification",
                message: format!(
                    "identification for `{}` requires a unique consumable, a leveled spell without other effects, and valid property and spell details",
                    profile.item
                ),
                path: None,
            });
        }
    }
}

fn valid_exhaustion_profile(profile: &ExhaustionRules) -> bool {
    if profile.maximum_level == 0
        || profile.death_level == 0
        || profile.death_level > profile.maximum_level
        || profile.long_rest_recovery_levels > profile.maximum_level
    {
        return false;
    }
    for (index, penalty) in profile.penalties.iter().enumerate() {
        if penalty.minimum_level == 0 || penalty.minimum_level > profile.maximum_level {
            return false;
        }
        if profile.penalties[..index].iter().any(|previous| {
            previous.minimum_level == penalty.minimum_level && previous.effect == penalty.effect
        }) {
            return false;
        }
        match penalty.effect {
            ExhaustionPenaltyEffect::D20TestPenaltyPerLevel { points: 0 }
            | ExhaustionPenaltyEffect::SpeedReductionPerLevel { feet: 0 } => return false,
            ExhaustionPenaltyEffect::DisadvantageOnAbilityChecks
            | ExhaustionPenaltyEffect::HalveSpeed
            | ExhaustionPenaltyEffect::DisadvantageOnAttacksAndSaves
            | ExhaustionPenaltyEffect::HalveMaximumHitPoints
            | ExhaustionPenaltyEffect::SpeedZero
            | ExhaustionPenaltyEffect::D20TestPenaltyPerLevel { .. }
            | ExhaustionPenaltyEffect::SpeedReductionPerLevel { .. } => {}
        }
    }
    true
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
                        MetamagicTransformation::DoubleConditionDuration { .. }
                        | MetamagicTransformation::DisadvantageOnFirstSavingThrow
                        | MetamagicTransformation::QuickenedSpell => {}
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

fn validate_short_rest_slot_recovery(
    profile: &ClassMagicProfile,
    catalog: &RulesetCatalog,
    maximum_class_level: u8,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let Some(recovery) = &profile.short_rest_slot_recovery else {
        return;
    };
    let resource_valid = catalog.resources.iter().any(|resource| {
        resource.id == recovery.resource
            && resource.maximum == RuleFormula::Constant(1)
            && matches!(resource.recovery.as_deref(), Some("long-rest" | "daily"))
    });
    let budget_valid = !matches!(
        recovery.budget,
        storyforge_core::SlotRecoveryBudget::Fixed(0)
    );
    if !resource_valid
        || !budget_valid
        || recovery.minimum_class_level == 0
        || recovery.minimum_class_level > maximum_class_level
        || recovery.maximum_slot_level == 0
        || recovery.maximum_slot_level > profile.maximum_spell_level
    {
        diagnostics.push(Diagnostic {
            severity: Severity::Error,
            code: "ruleset.invalid-short-rest-slot-recovery",
            message: format!(
                "magic profile for `{}` has an invalid short-rest slot recovery",
                profile.class_id
            ),
            path: None,
        });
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
        validate_level_up_feature_grants(profile, progression, catalog, diagnostics);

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

fn validate_level_up_feature_grants(
    profile: &ClassMagicProfile,
    progression: &ClassMagicProgression,
    catalog: &RulesetCatalog,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let known_features = catalog
        .features
        .iter()
        .map(|feature| feature.id.as_str())
        .collect::<BTreeSet<_>>();
    let mut grants = BTreeSet::new();
    for feature in &progression.feature_grants {
        if !known_features.contains(feature.as_str()) || !grants.insert(feature.as_str()) {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "ruleset.invalid-class-feature-grant",
                message: format!(
                    "magic profile for `{}` has a missing or duplicate feature grant `{feature}` at class level {}",
                    profile.class_id, progression.class_level
                ),
                path: None,
            });
        }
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
    let skills = catalog
        .skills
        .iter()
        .map(|skill| skill.id.as_str())
        .collect::<BTreeSet<_>>();
    let tools = catalog
        .items
        .iter()
        .filter(|item| item.kind == storyforge_core::ItemKind::Tool)
        .map(|item| item.id.as_str())
        .collect::<BTreeSet<_>>();
    let mut choice_categories = BTreeSet::new();
    for grant in &progression.feature_choices {
        validate_predicates(
            &grant.prerequisites,
            &abilities,
            &options,
            &features,
            &skills,
            &tools,
            diagnostics,
        );
        if let Some(required_when) = &grant.required_when {
            validate_predicates(
                std::slice::from_ref(required_when),
                &abilities,
                &options,
                &features,
                &skills,
                &tools,
                diagnostics,
            );
        }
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
        validate_level_up_spell_choice(profile, grant, category, catalog, diagnostics);
    }
}

fn validate_level_up_spell_choice(
    profile: &ClassMagicProfile,
    grant: &LevelUpChoiceGrant,
    category: &CreationCategoryDefinition,
    catalog: &RulesetCatalog,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let Some(spell_level) = grant.spell_level else {
        return;
    };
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
    skills: &BTreeSet<&str>,
    tools: &BTreeSet<&str>,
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
            RulePredicate::HasSkillProficiency(id) if !skills.contains(id.as_str()) => {
                missing_reference("predicate skill proficiency", id, diagnostics);
            }
            RulePredicate::HasToolProficiency(id) if !tools.contains(id.as_str()) => {
                missing_reference("predicate tool proficiency", id, diagnostics);
            }
            RulePredicate::MinimumAbility { ability, .. }
                if !abilities.contains(ability.as_str()) =>
            {
                missing_reference("predicate ability", ability, diagnostics);
            }
            RulePredicate::All(children) | RulePredicate::Any(children) => {
                validate_predicates(
                    children,
                    abilities,
                    options,
                    features,
                    skills,
                    tools,
                    diagnostics,
                );
            }
            RulePredicate::Not(child) => validate_predicates(
                std::slice::from_ref(child),
                abilities,
                options,
                features,
                skills,
                tools,
                diagnostics,
            ),
            RulePredicate::HasOption(_)
            | RulePredicate::HasFeature(_)
            | RulePredicate::HasSkillProficiency(_)
            | RulePredicate::HasToolProficiency(_)
            | RulePredicate::HasArmorProficiency(_)
            | RulePredicate::HasLanguageProficiency(_)
            | RulePredicate::MinimumAbility { .. }
            | RulePredicate::MinimumLevel(_) => {}
        }
    }
}

#[expect(
    clippy::too_many_lines,
    reason = "effect validation keeps typed reference diagnostics together"
)]
#[expect(
    clippy::too_many_arguments,
    reason = "effect validation passes each typed reference set explicitly"
)]
fn validate_effects(
    effects: &[AtomicEffect],
    abilities: &BTreeSet<&str>,
    categories: &BTreeSet<&str>,
    metamagic_options: &BTreeSet<&str>,
    features: &BTreeSet<&str>,
    resources: &BTreeSet<&str>,
    rest_recovery_resources: &BTreeSet<&str>,
    skills: &BTreeSet<&str>,
    spells: &BTreeSet<&str>,
    items: &BTreeSet<&str>,
    condition_definitions: &[storyforge_core::ConditionDefinition],
    conditions: &BTreeSet<&str>,
    derived: &BTreeSet<&str>,
    classes: &BTreeSet<&str>,
    magic_profiles: &BTreeSet<&str>,
    condition_tags: &BTreeSet<storyforge_core::ConditionTag>,
    allow_feature_passives: bool,
    diagnostics: &mut Vec<Diagnostic>,
) {
    for effect in effects {
        match effect {
            AtomicEffect::FreezeAge => {
                if !allow_feature_passives {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-freeze-age",
                        message: "age immunity requires an atomic feature".into(),
                        path: None,
                    });
                }
            }
            AtomicEffect::AgeAtOneTenthRate => {
                if !allow_feature_passives {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-age-rate",
                        message: "a natural aging rate requires an atomic feature".into(),
                        path: None,
                    });
                }
            }
            AtomicEffect::SubstanceAversion { substance } => {
                if !allow_feature_passives || !items.contains(substance.as_str()) {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-substance-aversion",
                        message: format!("substance aversion requires an atomic feature and a known item: {substance}"),
                        path: None,
                    });
                }
            }
            AtomicEffect::RequireResidenceInvitation => {
                if !allow_feature_passives {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-residence-invitation",
                        message: "the residence invitation rule requires an atomic feature".into(),
                        path: None,
                    });
                }
            }
            AtomicEffect::DisadvantageInDirectSunlight => {
                if !allow_feature_passives {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-sunlight-disadvantage",
                        message: "sunlight disadvantage requires an atomic feature".into(),
                        path: None,
                    });
                }
            }
            AtomicEffect::DamageAtTurnStartInDirectSunlight { amount } => {
                if !allow_feature_passives || *amount == 0 {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-sunlight-damage",
                        message: "sunlight damage requires an atomic feature and a positive amount"
                            .into(),
                        path: None,
                    });
                }
            }
            AtomicEffect::ReplaceRestProvisions { .. } => {
                if !allow_feature_passives {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-rest-provision-override",
                        message: "rest provision replacement requires an atomic feature".into(),
                        path: None,
                    });
                }
            }
            AtomicEffect::Darkvision { range_feet } => {
                if !allow_feature_passives || *range_feet == 0 {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-darkvision",
                        message: "darkvision requires an atomic feature and a positive range"
                            .into(),
                        path: None,
                    });
                }
            }
            AtomicEffect::SenseMagic { profile } => {
                if !allow_feature_passives || !profile.is_valid() {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-magic-sense",
                        message: "magic sensing requires an atomic feature and positive thresholds"
                            .into(),
                        path: None,
                    });
                }
            }
            AtomicEffect::SenseHuntedCreature { range_feet } => {
                if !allow_feature_passives || *range_feet == 0 {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-hunted-sense",
                        message: "Hunted sensing requires an atomic feature and a positive range"
                            .into(),
                        path: None,
                    });
                }
            }
            AtomicEffect::StudyCreatureTracks => {
                if !allow_feature_passives {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-passive-feature-effect",
                        message: "creature track study must be declared by an atomic feature"
                            .into(),
                        path: None,
                    });
                }
            }
            AtomicEffect::ArmorClassBonusWhileEquipped { bonus, .. } => {
                if !allow_feature_passives || *bonus == 0 || *bonus > 10 {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-equipped-armor-class-bonus",
                        message: "equipped armor class bonuses must be declared by a feature and be between 1 and 10".to_owned(),
                        path: None,
                    });
                }
            }
            AtomicEffect::IgnoreArmorStrengthSpeedPenalty => {
                if !allow_feature_passives {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-armor-speed-exemption",
                        message: "armor speed exemptions must be granted by a feature".to_owned(),
                        path: None,
                    });
                }
            }
            AtomicEffect::OffhandWeaponAbilityModifier => {
                if !allow_feature_passives {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-offhand-ability-modifier",
                        message: "offhand ability modifiers must be granted by a feature"
                            .to_owned(),
                        path: None,
                    });
                }
            }
            AtomicEffect::WeaponDamageBonusWhileEquipped { bonus, .. }
            | AtomicEffect::WeaponDamageBonusWhileSoleWeaponEquipped { bonus, .. } => {
                if !allow_feature_passives || *bonus == 0 || *bonus > 10 {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-equipped-weapon-damage-bonus",
                        message: "equipped weapon damage bonuses must be declared by a feature and be between 1 and 10".to_owned(),
                        path: None,
                    });
                }
            }
            AtomicEffect::WeaponAttackBonusWhileEquipped { bonus, .. } => {
                if !allow_feature_passives || *bonus == 0 || *bonus > 10 {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-equipped-weapon-attack-bonus",
                        message: "equipped weapon attack bonuses must be declared by a feature and be between 1 and 10".to_owned(),
                        path: None,
                    });
                }
            }
            AtomicEffect::RerollLowWeaponDamageDiceWhileEquipped { maximum, .. } => {
                if !allow_feature_passives || !(1..=10).contains(maximum) {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-equipped-weapon-damage-reroll",
                        message: "weapon damage rerolls must be declared by a feature with a positive threshold up to 10".to_owned(),
                        path: None,
                    });
                }
            }
            AtomicEffect::LunarTransformation { alignment } => {
                if !allow_feature_passives || alignment.trim().is_empty() {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-lunar-transformation",
                        message: "lunar transformation requires an atomic feature and a nonempty alignment".to_owned(),
                        path: None,
                    });
                }
            }
            AtomicEffect::LunarRecovery {
                ability,
                score_penalty,
                exhaustion_levels,
                days_after: _,
            } => {
                if !abilities.contains(ability.as_str()) {
                    missing_reference("lunar recovery ability", ability, diagnostics);
                }
                if !allow_feature_passives || *score_penalty == 0 || *exhaustion_levels == 0 {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-lunar-recovery",
                        message: "lunar recovery requires a feature and positive penalty and exhaustion values".to_owned(),
                        path: None,
                    });
                }
            }
            AtomicEffect::SetStandingMovementCost(feet) => {
                if !allow_feature_passives || *feet == 0 {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-standing-cost",
                        message: "standing costs must be positive and declared on a feature"
                            .to_owned(),
                        path: None,
                    });
                }
            }
            AtomicEffect::AddPassiveSkillBonus { skill, bonus, .. } => {
                if !skills.contains(skill.as_str()) {
                    missing_reference("passive skill bonus", skill, diagnostics);
                }
                if !allow_feature_passives || *bonus <= 0 {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-passive-skill-bonus",
                        message: "passive skill bonuses must be positive and declared on a feature"
                            .to_owned(),
                        path: None,
                    });
                }
            }
            AtomicEffect::PreventSurpriseWhileConscious => {
                if !allow_feature_passives {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-passive-feature-effect",
                        message: "surprise protection must be declared on a feature".to_owned(),
                        path: None,
                    });
                }
            }
            AtomicEffect::SenseIntelligentAttitudes => {
                if !allow_feature_passives {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-passive-feature-effect",
                        message: "attitude sensing must be declared on a feature".to_owned(),
                        path: None,
                    });
                }
            }
            AtomicEffect::SenseHitPointsAfterObservation { seconds } => {
                if !allow_feature_passives || *seconds == 0 || *seconds > 3600 || seconds % 6 != 0 {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-hit-point-sensing",
                        message: "hit point sensing must be a feature with an observation time of 6 to 3600 seconds in whole rounds".to_owned(),
                        path: None,
                    });
                }
            }
            AtomicEffect::GrantForesight {
                classes: configured_classes,
                rolls,
                improved_at_level,
                improved_rolls,
            } => {
                let mut seen = BTreeSet::new();
                for class in configured_classes {
                    if !classes.contains(class.as_str()) {
                        missing_reference("foresight class", class, diagnostics);
                    }
                    if !seen.insert(class) {
                        diagnostics.push(Diagnostic {
                            severity: Severity::Error,
                            code: "ruleset.invalid-foresight",
                            message: "foresight classes must be unique".to_owned(),
                            path: None,
                        });
                    }
                }
                if !allow_feature_passives
                    || configured_classes.is_empty()
                    || !(1..=4).contains(rolls)
                    || !(1..=20).contains(improved_at_level)
                    || *improved_rolls < *rolls
                    || *improved_rolls > 4
                {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-foresight",
                        message: "foresight must be a feature with a valid class, level, and one to four rolls".to_owned(),
                        path: None,
                    });
                }
            }
            AtomicEffect::GrantTrapSavingThrowAdvantage | AtomicEffect::ResistTrapDamage => {
                if !allow_feature_passives {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-trap-defense",
                        message: "trap defenses must be declared on a feature".to_owned(),
                        path: None,
                    });
                }
            }
            AtomicEffect::GrantAbilityChoice {
                allowed_abilities, ..
            } => {
                let mut seen = BTreeSet::new();
                for ability in allowed_abilities {
                    if !abilities.contains(ability.as_str()) {
                        missing_reference("ability choice", ability, diagnostics);
                    }
                    if !seen.insert(ability) {
                        diagnostics.push(Diagnostic {
                            severity: Severity::Error,
                            code: "ruleset.duplicate-ability-choice",
                            message: format!("ability choice repeats `{ability}`"),
                            path: None,
                        });
                    }
                }
            }
            AtomicEffect::SetCreatureSize(_)
            | AtomicEffect::IncreaseCarryingSize(_)
            | AtomicEffect::MoveThroughLargerCreatures
            | AtomicEffect::IgnoreClimbingMovementCost => {
                if !allow_feature_passives {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-passive-feature-effect",
                        message: "movement and size effects must be declared on a feature"
                            .to_owned(),
                        path: None,
                    });
                }
                if matches!(effect, AtomicEffect::IncreaseCarryingSize(0 | 5..)) {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-carrying-size-increase",
                        message: "carrying size increases must be between one and four categories"
                            .to_owned(),
                        path: None,
                    });
                }
            }
            AtomicEffect::AdjustAbility { ability, .. }
            | AtomicEffect::SetCastingAbility(ability)
                if !abilities.contains(ability.as_str()) =>
            {
                missing_reference("effect ability", ability, diagnostics);
            }
            AtomicEffect::GrantFeature(feature) if !features.contains(feature.as_str()) => {
                missing_reference("effect feature", feature, diagnostics);
            }
            AtomicEffect::GrantMetamagicOption(option)
                if !metamagic_options.contains(option.as_str()) =>
            {
                missing_reference("feature Metamagic option", option, diagnostics);
            }
            AtomicEffect::GrantSaveAdvantageAgainst(tag) => validate_save_advantage_effect(
                *tag,
                condition_tags,
                allow_feature_passives,
                diagnostics,
            ),
            AtomicEffect::GrantSaveAdvantageAgainstExcept {
                condition_tag,
                excluded_tag,
            } => {
                validate_save_advantage_effect(
                    *condition_tag,
                    condition_tags,
                    allow_feature_passives,
                    diagnostics,
                );
                if condition_tag == excluded_tag {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-save-advantage-exclusion",
                        message: "save-advantage condition and exclusion tags must differ"
                            .to_owned(),
                        path: None,
                    });
                }
            }
            AtomicEffect::GrantSaveAdvantageAgainstSpellTag(_) => {
                if !allow_feature_passives {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-passive-feature-effect",
                        message:
                            "Spell-tag saving throw advantage must be granted by an atomic feature"
                                .to_owned(),
                        path: None,
                    });
                }
            }
            AtomicEffect::GrantMagicSavingThrowAdvantage { abilities } => {
                validate_magic_save_advantage_effect(
                    abilities,
                    allow_feature_passives,
                    diagnostics,
                );
            }
            AtomicEffect::FloorProficientAbilityCheckD20 {
                abilities: effect_abilities,
                minimum,
            } => {
                if effect_abilities.is_empty() {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.empty-proficient-check-abilities",
                        message: "proficient-check d20 floors must name at least one ability"
                            .to_owned(),
                        path: None,
                    });
                }
                let mut seen = BTreeSet::new();
                for ability in effect_abilities {
                    if !abilities.contains(ability.as_str()) {
                        missing_reference("proficient-check ability", ability, diagnostics);
                    }
                    if !seen.insert(ability) {
                        diagnostics.push(Diagnostic {
                            severity: Severity::Error,
                            code: "ruleset.duplicate-proficient-check-ability",
                            message: format!(
                                "proficient-check d20 floor repeats ability `{ability}`"
                            ),
                            path: None,
                        });
                    }
                }
                if !(1..=20).contains(minimum) {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-proficient-check-d20-floor",
                        message: "proficient-check d20 floor must be from one through twenty"
                            .to_owned(),
                        path: None,
                    });
                }
                if !allow_feature_passives {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-passive-feature-effect",
                        message:
                            "proficient-check d20 floors must be declared by an atomic feature"
                                .to_owned(),
                        path: None,
                    });
                }
            }
            AtomicEffect::GrantAbilityCheckAdvantage {
                ability,
                tags: check_tags,
            } => {
                let ability_id = match ability {
                    storyforge_core::Ability::Strength => "core.ability.strength",
                    storyforge_core::Ability::Dexterity => "core.ability.dexterity",
                    storyforge_core::Ability::Constitution => "core.ability.constitution",
                    storyforge_core::Ability::Intelligence => "core.ability.intelligence",
                    storyforge_core::Ability::Wisdom => "core.ability.wisdom",
                    storyforge_core::Ability::Charisma => "core.ability.charisma",
                };
                if !abilities.contains(ability_id) {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.missing-reference",
                        message: format!(
                            "ability-check advantage references missing ability `{ability_id}`"
                        ),
                        path: None,
                    });
                }
                if check_tags.is_empty() {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.empty-ability-check-advantage-tags",
                        message: "ability-check Advantage must name at least one situation tag"
                            .to_owned(),
                        path: None,
                    });
                }
                let mut seen = BTreeSet::new();
                for tag in check_tags {
                    if !seen.insert(tag) {
                        diagnostics.push(Diagnostic {
                            severity: Severity::Error,
                            code: "ruleset.duplicate-ability-check-advantage-tag",
                            message: format!(
                                "ability-check Advantage repeats situation tag `{tag:?}`"
                            ),
                            path: None,
                        });
                    }
                }
                if !allow_feature_passives {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-passive-feature-effect",
                        message: "ability-check Advantage must be declared by an atomic feature"
                            .to_owned(),
                        path: None,
                    });
                }
            }
            AtomicEffect::AddProficiencyBonusToAbilityCheck {
                ability,
                tags: check_tags,
            } => {
                let ability_id = match ability {
                    storyforge_core::Ability::Strength => "core.ability.strength",
                    storyforge_core::Ability::Dexterity => "core.ability.dexterity",
                    storyforge_core::Ability::Constitution => "core.ability.constitution",
                    storyforge_core::Ability::Intelligence => "core.ability.intelligence",
                    storyforge_core::Ability::Wisdom => "core.ability.wisdom",
                    storyforge_core::Ability::Charisma => "core.ability.charisma",
                };
                if !abilities.contains(ability_id) {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.missing-reference",
                        message: format!(
                            "proficiency-bonus ability check references missing ability `{ability_id}`"
                        ),
                        path: None,
                    });
                }
                if check_tags.is_empty() {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.empty-proficiency-ability-check-tags",
                        message:
                            "proficiency-bonus ability checks must name at least one situation tag"
                                .to_owned(),
                        path: None,
                    });
                }
                let mut seen = BTreeSet::new();
                for tag in check_tags {
                    if !seen.insert(tag) {
                        diagnostics.push(Diagnostic {
                            severity: Severity::Error,
                            code: "ruleset.duplicate-proficiency-ability-check-tag",
                            message: format!(
                                "proficiency-bonus ability check repeats situation tag `{tag:?}`"
                            ),
                            path: None,
                        });
                    }
                }
                if !allow_feature_passives {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-passive-feature-effect",
                        message:
                            "proficiency-bonus ability checks must be declared by an atomic feature"
                                .to_owned(),
                        path: None,
                    });
                }
            }
            AtomicEffect::GrantSkillCheckAdvantage {
                ability,
                skills: check_skills,
                tags: check_tags,
            } => {
                if let Some(ability) = ability {
                    let id = match ability {
                        storyforge_core::Ability::Strength => "core.ability.strength",
                        storyforge_core::Ability::Dexterity => "core.ability.dexterity",
                        storyforge_core::Ability::Constitution => "core.ability.constitution",
                        storyforge_core::Ability::Intelligence => "core.ability.intelligence",
                        storyforge_core::Ability::Wisdom => "core.ability.wisdom",
                        storyforge_core::Ability::Charisma => "core.ability.charisma",
                    };
                    if !abilities.contains(id) {
                        diagnostics.push(Diagnostic {
                            severity: Severity::Error,
                            code: "ruleset.missing-reference",
                            message: format!(
                                "skill-check Advantage references missing ability `{id}`"
                            ),
                            path: None,
                        });
                    }
                }
                if check_skills.is_empty() {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.empty-skill-check-advantage-skills",
                        message: "skill-check Advantage must name at least one skill".to_owned(),
                        path: None,
                    });
                }
                let mut seen_skills = BTreeSet::new();
                for skill in check_skills {
                    if !skills.contains(skill.as_str()) {
                        missing_reference("skill-check Advantage skill", skill, diagnostics);
                    }
                    if !seen_skills.insert(skill) {
                        diagnostics.push(Diagnostic {
                            severity: Severity::Error,
                            code: "ruleset.duplicate-skill-check-advantage-skill",
                            message: format!("skill-check Advantage repeats skill `{skill}`"),
                            path: None,
                        });
                    }
                }
                if check_tags.is_empty() {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.empty-skill-check-advantage-tags",
                        message: "skill-check Advantage must name at least one situation tag"
                            .to_owned(),
                        path: None,
                    });
                }
                let mut seen_tags = BTreeSet::new();
                for tag in check_tags {
                    if !seen_tags.insert(tag) {
                        diagnostics.push(Diagnostic {
                            severity: Severity::Error,
                            code: "ruleset.duplicate-skill-check-advantage-tag",
                            message: format!(
                                "skill-check Advantage repeats situation tag `{tag:?}`"
                            ),
                            path: None,
                        });
                    }
                }
                if !allow_feature_passives {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-passive-feature-effect",
                        message: "skill-check Advantage must be declared by an atomic feature"
                            .to_owned(),
                        path: None,
                    });
                }
            }
            AtomicEffect::AddAbilityModifierToProficientSkillCheck { skill, ability } => {
                if !skills.contains(skill.as_str()) {
                    missing_reference("proficient-check skill", skill, diagnostics);
                }
                let ability_id = match ability {
                    storyforge_core::Ability::Strength => "core.ability.strength",
                    storyforge_core::Ability::Dexterity => "core.ability.dexterity",
                    storyforge_core::Ability::Constitution => "core.ability.constitution",
                    storyforge_core::Ability::Intelligence => "core.ability.intelligence",
                    storyforge_core::Ability::Wisdom => "core.ability.wisdom",
                    storyforge_core::Ability::Charisma => "core.ability.charisma",
                };
                if !abilities.contains(ability_id) {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.missing-reference",
                        message: format!(
                            "proficient-check bonus references missing ability `{ability_id}`"
                        ),
                        path: None,
                    });
                }
                if !allow_feature_passives {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-passive-feature-effect",
                        message: "proficient-check bonuses must be declared by an atomic feature"
                            .to_owned(),
                        path: None,
                    });
                }
            }
            AtomicEffect::BonusSpellHealing {
                minimum_spell_level,
                base_bonus,
                bonus_per_spell_level,
            } => {
                if !(1..=9).contains(minimum_spell_level)
                    || u32::from(*base_bonus) + u32::from(*bonus_per_spell_level) * 9
                        > i16::MAX as u32
                {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-spell-healing-bonus",
                        message: "spell-healing bonuses need a minimum level from 1 through 9 and a maximum bonus within the supported range".to_owned(),
                        path: None,
                    });
                }
                if !allow_feature_passives {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-passive-feature-effect",
                        message: "spell-healing bonuses must be declared by an atomic feature"
                            .to_owned(),
                        path: None,
                    });
                }
            }
            AtomicEffect::BonusSpellDamageDice { dice } => {
                if dice.is_empty()
                    || dice
                        .iter()
                        .any(|group| group.count == 0 || group.sides == 0)
                {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-spell-damage-bonus-dice",
                        message: "spell damage bonuses must contain positive dice groups"
                            .to_owned(),
                        path: None,
                    });
                }
                if !allow_feature_passives {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-passive-feature-effect",
                        message: "spell damage bonuses must be declared by an atomic feature"
                            .to_owned(),
                        path: None,
                    });
                }
            }
            AtomicEffect::ResistDamageType { .. } => {
                if !allow_feature_passives {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-passive-feature-effect",
                        message: "damage resistance must be declared by an atomic feature"
                            .to_owned(),
                        path: None,
                    });
                }
            }
            AtomicEffect::VulnerableToDamageType { .. } => {
                if !allow_feature_passives {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-passive-feature-effect",
                        message: "damage vulnerability must be declared by an atomic feature"
                            .to_owned(),
                        path: None,
                    });
                }
            }
            AtomicEffect::ImmuneToDamageType { .. } => {
                if !allow_feature_passives {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-passive-feature-effect",
                        message: "damage immunity must be declared by an atomic feature".to_owned(),
                        path: None,
                    });
                }
            }
            AtomicEffect::DoubleCharmAreaSize => {
                if !allow_feature_passives {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-passive-feature-effect",
                        message: "Charm area size bonuses must be declared by an atomic feature"
                            .to_owned(),
                        path: None,
                    });
                }
            }
            AtomicEffect::BonusHalfDexterityToSpellAttack
            | AtomicEffect::ReduceCoverForRangedSpellAttacks => {
                if !allow_feature_passives {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-passive-feature-effect",
                        message: "spell attack bonuses must be declared by an atomic feature"
                            .to_owned(),
                        path: None,
                    });
                }
            }
            AtomicEffect::BonusProficiencyToUnarmedStrikeDamage => {
                if !allow_feature_passives {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-passive-feature-effect",
                        message:
                            "unarmed strike damage bonuses must be declared by an atomic feature"
                                .to_owned(),
                        path: None,
                    });
                }
            }
            AtomicEffect::UnarmedStrikeDamageDie(sides) => {
                if !allow_feature_passives {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-passive-feature-effect",
                        message: "unarmed damage dice must be granted by an atomic feature"
                            .to_owned(),
                        path: None,
                    });
                }
                if !(2..=20).contains(sides) {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-unarmed-damage-die",
                        message: "unarmed damage dice must have two through twenty sides"
                            .to_owned(),
                        path: None,
                    });
                }
            }
            AtomicEffect::AllowWandlessCasting { spells: allowed } => {
                let unique: BTreeSet<_> = allowed.iter().collect();
                if !allow_feature_passives
                    || allowed.is_empty()
                    || unique.len() != allowed.len()
                    || allowed.iter().any(|spell| !spells.contains(spell.as_str()))
                {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-wandless-casting",
                        message: "wandless casting requires a feature with unique, defined spells"
                            .to_owned(),
                        path: None,
                    });
                }
            }
            AtomicEffect::IgnoreBroomstickFlightAttackDisadvantage => {
                if !allow_feature_passives {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-passive-feature-effect",
                        message: "broomstick flight benefits must be granted by an atomic feature"
                            .to_owned(),
                        path: None,
                    });
                }
            }
            AtomicEffect::GrantAttackAdvantageAgainstGrappled
            | AtomicEffect::GrantBonusGrappleAfterUnarmedHit
            | AtomicEffect::GrantGrapplePin
            | AtomicEffect::GrantGrappleTakedown
            | AtomicEffect::GrantGrappleDisarm => {
                if !allow_feature_passives {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-passive-feature-effect",
                        message: "grapple benefits must be granted by an atomic feature".to_owned(),
                        path: None,
                    });
                }
                if matches!(effect, AtomicEffect::GrantGrapplePin)
                    && condition_definitions
                        .iter()
                        .filter(|condition| condition.tags.contains(&ConditionTag::GrapplePin))
                        .count()
                        != 1
                {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-grapple-pin-condition",
                        message: "Pin requires exactly one grapple-linked condition".to_owned(),
                        path: None,
                    });
                }
                if matches!(effect, AtomicEffect::GrantGrappleTakedown)
                    && !condition_tags.contains(&ConditionTag::Prone)
                {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.missing-takedown-prone-condition",
                        message: "Takedown requires a Prone condition".to_owned(),
                        path: None,
                    });
                }
            }
            AtomicEffect::ClassHealing {
                class,
                resource,
                die_sides,
            } => {
                if !allow_feature_passives || !(2..=100).contains(die_sides) {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-class-healing",
                        message: "class healing must be an atomic feature with a valid die"
                            .to_owned(),
                        path: None,
                    });
                }
                if !classes.contains(class.as_str()) {
                    missing_reference("class healing class", class, diagnostics);
                }
                if !resources.contains(resource.as_str()) || !effects.iter().any(|effect| {
                    matches!(effect, AtomicEffect::GrantResource { resource: granted, .. } if granted == resource)
                }) {
                    missing_reference("class healing granted resource", resource, diagnostics);
                }
            }
            AtomicEffect::AttackActionAttackCount { attacks } => {
                if !allow_feature_passives {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-passive-feature-effect",
                        message: "Attack action counts must be granted by an atomic feature"
                            .to_owned(),
                        path: None,
                    });
                }
                if !(2..=20).contains(attacks) {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-attack-action-count",
                        message: "Attack action counts must be from two through twenty".to_owned(),
                        path: None,
                    });
                }
            }
            AtomicEffect::IncreaseTaggedSpellLevel { levels, .. } => {
                if !allow_feature_passives || !(1..=9).contains(levels) {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-passive-feature-effect",
                        message: "Tagged spell level increases must be granted by an atomic feature and range from one through nine".to_owned(),
                        path: None,
                    });
                }
            }
            AtomicEffect::ExtendHealingSpellRange => {
                if !allow_feature_passives {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-passive-feature-effect",
                        message: "Healing spell range bonuses must be granted by an atomic feature"
                            .to_owned(),
                        path: None,
                    });
                }
            }
            AtomicEffect::AllowHealingSpellsOnBeasts => {
                if !allow_feature_passives {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-passive-feature-effect",
                        message:
                            "Healing spells targeting beasts must be granted by an atomic feature"
                                .to_owned(),
                        path: None,
                    });
                }
            }
            AtomicEffect::RitualCasting => {
                if !allow_feature_passives {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-passive-feature-effect",
                        message: "ritual casting must be granted by an atomic feature".to_owned(),
                        path: None,
                    });
                }
            }
            AtomicEffect::DeflectIncomingSpell {
                sorcery_points_per_spell_level,
                redirection_range_feet,
            } => {
                if *sorcery_points_per_spell_level == 0 || *redirection_range_feet == 0 {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-spell-deflection",
                        message: "spell deflection needs a positive Sorcery Point cost and redirection range"
                            .to_owned(),
                        path: None,
                    });
                }
                if !allow_feature_passives {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-passive-feature-effect",
                        message: "spell deflection must be declared by an atomic feature"
                            .to_owned(),
                        path: None,
                    });
                }
            }
            AtomicEffect::GrantWrittenCiphers {
                ability,
                proficiency,
            } => {
                if !allow_feature_passives {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-cipher-feature",
                        message: "written cipher creation must be declared by an atomic feature"
                            .to_owned(),
                        path: None,
                    });
                }
                if !abilities.contains(ability.as_str()) {
                    missing_reference("cipher ability", ability, diagnostics);
                }
                if !derived.contains(proficiency.as_str()) {
                    missing_reference("cipher proficiency bonus", proficiency, diagnostics);
                }
            }
            AtomicEffect::RecallSeenScenes { days } => {
                if !allow_feature_passives || *days == 0 {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-scene-recall",
                        message: "scene recall must be an atomic feature with a positive day count"
                            .to_owned(),
                        path: None,
                    });
                }
            }
            AtomicEffect::KnowNorthAndDaylight => {
                if !allow_feature_passives {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-passive-feature-effect",
                        message: "direction knowledge must be declared by an atomic feature"
                            .to_owned(),
                        path: None,
                    });
                }
            }
            AtomicEffect::ProtectRestingGroupWhileWatching => {
                if !allow_feature_passives {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-rest-watch-feature",
                        message: "resting group protection must be declared by an atomic feature"
                            .into(),
                        path: None,
                    });
                }
            }
            AtomicEffect::IgnoreDifficultTerrainWhileTraveling => {
                if !allow_feature_passives {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-terrain-travel-feature",
                        message: "Ignoring difficult terrain while traveling must be declared by an atomic feature".into(),
                        path: None,
                    });
                }
            }
            AtomicEffect::RerollLowHitDice => {
                if !allow_feature_passives {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-hit-die-reroll",
                        message: "Hit Die rerolls must be declared by an atomic feature".into(),
                        path: None,
                    });
                }
            }
            AtomicEffect::MinimumHitDieHealing {
                ability_multiplier,
                minimum,
            } => {
                if !allow_feature_passives || *ability_multiplier == 0 || *minimum == 0 {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-hit-die-healing",
                        message: "a Hit Die healing floor must be an atomic feature with a positive multiplier and minimum".to_owned(),
                        path: None,
                    });
                }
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
            AtomicEffect::ResistOneConditionOncePerLongRest { resource } => {
                if !allow_feature_passives {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-condition-resistance",
                        message: "condition resistance must be declared by an atomic feature"
                            .to_owned(),
                        path: None,
                    });
                }
                if !effects.iter().any(|candidate| {
                    matches!(
                        candidate,
                        AtomicEffect::GrantResource {
                            resource: granted_resource,
                            ..
                        } if granted_resource == resource
                    )
                }) {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-condition-resistance-resource",
                        message: "condition resistance features must grant their tracked resource"
                            .to_owned(),
                        path: None,
                    });
                }
                if !rest_recovery_resources.contains(resource.as_str()) {
                    missing_reference(
                        "long-rest condition-resistance resource",
                        resource,
                        diagnostics,
                    );
                }
            }
            AtomicEffect::HeroicInspiration { resource } => {
                if !allow_feature_passives
                    || !effects.iter().any(|candidate| {
                        matches!(candidate,
                        AtomicEffect::GrantResource {
                            resource: granted,
                            maximum: storyforge_core::RuleFormula::Constant(1),
                        } if granted == resource)
                    })
                {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-heroic-inspiration",
                        message: "Heroic Inspiration must be a feature that grants one unit of its resource".to_owned(),
                        path: None,
                    });
                }
            }
            AtomicEffect::CalmBeast {
                resource,
                skill,
                dc,
                condition,
            } => {
                let valid_resource = rest_recovery_resources.contains(resource.as_str())
                    && effects.iter().any(|effect| matches!(effect,
                        AtomicEffect::GrantResource { resource: granted, maximum: storyforge_core::RuleFormula::Constant(1) }
                        if granted == resource));
                let valid_condition = condition_definitions.iter().any(|definition| {
                    definition.id == *condition
                        && definition.prevents_hostile_actions
                        && definition.ends_when_harmed_by_player
                        && definition
                            .tags
                            .contains(&storyforge_core::ConditionTag::UntilHarmed)
                });
                if !allow_feature_passives
                    || !valid_resource
                    || !skills.contains(skill.as_str())
                    || !(1..=30).contains(dc)
                    || !valid_condition
                {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-calm-beast",
                        message: "Beast calming requires an atomic feature, a single recoverable use, a skill, a valid DC, and a persistent harm-ended condition".to_owned(),
                        path: None,
                    });
                }
            }
            AtomicEffect::CharmHumanoid {
                resource,
                range_feet,
                save_ability,
                save_dc,
                condition,
                duration_rounds,
                ..
            } => {
                if !allow_feature_passives {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-charm-action",
                        message: "humanoid charm actions must be declared by an atomic feature"
                            .to_owned(),
                        path: None,
                    });
                }
                if !effects.iter().any(|candidate| {
                    matches!(
                        candidate,
                        AtomicEffect::GrantResource {
                            resource: granted_resource,
                            ..
                        } if granted_resource == resource
                    )
                }) {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-charm-resource",
                        message: "humanoid charm features must grant their tracked resource"
                            .to_owned(),
                        path: None,
                    });
                }
                if !rest_recovery_resources.contains(resource.as_str()) {
                    missing_reference("long-rest charm resource", resource, diagnostics);
                }
                if !abilities.contains(save_ability.as_str()) {
                    missing_reference("charm saving throw ability", save_ability, diagnostics);
                }
                if !conditions.contains(condition.as_str()) {
                    missing_reference("charm condition", condition, diagnostics);
                }
                if let Some(definition) = condition_definitions
                    .iter()
                    .find(|definition| definition.id == *condition)
                    && !(definition.prevents_hostile_actions
                        && definition.ends_when_harmed_by_player)
                {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-charm-condition",
                        message: "humanoid charm conditions must suppress hostile responses and end when the player harms the target".to_owned(),
                        path: None,
                    });
                }
                if *range_feet == 0 || *duration_rounds == 0 {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-charm-action",
                        message: "humanoid charm actions need a positive range and duration"
                            .to_owned(),
                        path: None,
                    });
                }
                validate_formula(
                    save_dc,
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
                ..
            } => validate_free_spell_cast_effect(resource, *cast_level, resources, diagnostics),
            AtomicEffect::GrantAtWillSpellCast { spell, .. } => {
                if allow_feature_passives || !spells.contains(spell.as_str()) {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "ruleset.invalid-at-will-spell",
                        message: format!(
                            "at-will casting requires a known spell choice: `{spell}`"
                        ),
                        path: None,
                    });
                }
            }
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
            AtomicEffect::GrantMetamorphMagic
            | AtomicEffect::IgnoreFastTravelPassivePenalty
            | AtomicEffect::AdjustAbility { .. }
            | AtomicEffect::GrantProficiency { .. }
            | AtomicEffect::GrantFeature(_)
            | AtomicEffect::GrantMetamagicOption(_)
            | AtomicEffect::AllowLeveledActionSpellAfterQuickened
            | AtomicEffect::GrantConcentrationSaveAdvantage
            | AtomicEffect::GrantChoice { .. }
            | AtomicEffect::SetCastingAbility(_)
            | AtomicEffect::SetHitDie { .. }
            | AtomicEffect::LearnSpell(_)
            | AtomicEffect::LearnRecipe(_)
            | AtomicEffect::GrantItem(_) => {}
        }
    }
}

fn validate_save_advantage_effect(
    tag: storyforge_core::ConditionTag,
    condition_tags: &BTreeSet<storyforge_core::ConditionTag>,
    allow_feature_passives: bool,
    diagnostics: &mut Vec<Diagnostic>,
) {
    if !condition_tags.contains(&tag) {
        diagnostics.push(Diagnostic {
            severity: Severity::Error,
            code: "ruleset.missing-condition-tag",
            message: format!(
                "save-advantage effect references condition tag `{tag:?}` with no matching condition"
            ),
            path: None,
        });
    }
    if !allow_feature_passives {
        diagnostics.push(Diagnostic {
            severity: Severity::Error,
            code: "ruleset.invalid-passive-feature-effect",
            message: "save-advantage effects must be declared by an atomic feature".to_owned(),
            path: None,
        });
    }
}

fn validate_magic_save_advantage_effect(
    abilities: &[Ability],
    allow_feature_passives: bool,
    diagnostics: &mut Vec<Diagnostic>,
) {
    if abilities.is_empty() {
        diagnostics.push(Diagnostic {
            severity: Severity::Error,
            code: "ruleset.empty-magic-save-abilities",
            message: "magic-save advantage effects must name at least one ability".to_owned(),
            path: None,
        });
    }
    if abilities.iter().copied().collect::<BTreeSet<_>>().len() != abilities.len() {
        diagnostics.push(Diagnostic {
            severity: Severity::Error,
            code: "ruleset.duplicate-magic-save-ability",
            message: "magic-save advantage abilities must not be repeated".to_owned(),
            path: None,
        });
    }
    if !allow_feature_passives {
        diagnostics.push(Diagnostic {
            severity: Severity::Error,
            code: "ruleset.invalid-passive-feature-effect",
            message: "magic-save advantage effects must be declared by an atomic feature"
                .to_owned(),
            path: None,
        });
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
        RuleFormula::ClassLevelTable(class_id, values) => {
            if !classes.contains(class_id.as_str()) {
                missing_reference("formula class", class_id, diagnostics);
            }
            if values.is_empty() || values.len() > usize::from(u8::MAX) {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "ruleset.invalid-class-level-table",
                    message: "class level tables require between one and 255 values".to_owned(),
                    path: None,
                });
            }
        }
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
        RuleFormula::HalfRoundedDown(child) => {
            validate_formula(
                child,
                abilities,
                classes,
                magic_profiles,
                derived,
                diagnostics,
            );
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
        RuleFormula::HalfRoundedDown(child) => formula_derived_ids(child),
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
        | RuleFormula::ClassLevelTable(_, _)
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
        CharacterChoiceKind, CharacterCreationState, CharacterIdentity, ConditionTag, ContentId,
        CreationCatalog, CreationCommand, CreationEvent, CreationStage, CreationStepKind,
        DerivedDefinition, DiceGroup, EquipmentSlot, InventoryItemRules, ItemDefinition, ItemKind,
        LevelUpChoiceGrant, ProficiencyDomain, RuleFormula, RulePredicate, RulesEdition,
        SpellEffect, SpellPreparation, SpellReactionTrigger, SpellSlotProgression, SpellTargets,
        WeaponProfile, ability_adjustment_grants, apply_creation_events, apply_option,
        complete_configured_character, configured_creation_problems, creation_predicate_matches,
        creation_step_is_available, derive_character, handle_creation_command_with_catalog,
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
        !category.prerequisites.is_empty()
            || matches!(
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
    fn aging_year_must_have_at_least_one_day() {
        let mut ruleset = load_ruleset(&ruleset_path("wands-wizards")).unwrap();
        ruleset.catalog.aging_year_days = Some(0);
        assert!(
            validate_ruleset(&ruleset)
                .iter()
                .any(|diagnostic| { diagnostic.code == "ruleset.invalid-aging-year" })
        );
    }

    #[test]
    fn magic_item_identifications_validate_item_and_spell_references() {
        let root =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo/ruleset");
        let mut ruleset = load_ruleset(&root).unwrap();
        ruleset.catalog.magic_item_identifications = ron::from_str(include_str!(
            "../tests/fixtures/academy-magic-item-identifications.ron"
        ))
        .unwrap();
        assert!(validate_ruleset(&ruleset).is_empty());
        let mut invalid = ruleset.catalog.magic_item_identifications[0].clone();
        invalid.spell = ContentId::new("test.spell.missing").unwrap();
        invalid.created_by = Some(ContentId::new("test.spell.missing").unwrap());
        ruleset.catalog.magic_item_identifications.push(invalid);
        assert!(
            validate_ruleset(&ruleset).iter().any(|diagnostic| {
                diagnostic.code == "ruleset.invalid-magic-item-identification"
            })
        );
        ruleset.catalog.magic_item_identifications.remove(0);
        assert!(
            validate_ruleset(&ruleset).iter().any(|diagnostic| {
                diagnostic.code == "ruleset.invalid-magic-item-identification"
            })
        );
    }

    #[test]
    fn capto_uses_the_typed_100_round_object_protection_in_both_wands_packs() {
        let roots = [
            ruleset_path("wands-wizards"),
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo/ruleset"),
        ];

        for root in roots {
            let ruleset = load_ruleset(&root).expect("W&W ruleset should load");
            let spell = ruleset
                .catalog
                .spells
                .iter()
                .find(|spell| spell.id.as_str() == "ww.spell.capto")
                .expect("both W&W catalogs should define Capto");
            assert_eq!(spell.level, 0);
            assert_eq!(
                spell.casting.targets,
                SpellTargets::OpponentWithin { feet: 5 }
            );
            assert!(matches!(
                spell.effects.as_slice(),
                [SpellEffect::ProtectHeldObjectAgainstDisarm { rounds: 100 }]
            ));
            assert!(spell.description.contains("10 minutes"));
            assert!(spell.description.contains("nonmagical Disarm"));
        }
    }

    #[test]
    fn parseltongue_innate_feat_grants_language_in_both_wands_wizards_packs() {
        let roots = [
            ruleset_path("wands-wizards"),
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo/ruleset"),
        ];

        for root in roots {
            let ruleset = load_ruleset(&root).expect("W&W ruleset should load");
            assert!(ruleset.sheet.sections.iter().any(|section| {
                section.fields.iter().any(|field| {
                    field.kind == storyforge_core::SheetFieldKind::Languages
                        && field.source == "proficiencies.languages"
                })
            }));
            let category = ruleset
                .catalog
                .creation_categories
                .iter()
                .find(|category| category.id.as_str() == "ww.category.feat")
                .expect("House feat category should exist");
            let option = ruleset
                .catalog
                .options
                .iter()
                .find(|option| option.id.as_str() == "ww.feat.parseltongue")
                .expect("Parseltongue should be offered as a feat");
            let feature_id = ContentId::new("ww.feature.feat.parseltongue").unwrap();
            assert!(category.options.contains(&option.id));
            assert_eq!(
                option.features.as_slice(),
                std::slice::from_ref(&feature_id)
            );

            let feature = ruleset
                .catalog
                .features
                .iter()
                .find(|feature| feature.id == feature_id)
                .expect("the Parseltongue feature should exist");
            assert_eq!(
                feature.effects,
                [AtomicEffect::GrantProficiency {
                    domain: ProficiencyDomain::Language,
                    id: ContentId::new("ww.language.parseltongue").unwrap(),
                }]
            );

            let mut character =
                CharacterAggregate::new(ruleset.manifest.id.clone(), ruleset.fingerprint.clone());
            apply_option(&mut character, option, &ruleset.catalog)
                .expect("the feat should apply through the standard effect path");
            assert!(character.features.contains(&feature_id));
            assert!(
                character
                    .proficiencies
                    .get(&ProficiencyDomain::Language)
                    .is_some_and(|languages| {
                        languages.contains(&ContentId::new("ww.language.parseltongue").unwrap())
                    })
            );
            let saved = ron::ser::to_string(&character).unwrap();
            let resumed: CharacterAggregate = ron::de::from_str(&saved).unwrap();
            assert_eq!(resumed, character);
        }
    }

    #[test]
    fn travel_pace_validates_skill_and_feature_configuration() {
        let mut ruleset = load_ruleset(&ruleset_path("wands-wizards")).unwrap();
        let pace = ruleset.catalog.travel_pace.as_mut().unwrap();
        pace.perception_skill = ContentId::new("test.skill.missing").unwrap();
        pace.fast_time_percent = 0;
        assert!(
            super::validate_ruleset(&ruleset)
                .iter()
                .any(|diagnostic| { diagnostic.code == "ruleset.invalid-travel-pace" })
        );
        ruleset.catalog.travel_pace = None;
        assert!(
            super::validate_ruleset(&ruleset)
                .iter()
                .any(|diagnostic| { diagnostic.code == "ruleset.missing-travel-pace" })
        );
    }

    #[test]
    fn travel_pace_rejects_unknown_and_duplicate_check_modifiers() {
        let mut ruleset = load_ruleset(&ruleset_path("dnd-5e-2024-srd")).unwrap();
        let pace = ruleset.catalog.travel_pace.as_mut().unwrap();
        let duplicate = pace.check_modifiers[0].clone();
        pace.check_modifiers.push(duplicate);
        assert!(
            super::validate_ruleset(&ruleset)
                .iter()
                .any(|diagnostic| diagnostic.code == "ruleset.invalid-travel-pace")
        );
        let pace = ruleset.catalog.travel_pace.as_mut().unwrap();
        pace.check_modifiers.pop();
        pace.check_modifiers[0].skills[0] = ContentId::new("test.skill.missing").unwrap();
        assert!(
            super::validate_ruleset(&ruleset)
                .iter()
                .any(|diagnostic| diagnostic.code == "ruleset.invalid-travel-pace")
        );
    }

    #[test]
    fn carrying_rules_reject_invalid_references_and_size_increases() {
        let mut ruleset = load_ruleset(&ruleset_path("wands-wizards")).unwrap();
        let carrying = ruleset.catalog.carrying.as_mut().unwrap();
        carrying.strength_ability = ContentId::new("test.ability.missing").unwrap();
        carrying.pounds_per_strength = 0;
        let feature = ruleset
            .catalog
            .features
            .iter_mut()
            .find(|feature| feature.id.as_str() == "ww.feature.feat.giants-blood")
            .unwrap();
        feature.effects.push(AtomicEffect::IncreaseCarryingSize(0));
        let diagnostics = super::validate_ruleset(&ruleset);
        assert!(
            diagnostics
                .iter()
                .any(|diagnostic| diagnostic.code == "ruleset.invalid-carrying-rules")
        );
        assert!(
            diagnostics
                .iter()
                .any(|diagnostic| diagnostic.code == "ruleset.invalid-carrying-size-increase")
        );
        ruleset.catalog.carrying = None;
        assert!(
            super::validate_ruleset(&ruleset)
                .iter()
                .any(|diagnostic| diagnostic.code == "ruleset.missing-carrying-rules")
        );
    }

    #[test]
    fn inventory_weights_require_complete_known_item_profiles() {
        let mut ruleset = load_ruleset(&ruleset_path("wands-wizards")).unwrap();
        let unknown = ContentId::new("test.item.unknown").unwrap();
        ruleset
            .catalog
            .inventory_weights_half_pounds
            .insert(unknown, 1);
        assert!(
            super::validate_ruleset(&ruleset)
                .iter()
                .any(|diagnostic| diagnostic.code == "ruleset.invalid-inventory-weights")
        );

        let root =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo/ruleset");
        let mut academy = load_ruleset(&root).unwrap();
        let weights = academy
            .catalog
            .items
            .iter()
            .filter(|item| item.inventory.is_some())
            .map(|item| (item.id.clone(), 1))
            .collect();
        academy.catalog.inventory_weights_half_pounds = weights;
        assert!(
            !super::validate_ruleset(&academy)
                .iter()
                .any(|diagnostic| diagnostic.code == "ruleset.invalid-inventory-weights")
        );
        academy.catalog.carrying = None;
        assert!(
            super::validate_ruleset(&academy)
                .iter()
                .any(|diagnostic| diagnostic.code == "ruleset.invalid-inventory-weights")
        );
    }

    #[test]
    fn metamorph_magic_is_selectable_in_both_wands_packs() {
        for root in [
            ruleset_path("wands-wizards"),
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo/ruleset"),
        ] {
            let ruleset = load_ruleset(&root).unwrap();
            let option = ruleset
                .catalog
                .options
                .iter()
                .find(|option| option.id.as_str() == "ww.feat.metamorph-magic")
                .unwrap();
            let category = ruleset
                .catalog
                .creation_categories
                .iter()
                .find(|category| category.id.as_str() == "ww.category.feat")
                .unwrap();
            assert!(category.options.contains(&option.id));
            let mut character =
                CharacterAggregate::new(ruleset.manifest.id.clone(), ruleset.fingerprint.clone());
            apply_option(&mut character, option, &ruleset.catalog).unwrap();
            let feature = ruleset
                .catalog
                .features
                .iter()
                .find(|feature| feature.id.as_str() == "ww.feature.feat.metamorph-magic")
                .unwrap();
            assert!(character.features.contains(&feature.id));
            assert_eq!(feature.effects, [AtomicEffect::GrantMetamorphMagic]);
        }
    }

    #[test]
    fn goblin_cunning_grants_magic_save_advantage_and_gobbledegook_in_both_packs() {
        let roots = [
            ruleset_path("wands-wizards"),
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo/ruleset"),
        ];

        for root in roots {
            let ruleset = load_ruleset(&root).expect("W&W ruleset should load");
            let category = ruleset
                .catalog
                .creation_categories
                .iter()
                .find(|category| category.id.as_str() == "ww.category.feat")
                .expect("House feat category should exist");
            let option = ruleset
                .catalog
                .options
                .iter()
                .find(|option| option.id.as_str() == "ww.feat.goblin-cunning")
                .expect("Goblin Cunning should be offered as a feat");
            let feature_id = ContentId::new("ww.feature.feat.goblin-cunning").unwrap();
            assert!(category.options.contains(&option.id));
            assert_eq!(
                option.features.as_slice(),
                std::slice::from_ref(&feature_id)
            );

            let feature = ruleset
                .catalog
                .features
                .iter()
                .find(|feature| feature.id == feature_id)
                .expect("the Goblin Cunning feature should exist");
            assert_eq!(
                feature.effects,
                [
                    AtomicEffect::SetCreatureSize(storyforge_core::CreatureSize::Small),
                    AtomicEffect::MoveThroughLargerCreatures,
                    AtomicEffect::GrantProficiency {
                        domain: ProficiencyDomain::Language,
                        id: ContentId::new("ww.language.gobbledegook").unwrap(),
                    },
                    AtomicEffect::GrantMagicSavingThrowAdvantage {
                        abilities: vec![
                            storyforge_core::Ability::Intelligence,
                            storyforge_core::Ability::Wisdom,
                        ],
                    },
                ]
            );

            let mut character =
                CharacterAggregate::new(ruleset.manifest.id.clone(), ruleset.fingerprint.clone());
            character
                .abilities
                .insert(ContentId::new("core.ability.strength").unwrap(), 10);
            apply_option(&mut character, option, &ruleset.catalog)
                .expect("the feat should apply through the standard effect path");
            assert!(character.features.contains(&feature_id));
            let derived = storyforge_core::derive_character(&character, &ruleset.catalog).unwrap();
            assert_eq!(derived.size, storyforge_core::CreatureSize::Small);
            assert_eq!(derived.carrying.unwrap().carry_half_pounds, 300);
            assert!(
                character
                    .proficiencies
                    .get(&ProficiencyDomain::Language)
                    .is_some_and(|languages| {
                        languages.contains(&ContentId::new("ww.language.gobbledegook").unwrap())
                    })
            );
            let saved = ron::ser::to_string(&character).unwrap();
            let resumed: CharacterAggregate = ron::de::from_str(&saved).unwrap();
            assert_eq!(resumed, character);
        }
    }

    fn assert_blue_flame_lifecycle(
        engine: &mut storyforge_core::GameEngine,
        flame: &ContentId,
        incendio: &ContentId,
        events: &mut Vec<storyforge_core::GameEvent>,
    ) {
        use storyforge_core::{CombatTarget, GameCommand};

        let cast = || GameCommand::CastSpellAtTarget {
            spell: incendio.clone(),
            slot_level: None,
            character_level: 1,
            target: CombatTarget::Player,
        };
        let remaining = |engine: &storyforge_core::GameEngine| {
            engine
                .state()
                .world
                .as_ref()
                .unwrap()
                .timed_conditions
                .iter()
                .find(|active| active.condition == *flame)
                .map(|active| active.rounds_remaining)
        };
        events.extend(engine.dispatch(cast()));
        events.extend(engine.dispatch(GameCommand::DismissWorldCondition {
            condition: flame.clone(),
        }));
        assert_eq!(remaining(engine), None);
        events.extend(engine.dispatch(cast()));
        events.extend(engine.dispatch(GameCommand::Wait { minutes: 59 }));
        assert_eq!(remaining(engine), Some(10));
        events.extend(engine.dispatch(GameCommand::Wait { minutes: 1 }));
        assert_eq!(remaining(engine), None);
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "the integration test follows casting and replay through both catalogs"
    )]
    fn blue_flame_and_pereo_work_without_a_wand_in_both_packs() {
        use storyforge_core::{
            CombatCondition, CombatTarget, GameCommand, GameEngine, GameEvent, GameState,
            InventoryRules, LootRules, MagicRules, WorldState, apply_events_with_magic_rules,
        };

        let roots = [
            ruleset_path("wands-wizards"),
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo/ruleset"),
        ];
        for root in roots {
            let ruleset = load_ruleset(&root).expect("W&W ruleset should load");
            let id = |value| ContentId::new(value).expect("test content ID");
            let flame = id("ww.condition.incendio-glacia");
            let feature = id("ww.feature.feat.wandless-magic");
            let incendio = id("ww.spell.incendio-glacia");
            let pereo = id("ww.spell.pereo");
            let flame_definition = ruleset
                .catalog
                .conditions
                .iter()
                .find(|condition| condition.id == flame)
                .unwrap();
            assert!(
                flame_definition
                    .tags
                    .contains(&ConditionTag::EmitsLightRadius {
                        bright_radius_feet: 10,
                        dim_extension_feet: 10,
                    })
            );
            assert!(
                flame_definition
                    .tags
                    .contains(&ConditionTag::BonusActionRemovable)
            );
            let mut character =
                CharacterAggregate::new(ruleset.manifest.id.clone(), ruleset.fingerprint.clone());
            character
                .spellcasting
                .known_spells
                .extend([incendio.clone(), pereo.clone()]);
            let mut state = GameState::new(id("test.scene.blue-flame"));
            state.character = Some(character);
            let mut world = WorldState::new(id("test.location.blue-flame"), true, Vec::new());
            world.timed_conditions.push(
                ron::from_str::<CombatCondition>(
                    r#"(target:Player,condition:"ww.condition.wand-unavailable",rounds_remaining:1000)"#,
                )
                .expect("test condition"),
            );
            state.world = Some(world);
            let magic = MagicRules::default();
            let make_engine = |state| {
                GameEngine::new_with_magic_rules(
                    state,
                    42,
                    InventoryRules::default(),
                    ruleset.catalog.clone(),
                    LootRules::default(),
                    magic.clone(),
                )
            };
            let cast = |spell| GameCommand::CastSpellAtTarget {
                spell,
                slot_level: None,
                character_level: 1,
                target: CombatTarget::Player,
            };
            let mut untrained = make_engine(state.clone());
            let before = untrained.state().clone();
            assert!(matches!(
                untrained.dispatch(cast(incendio.clone())).as_slice(),
                [GameEvent::CommandRejected { .. }]
            ));
            assert_eq!(untrained.state().character, before.character);
            assert_eq!(untrained.state().world, before.world);

            state.character.as_mut().unwrap().features.insert(feature);
            let mut engine = make_engine(state);
            let before = engine.state().clone();
            let mut events = engine.dispatch(cast(incendio.clone()));
            assert!(
                events
                    .iter()
                    .any(|event| matches!(event, GameEvent::TargetedSpellCast(_))),
                "{events:?}"
            );
            let conditions = &engine.state().world.as_ref().unwrap().timed_conditions;
            assert!(
                conditions
                    .iter()
                    .any(|active| active.condition == flame && active.rounds_remaining == 600)
            );
            events.extend(engine.dispatch(cast(pereo)));
            assert!(
                !engine
                    .state()
                    .world
                    .as_ref()
                    .unwrap()
                    .timed_conditions
                    .iter()
                    .any(|active| active.condition == flame)
            );
            assert_blue_flame_lifecycle(&mut engine, &flame, &incendio, &mut events);
            let mut replayed = before;
            apply_events_with_magic_rules(
                &mut replayed,
                &events,
                &InventoryRules::default(),
                &LootRules::default(),
                &ruleset.catalog,
                &magic,
            );
            assert_eq!(replayed.world, engine.state().world);
            assert_eq!(replayed.character, engine.state().character);
        }
    }

    #[test]
    fn wandless_magic_lists_the_source_spells_in_both_packs() {
        let roots = [
            ruleset_path("wands-wizards"),
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo/ruleset"),
        ];
        let expected = [
            "ww.spell.accio",
            "ww.spell.alohomora",
            "ww.spell.colovaria",
            "ww.spell.illegibilus",
            "ww.spell.incendio-glacia",
            "ww.spell.pereo",
            "ww.spell.wingardium-leviosa",
        ];
        for root in roots {
            let ruleset = load_ruleset(&root).expect("W&W ruleset should load");
            assert!(ruleset.catalog.requires_wand);
            let option = ruleset
                .catalog
                .options
                .iter()
                .find(|option| option.id.as_str() == "ww.feat.wandless-magic")
                .unwrap();
            let feature = ruleset
                .catalog
                .features
                .iter()
                .find(|feature| feature.id.as_str() == "ww.feature.feat.wandless-magic")
                .unwrap();
            let [AtomicEffect::AllowWandlessCasting { spells }] = feature.effects.as_slice() else {
                panic!("Wandless Magic should grant a typed spell list");
            };
            assert_eq!(
                spells.iter().map(ContentId::as_str).collect::<Vec<_>>(),
                expected
            );
            let mut character =
                CharacterAggregate::new(ruleset.manifest.id.clone(), ruleset.fingerprint.clone());
            apply_option(&mut character, option, &ruleset.catalog).unwrap();
            assert!(character.features.contains(&feature.id));
        }
    }

    #[test]
    fn aerial_combatant_grants_broomstick_proficiency_in_both_packs() {
        let roots = [
            ruleset_path("wands-wizards"),
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo/ruleset"),
        ];
        for root in roots {
            let ruleset = load_ruleset(&root).expect("W&W ruleset should load");
            let option = ruleset
                .catalog
                .options
                .iter()
                .find(|option| option.id.as_str() == "ww.feat.aerial-combatant")
                .expect("Aerial Combatant should be available");
            let category = ruleset
                .catalog
                .creation_categories
                .iter()
                .find(|category| category.id.as_str() == "ww.category.feat")
                .unwrap();
            assert!(category.options.contains(&option.id));
            let feature = ruleset
                .catalog
                .features
                .iter()
                .find(|feature| feature.id.as_str() == "ww.feature.feat.aerial-combatant")
                .unwrap();
            assert!(
                feature
                    .effects
                    .contains(&AtomicEffect::IgnoreBroomstickFlightAttackDisadvantage)
            );
            let mut character =
                CharacterAggregate::new(ruleset.manifest.id.clone(), ruleset.fingerprint.clone());
            apply_option(&mut character, option, &ruleset.catalog).unwrap();
            assert!(
                character
                    .proficiencies
                    .get(&ProficiencyDomain::Tool)
                    .is_some_and(
                        |tools| tools.contains(&ContentId::new("ww.item.broomstick").unwrap())
                    )
            );
        }
    }

    #[test]
    fn lycanthropy_is_selectable_with_capped_benefits_and_lunar_effects() {
        let roots = [
            ruleset_path("wands-wizards"),
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo/ruleset"),
        ];
        for root in roots {
            let ruleset = load_ruleset(&root).expect("W&W ruleset should load");
            let option = ruleset
                .catalog
                .options
                .iter()
                .find(|option| option.id.as_str() == "ww.feat.lycanthropy")
                .unwrap();
            let category = ruleset
                .catalog
                .creation_categories
                .iter()
                .find(|category| category.id.as_str() == "ww.category.feat")
                .unwrap();
            assert!(category.options.contains(&option.id));
            for (initial, expected) in [(19, 20), (20, 20)] {
                let mut character = CharacterAggregate::new(
                    ruleset.manifest.id.clone(),
                    ruleset.fingerprint.clone(),
                );
                let abilities = ["core.ability.strength", "core.ability.constitution"]
                    .map(|id| ContentId::new(id).unwrap());
                for ability in &abilities {
                    character.abilities.insert(ability.clone(), initial);
                }
                apply_option(&mut character, option, &ruleset.catalog).unwrap();
                for ability in &abilities {
                    assert_eq!(character.abilities.get(ability), Some(&expected));
                }
            }
            let feature = ruleset
                .catalog
                .features
                .iter()
                .find(|feature| feature.id.as_str() == "ww.feature.feat.lycanthropy")
                .unwrap();
            assert!(
                feature
                    .effects
                    .contains(&AtomicEffect::LunarTransformation {
                        alignment: "Chaotic Evil".to_owned(),
                    })
            );
            assert!(
                feature
                    .effects
                    .contains(&AtomicEffect::GrantSkillCheckAdvantage {
                        ability: None,
                        skills: vec![ContentId::new("ww.skill.perception").unwrap()],
                        tags: vec![storyforge_core::AbilityCheckTag::Smell],
                    })
            );
        }
    }

    #[test]
    fn giants_blood_increases_strength_with_a_twenty_cap_in_both_wands_packs() {
        let roots = [
            ruleset_path("wands-wizards"),
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo/ruleset"),
        ];
        let strength = ContentId::new("core.ability.strength").unwrap();
        let feature_id = ContentId::new("ww.feature.feat.giants-blood").unwrap();
        let resistance_resource =
            ContentId::new("ww.resource.giants-blood-condition-resistance").unwrap();

        for root in roots {
            let ruleset = load_ruleset(&root).expect("W&W ruleset should load");
            let category = ruleset
                .catalog
                .creation_categories
                .iter()
                .find(|category| category.id.as_str() == "ww.category.feat")
                .expect("the House feat category should exist");
            let option = ruleset
                .catalog
                .options
                .iter()
                .find(|option| option.id.as_str() == "ww.feat.giants-blood")
                .expect("Giant's Blood should be offered as a feat");
            assert!(category.options.contains(&option.id));
            assert_eq!(
                option.features.as_slice(),
                std::slice::from_ref(&feature_id)
            );

            let feature = ruleset
                .catalog
                .features
                .iter()
                .find(|feature| feature.id == feature_id)
                .expect("the Giant's Blood feature should exist");
            assert_eq!(
                feature.effects,
                [
                    AtomicEffect::SetCreatureSize(storyforge_core::CreatureSize::Medium),
                    AtomicEffect::IncreaseCarryingSize(1),
                    AtomicEffect::AdjustAbility {
                        ability: strength.clone(),
                        amount: 1,
                        maximum: Some(20),
                    },
                    AtomicEffect::GrantResource {
                        resource: resistance_resource.clone(),
                        maximum: RuleFormula::Constant(1),
                    },
                    AtomicEffect::ResistOneConditionOncePerLongRest {
                        resource: resistance_resource.clone(),
                    },
                ]
            );
            let resource = ruleset
                .catalog
                .resources
                .iter()
                .find(|resource| resource.id == resistance_resource)
                .expect("Giant's Blood should define its reaction resource");
            assert_eq!(resource.maximum, RuleFormula::Constant(1));
            assert_eq!(resource.recovery.as_deref(), Some("long-rest"));

            for (initial, expected) in [(19, 20), (20, 20)] {
                let mut character = CharacterAggregate::new(
                    ruleset.manifest.id.clone(),
                    ruleset.fingerprint.clone(),
                );
                character.abilities.insert(strength.clone(), initial);
                apply_option(&mut character, option, &ruleset.catalog)
                    .expect("the feat should apply through the standard effect path");
                assert_eq!(character.abilities.get(&strength), Some(&expected));
                assert!(character.features.contains(&feature_id));
                let derived =
                    storyforge_core::derive_character(&character, &ruleset.catalog).unwrap();
                assert_eq!(derived.size, storyforge_core::CreatureSize::Medium);
                assert_eq!(derived.carrying.unwrap().carry_half_pounds, 1200);
            }
        }
    }

    #[test]
    fn steady_caster_feat_grants_concentration_advantage_in_both_wands_packs() {
        let roots = [
            ruleset_path("wands-wizards"),
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo/ruleset"),
        ];

        for root in roots {
            let ruleset = load_ruleset(&root).expect("W&W ruleset should load");
            let category = ruleset
                .catalog
                .creation_categories
                .iter()
                .find(|category| category.id.as_str() == "ww.category.feat")
                .expect("the feat category should exist");
            let option = ruleset
                .catalog
                .options
                .iter()
                .find(|option| option.id.as_str() == "ww.feat.steady-caster")
                .expect("Steady Caster should be offered as a feat");
            let feature_id = ContentId::new("ww.feature.feat.steady-caster").unwrap();
            assert!(category.options.contains(&option.id));
            assert_eq!(
                option.features.as_slice(),
                std::slice::from_ref(&feature_id)
            );

            let feature = ruleset
                .catalog
                .features
                .iter()
                .find(|feature| feature.id == feature_id)
                .expect("the Steady Caster feature should exist");
            assert_eq!(
                feature.effects.as_slice(),
                &[AtomicEffect::GrantConcentrationSaveAdvantage]
            );

            let mut character =
                CharacterAggregate::new(ruleset.manifest.id.clone(), ruleset.fingerprint.clone());
            apply_option(&mut character, option, &ruleset.catalog)
                .expect("the feat should apply through the standard effect path");
            assert!(character.features.contains(&feature_id));
            let saved = ron::ser::to_string(&character).unwrap();
            let resumed: CharacterAggregate = ron::de::from_str(&saved).unwrap();
            assert_eq!(resumed, character);
        }
    }

    #[test]
    fn veela_charm_feat_and_typed_skill_options_exist_in_both_wands_packs() {
        let roots = [
            (ruleset_path("wands-wizards"), false),
            (
                Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo/ruleset"),
                true,
            ),
        ];
        let charisma_skills = [
            ("deception", "ww.skill.deception"),
            ("intimidation", "ww.skill.intimidation"),
            ("performance", "ww.skill.performance"),
            ("persuasion", "ww.skill.persuasion"),
        ];

        for (root, is_academy) in roots {
            let ruleset = load_ruleset(&root).expect("W&W ruleset should load");
            let feat_category = ruleset
                .catalog
                .creation_categories
                .iter()
                .find(|category| category.id.as_str() == "ww.category.feat")
                .expect("the feat category should exist");
            let feat = ruleset
                .catalog
                .options
                .iter()
                .find(|option| option.id.as_str() == "ww.feat.veela-charm")
                .expect("Veela Charm should be offered as a feat");
            let feature_id = ContentId::new("ww.feature.feat.veela-charm").unwrap();
            assert!(feat_category.options.contains(&feat.id));
            assert_eq!(feat.features.as_slice(), std::slice::from_ref(&feature_id));

            let feature = ruleset
                .catalog
                .features
                .iter()
                .find(|feature| feature.id == feature_id)
                .expect("the Veela Charm feature should exist");
            assert!(feature.description.contains("30 feet"));
            assert!(feature.description.contains("Wisdom saving throw"));
            assert!(feature.description.contains("one hour"));

            let skill_category = ruleset
                .catalog
                .creation_categories
                .iter()
                .find(|category| category.id.as_str() == "ww.category.veela-charm-skill")
                .expect("the Veela Charm skill category should exist");
            assert_eq!(skill_category.minimum, u8::from(is_academy));
            assert_eq!(skill_category.maximum, 1);
            assert_eq!(skill_category.options.len(), charisma_skills.len());

            let mut character =
                CharacterAggregate::new(ruleset.manifest.id.clone(), ruleset.fingerprint.clone());
            apply_option(&mut character, feat, &ruleset.catalog)
                .expect("the feat should apply through the standard effect path");
            assert!(character.features.contains(&feature_id));

            for (name, skill_id) in charisma_skills {
                let skill_id = ContentId::new(skill_id).unwrap();
                let option_id = format!("ww.veela-charm-skill.{name}");
                let option = ruleset
                    .catalog
                    .options
                    .iter()
                    .find(|option| option.id.as_str() == option_id)
                    .expect("each Charisma skill should have a feat option");
                let skill = ruleset
                    .catalog
                    .skills
                    .iter()
                    .find(|skill| skill.id == skill_id)
                    .expect("the selected skill should exist");
                assert!(skill.ability.as_str() == "core.ability.charisma");
                assert!(skill_category.options.contains(&option.id));
                assert_eq!(
                    option.prerequisites,
                    [RulePredicate::Not(Box::new(
                        RulePredicate::HasSkillProficiency(skill_id.clone(),)
                    ))]
                );
                assert_eq!(
                    option.effects,
                    [AtomicEffect::GrantProficiency {
                        domain: ProficiencyDomain::Skill,
                        id: skill_id.clone(),
                    }]
                );
                apply_option(&mut character, option, &ruleset.catalog)
                    .expect("the skill pick should grant proficiency through typed effects");
                assert!(character.proficiencies[&ProficiencyDomain::Skill].contains(&skill_id));
            }
        }
    }

    #[test]
    fn srd_hit_dice_follow_each_editions_rest_rules() {
        for (edition, minimum, recovery) in
            [("2014", 0, "long-rest-half"), ("2024", 1, "long-rest")]
        {
            for root in [
                ruleset_path(&format!("dnd-5e-{edition}-srd")),
                Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join(format!("../../campaigns/srd-{edition}-wizard/ruleset")),
            ] {
                let ruleset = load_ruleset(&root).expect("SRD ruleset should load");
                let profile = ruleset.catalog.hit_dice.as_ref().unwrap();
                assert_eq!(profile.minimum_healing, minimum);
                assert_eq!(profile.ability.as_str(), "core.ability.constitution");
                let resource = ruleset
                    .catalog
                    .resources
                    .iter()
                    .find(|resource| resource.id == profile.resource)
                    .unwrap();
                assert_eq!(resource.maximum, storyforge_core::RuleFormula::TotalLevel);
                assert_eq!(resource.recovery.as_deref(), Some(recovery));
                assert!(ruleset.sheet.sections.iter().any(|section| {
                    section.fields.iter().any(|field| {
                        field.kind == storyforge_core::SheetFieldKind::Resource
                            && field.source == format!("resources.{}", profile.resource)
                    })
                }));
                assert!(validate_ruleset(&ruleset).is_empty());
            }
        }
    }

    #[test]
    fn durable_configures_hit_dice_and_constitution_in_both_packs() {
        for root in [
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo/ruleset"),
            ruleset_path("wands-wizards"),
        ] {
            let mut ruleset = load_ruleset(&root).expect("W&W ruleset should load");
            let profile = ruleset.catalog.hit_dice.as_ref().unwrap();
            assert_eq!(profile.resource.as_str(), "ww.resource.hit-dice");
            assert_eq!(profile.ability.as_str(), "core.ability.constitution");
            let option = ruleset
                .catalog
                .options
                .iter()
                .find(|option| option.id.as_str() == "ww.feat.durable")
                .unwrap();
            let feature = ruleset
                .catalog
                .features
                .iter()
                .find(|feature| feature.id.as_str() == "ww.feature.feat.durable")
                .unwrap();
            assert_eq!(
                option.effects,
                [AtomicEffect::AdjustAbility {
                    ability: ContentId::new("core.ability.constitution").unwrap(),
                    amount: 1,
                    maximum: Some(20),
                }]
            );
            assert_eq!(
                feature.effects,
                [AtomicEffect::MinimumHitDieHealing {
                    ability_multiplier: 2,
                    minimum: 2,
                }]
            );
            ruleset.catalog.hit_dice.as_mut().unwrap().resource =
                ContentId::new("test.missing").unwrap();
            assert!(
                validate_ruleset(&ruleset)
                    .iter()
                    .any(|diagnostic| diagnostic.message.contains("test.missing"))
            );
        }
    }

    #[test]
    fn dungeon_delver_grants_secret_door_and_trap_benefits_in_both_packs() {
        for root in [
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo/ruleset"),
            ruleset_path("wands-wizards"),
        ] {
            let ruleset = load_ruleset(&root).expect("W&W ruleset should load");
            let feature = ruleset
                .catalog
                .features
                .iter()
                .find(|feature| feature.id.as_str() == "ww.feature.feat.dungeon-delver")
                .unwrap();
            assert!(
                feature
                    .effects
                    .contains(&AtomicEffect::GrantTrapSavingThrowAdvantage)
            );
            assert!(feature.effects.contains(&AtomicEffect::ResistTrapDamage));
            for (ability, skill) in [
                (storyforge_core::Ability::Wisdom, "ww.skill.perception"),
                (
                    storyforge_core::Ability::Intelligence,
                    "ww.skill.investigation",
                ),
            ] {
                assert!(
                    feature
                        .effects
                        .contains(&AtomicEffect::GrantSkillCheckAdvantage {
                            ability: Some(ability),
                            skills: vec![ContentId::new(skill).unwrap()],
                            tags: vec![storyforge_core::AbilityCheckTag::DetectSecretDoor],
                        })
                );
            }
        }
    }

    #[test]
    fn observant_grants_constrained_abilities_and_passive_bonuses_in_both_packs() {
        for root in [
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo/ruleset"),
            ruleset_path("wands-wizards"),
        ] {
            let mut ruleset = load_ruleset(&root).expect("W&W ruleset should load");
            let option = ruleset
                .catalog
                .options
                .iter()
                .find(|option| option.id.as_str() == "ww.feat.observant")
                .unwrap();
            let selections = std::collections::BTreeMap::from([(
                option.category.clone(),
                vec![option.id.clone()],
            )]);
            let grants = storyforge_core::ability_adjustment_grants(&selections, &ruleset.catalog);
            assert_eq!(
                grants[0].allowed_abilities,
                vec![
                    ContentId::new("core.ability.intelligence").unwrap(),
                    ContentId::new("core.ability.wisdom").unwrap(),
                ]
            );
            let feature = ruleset
                .catalog
                .features
                .iter_mut()
                .find(|feature| feature.id.as_str() == "ww.feature.feat.observant")
                .unwrap();
            assert_eq!(
                feature.effects,
                vec![
                    AtomicEffect::AddPassiveSkillBonus {
                        ability: storyforge_core::Ability::Wisdom,
                        skill: ContentId::new("ww.skill.perception").unwrap(),
                        bonus: 5
                    },
                    AtomicEffect::AddPassiveSkillBonus {
                        ability: storyforge_core::Ability::Intelligence,
                        skill: ContentId::new("ww.skill.investigation").unwrap(),
                        bonus: 5
                    },
                ]
            );
            feature.effects.push(AtomicEffect::AddPassiveSkillBonus {
                ability: storyforge_core::Ability::Wisdom,
                skill: ContentId::new("test.skill.missing").unwrap(),
                bonus: 0,
            });
            assert!(
                validate_ruleset(&ruleset)
                    .iter()
                    .any(|diagnostic| diagnostic.code == "ruleset.invalid-passive-skill-bonus")
            );
        }
    }

    #[test]
    fn athlete_grants_a_constrained_increase_and_movement_benefits_in_both_packs() {
        for root in [
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo/ruleset"),
            ruleset_path("wands-wizards"),
        ] {
            let mut ruleset = load_ruleset(&root).expect("W&W ruleset should load");
            let option = ruleset
                .catalog
                .options
                .iter()
                .find(|option| option.id.as_str() == "ww.feat.athlete")
                .unwrap();
            let feature = ruleset
                .catalog
                .features
                .iter()
                .find(|feature| feature.id.as_str() == "ww.feature.feat.athlete")
                .unwrap();
            assert!(
                feature
                    .effects
                    .contains(&AtomicEffect::SetStandingMovementCost(5))
            );
            assert!(
                feature
                    .effects
                    .contains(&AtomicEffect::IgnoreClimbingMovementCost)
            );
            let selections = std::collections::BTreeMap::from([(
                option.category.clone(),
                vec![option.id.clone()],
            )]);
            let grants = storyforge_core::ability_adjustment_grants(&selections, &ruleset.catalog);
            assert_eq!(grants.len(), 1);
            assert_eq!(
                grants[0].allowed_abilities,
                vec![
                    ContentId::new("core.ability.strength").unwrap(),
                    ContentId::new("core.ability.dexterity").unwrap()
                ]
            );
            let feature = ruleset
                .catalog
                .features
                .iter_mut()
                .find(|feature| feature.id.as_str() == "ww.feature.feat.athlete")
                .unwrap();
            feature
                .effects
                .push(AtomicEffect::SetStandingMovementCost(0));
            assert!(
                validate_ruleset(&ruleset)
                    .iter()
                    .any(|diagnostic| diagnostic.code == "ruleset.invalid-standing-cost")
            );
        }
    }

    #[test]
    fn actor_increases_charisma_and_configures_impersonation_in_both_packs() {
        for root in [
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo/ruleset"),
            ruleset_path("wands-wizards"),
        ] {
            let ruleset = load_ruleset(&root).expect("W&W ruleset should load");
            let catalog = &ruleset.catalog;
            let option = catalog
                .options
                .iter()
                .find(|option| option.id.as_str() == "ww.feat.actor")
                .unwrap();
            let feature = catalog
                .features
                .iter()
                .find(|feature| feature.id.as_str() == "ww.feature.feat.actor")
                .unwrap();
            assert!(
                feature
                    .effects
                    .contains(&AtomicEffect::GrantSkillCheckAdvantage {
                        ability: Some(storyforge_core::Ability::Charisma),
                        skills: vec![
                            ContentId::new("ww.skill.deception").unwrap(),
                            ContentId::new("ww.skill.performance").unwrap()
                        ],
                        tags: vec![storyforge_core::AbilityCheckTag::Impersonation],
                    })
            );
            let charisma = ContentId::new("core.ability.charisma").unwrap();
            for score in [10, 19, 20] {
                let mut character = CharacterAggregate::new(
                    ruleset.manifest.id.clone(),
                    ruleset.fingerprint.clone(),
                );
                character.abilities.insert(charisma.clone(), score);
                apply_option(&mut character, option, catalog).unwrap();
                assert_eq!(character.abilities[&charisma], (score + 1).min(20));
                assert!(character.features.contains(&feature.id));
            }
        }
    }

    #[test]
    fn heroic_inspiration_requires_a_matching_single_unit_feature_resource() {
        let mut ruleset = load_ruleset(&ruleset_path("dnd-5e-2024-srd")).unwrap();
        let resource = ContentId::new("srd2024.resource.heroic-inspiration").unwrap();
        let feature = ruleset
            .catalog
            .features
            .iter_mut()
            .find(|feature| feature.id.as_str() == "srd2024.feature.resourceful")
            .unwrap();
        feature.effects = vec![
            AtomicEffect::GrantResource {
                resource: resource.clone(),
                maximum: storyforge_core::RuleFormula::Constant(2),
            },
            AtomicEffect::HeroicInspiration { resource },
        ];
        assert!(
            validate_ruleset(&ruleset)
                .iter()
                .any(|diagnostic| diagnostic.code == "ruleset.invalid-heroic-inspiration")
        );
    }

    #[test]
    fn foresight_validation_rejects_unknown_classes_and_invalid_pools() {
        let mut ruleset = load_ruleset(&ruleset_path("wands-wizards")).unwrap();
        let feature = ruleset
            .catalog
            .features
            .iter_mut()
            .find(|feature| feature.id.as_str() == "ww.feature.school.divination.foresight")
            .unwrap();
        feature.effects = vec![AtomicEffect::GrantForesight {
            classes: vec![ContentId::new("test.class.missing").unwrap()],
            rolls: 0,
            improved_at_level: 21,
            improved_rolls: 5,
        }];
        let diagnostics = validate_ruleset(&ruleset);
        assert!(
            diagnostics
                .iter()
                .any(|diagnostic| diagnostic.code == "ruleset.invalid-foresight")
        );
        assert!(
            diagnostics
                .iter()
                .any(|diagnostic| diagnostic.message.contains("test.class.missing"))
        );
    }

    #[test]
    fn foresight_uses_class_levels_in_both_wands_packs() {
        for root in [
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo/ruleset"),
            ruleset_path("wands-wizards"),
        ] {
            let ruleset = load_ruleset(&root).expect("W&W ruleset should load");
            let feature = ruleset
                .catalog
                .features
                .iter()
                .find(|feature| feature.id.as_str() == "ww.feature.school.divination.foresight")
                .expect("Foresight should be defined");
            assert_eq!(
                feature.effects,
                vec![AtomicEffect::GrantForesight {
                    classes: [
                        "ww.casting.willpower",
                        "ww.casting.technique",
                        "ww.casting.intellect"
                    ]
                    .into_iter()
                    .map(|id| ContentId::new(id).unwrap())
                    .collect(),
                    rolls: 2,
                    improved_at_level: 10,
                    improved_rolls: 3,
                }]
            );
        }
    }

    #[test]
    fn palmistry_requires_thirty_seconds_in_both_wands_packs() {
        for root in [
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo/ruleset"),
            ruleset_path("wands-wizards"),
        ] {
            let ruleset = load_ruleset(&root).expect("W&W ruleset should load");
            let feature = ruleset
                .catalog
                .features
                .iter()
                .find(|feature| feature.id.as_str() == "ww.feature.school.divination.palmistry")
                .expect("Palmistry should be defined");
            assert_eq!(
                feature.effects,
                vec![AtomicEffect::SenseHitPointsAfterObservation { seconds: 30 }]
            );
        }
    }

    #[test]
    fn aura_reading_is_a_passive_feature_in_both_wands_packs() {
        for root in [
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo/ruleset"),
            ruleset_path("wands-wizards"),
        ] {
            let ruleset = load_ruleset(&root).expect("W&W ruleset should load");
            let feature = ruleset
                .catalog
                .features
                .iter()
                .find(|feature| feature.id.as_str() == "ww.feature.school.divination.aura-reading")
                .unwrap();
            assert_eq!(
                feature.effects,
                vec![AtomicEffect::SenseIntelligentAttitudes]
            );
        }
    }

    #[test]
    fn sensing_danger_adds_half_proficiency_to_initiative_in_both_packs() {
        for root in [
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo/ruleset"),
            ruleset_path("wands-wizards"),
        ] {
            let ruleset = load_ruleset(&root).expect("W&W ruleset should load");
            let catalog = &ruleset.catalog;
            let initiative = ContentId::new("core.derived.initiative").unwrap();
            for (style, option_id) in [
                (
                    "ww.casting.willpower",
                    "ww.school_feature.divination.sensing-danger",
                ),
                (
                    "ww.casting.intellect",
                    "ww.school_feature.divination.intellect-level-3.sensing-danger",
                ),
            ] {
                let class = catalog
                    .classes
                    .iter()
                    .find(|class| class.id.as_str() == style)
                    .unwrap();
                let option = catalog
                    .options
                    .iter()
                    .find(|option| option.id.as_str() == option_id)
                    .unwrap();
                let mut character = CharacterAggregate::new(
                    ruleset.manifest.id.clone(),
                    ruleset.fingerprint.clone(),
                );
                character
                    .abilities
                    .insert(ContentId::new("core.ability.dexterity").unwrap(), 14);
                character.selections.insert(
                    ContentId::new("ww.category.casting_style").unwrap(),
                    vec![class.id.clone()],
                );
                character.selections.insert(
                    ContentId::new("ww.category.school").unwrap(),
                    vec![ContentId::new("ww.school.divination").unwrap()],
                );
                for level in 1..=20 {
                    character
                        .add_class_level(class, &ruleset.manifest.capabilities, catalog)
                        .unwrap();
                    if level == 3 {
                        apply_option(&mut character, option, catalog).unwrap();
                    }
                    let expected = if level < 3 {
                        2
                    } else {
                        2 + i32::from(storyforge_core::proficiency_bonus(level)) / 2
                    };
                    let derived = derive_character(&character, catalog).unwrap();
                    assert_eq!(
                        derived.values[&initiative], expected,
                        "{style} level {level}"
                    );
                }
                let saved = ron::to_string(&character).unwrap();
                let resumed: CharacterAggregate = ron::from_str(&saved).unwrap();
                assert_eq!(
                    derive_character(&resumed, catalog).unwrap().values[&initiative],
                    5
                );
            }
        }
    }

    #[test]
    fn tough_increases_maximum_hit_points_at_every_level_in_both_packs() {
        for root in [
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo/ruleset"),
            ruleset_path("wands-wizards"),
        ] {
            let ruleset = load_ruleset(&root).expect("W&W ruleset should load");
            let catalog = &ruleset.catalog;
            let option = catalog
                .options
                .iter()
                .find(|option| option.id.as_str() == "ww.feat.tough")
                .unwrap();
            let class = catalog
                .classes
                .iter()
                .find(|class| class.id.as_str() == "ww.casting.willpower")
                .unwrap();
            let hp = ContentId::new("core.derived.max_hit_points").unwrap();
            let mut character =
                CharacterAggregate::new(ruleset.manifest.id.clone(), ruleset.fingerprint.clone());
            for ability in &catalog.abilities {
                character.abilities.insert(ability.id.clone(), 10);
            }
            character
                .add_class_level(class, &ruleset.manifest.capabilities, catalog)
                .unwrap();
            let base = derive_character(&character, catalog).unwrap().values[&hp];
            apply_option(&mut character, option, catalog).unwrap();
            assert_eq!(
                derive_character(&character, catalog).unwrap().values[&hp],
                base + 2
            );
            character
                .add_class_level(class, &ruleset.manifest.capabilities, catalog)
                .unwrap();
            let boosted = derive_character(&character, catalog).unwrap().values[&hp];
            let mut untrained = character.clone();
            untrained.modifiers.remove(&hp);
            assert_eq!(
                boosted,
                derive_character(&untrained, catalog).unwrap().values[&hp] + 4
            );
            let saved = ron::to_string(&character).unwrap();
            let resumed: CharacterAggregate = ron::from_str(&saved).unwrap();
            assert_eq!(
                derive_character(&resumed, catalog).unwrap().values[&hp],
                boosted
            );
        }
    }

    #[test]
    fn skilled_choices_cover_both_packs_and_reject_existing_proficiencies() {
        let roots = [
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo/ruleset"),
            ruleset_path("wands-wizards"),
        ];
        for root in roots {
            let ruleset = load_ruleset(&root).expect("W&W ruleset should load");
            let catalog = &ruleset.catalog;
            let category = catalog
                .creation_categories
                .iter()
                .find(|category| category.id.as_str() == "ww.category.skilled")
                .expect("Skilled should offer a choice category");
            assert_eq!(category.maximum, 3);
            assert_eq!(category.options.len(), catalog.skills.len() + 5);
            let mut skill_ids = BTreeSet::new();
            let mut tool_ids = BTreeSet::new();
            for id in &category.options {
                let option = catalog
                    .options
                    .iter()
                    .find(|option| &option.id == id)
                    .unwrap();
                let [AtomicEffect::GrantProficiency { domain, id }] = option.effects.as_slice()
                else {
                    panic!("Skilled choices should grant exactly one proficiency");
                };
                match domain {
                    ProficiencyDomain::Skill => {
                        assert_eq!(
                            option.prerequisites[0],
                            RulePredicate::Not(Box::new(RulePredicate::HasSkillProficiency(
                                id.clone()
                            )))
                        );
                        skill_ids.insert(id.clone());
                    }
                    ProficiencyDomain::Tool => {
                        assert_eq!(
                            option.prerequisites[0],
                            RulePredicate::Not(Box::new(RulePredicate::HasToolProficiency(
                                id.clone()
                            )))
                        );
                        tool_ids.insert(id.clone());
                    }
                    _ => panic!("Skilled must grant a skill or tool proficiency"),
                }
            }
            assert_eq!(
                skill_ids,
                catalog
                    .skills
                    .iter()
                    .map(|skill| skill.id.clone())
                    .collect()
            );
            assert!(tool_ids.contains(&ContentId::new("ww.item.potioneers-kit").unwrap()));

            let mut draft = CharacterCreationState::new(42);
            draft.draft.selections.insert(
                ContentId::new("ww.category.background").unwrap(),
                vec![ContentId::new("ww.background.potioneer").unwrap()],
            );
            draft.draft.selections.insert(
                ContentId::new("ww.category.school_feature").unwrap(),
                vec![ContentId::new("ww.school_feature.jinxes.curse-breaking").unwrap()],
            );
            let training = catalog
                .options
                .iter()
                .find(|option| option.id.as_str() == "ww.training.herbology")
                .unwrap();
            assert!(!creation_predicate_matches(
                &draft,
                training.prerequisites.last().unwrap(),
                &catalog.options,
                &catalog.features
            ));
            for choice in [
                "ww.skilled.herbology",
                "ww.skilled.tool-potioneers-kit",
                "ww.skilled.tool-curse-breakers-tools",
            ] {
                let option = catalog
                    .options
                    .iter()
                    .find(|option| option.id.as_str() == choice)
                    .unwrap();
                assert!(
                    !creation_predicate_matches(
                        &draft,
                        &option.prerequisites[0],
                        &catalog.options,
                        &catalog.features
                    ),
                    "{choice} should be unavailable"
                );
            }
        }
    }

    #[test]
    fn tool_proficiency_predicates_require_a_tool_reference() {
        let mut ruleset = load_ruleset(&ruleset_path("wands-wizards")).unwrap();
        ruleset.catalog.options[0]
            .prerequisites
            .push(RulePredicate::HasToolProficiency(
                ContentId::new("ww.skill.acrobatics").unwrap(),
            ));
        assert!(validate_ruleset(&ruleset).iter().any(|diagnostic| {
            diagnostic.code == "ruleset.missing-reference"
                && diagnostic.message.contains("predicate tool proficiency")
                && diagnostic.message.contains("ww.skill.acrobatics")
        }));
    }

    #[test]
    fn linguist_cipher_feature_references_ability_and_proficiency() {
        let academy =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo/ruleset");
        for root in [ruleset_path("wands-wizards"), academy] {
            let mut ruleset = load_ruleset(&root).unwrap();
            let feature = ruleset
                .catalog
                .features
                .iter_mut()
                .find(|feature| feature.id.as_str() == "ww.feature.feat.linguist")
                .unwrap();
            assert_eq!(
                feature.effects,
                [AtomicEffect::GrantWrittenCiphers {
                    ability: ContentId::new("core.ability.intelligence").unwrap(),
                    proficiency: ContentId::new("core.derived.proficiency_bonus").unwrap(),
                }]
            );
            feature.effects = vec![AtomicEffect::GrantWrittenCiphers {
                ability: ContentId::new("missing.ability").unwrap(),
                proficiency: ContentId::new("missing.proficiency").unwrap(),
            }];
            let diagnostics = validate_ruleset(&ruleset);
            assert!(
                diagnostics
                    .iter()
                    .any(|d| d.message.contains("missing.ability"))
            );
            assert!(
                diagnostics
                    .iter()
                    .any(|d| d.message.contains("missing.proficiency"))
            );
        }
    }

    #[test]
    fn scene_recall_requires_a_positive_window_on_a_feature() {
        let mut ruleset = load_ruleset(&ruleset_path("wands-wizards")).unwrap();
        let feature = ruleset
            .catalog
            .features
            .iter_mut()
            .find(|feature| feature.id.as_str() == "ww.feature.feat.keen-mind")
            .unwrap();
        feature.effects = vec![AtomicEffect::RecallSeenScenes { days: 0 }];
        assert!(
            validate_ruleset(&ruleset)
                .iter()
                .any(|diagnostic| diagnostic.code == "ruleset.invalid-scene-recall")
        );
    }

    #[test]
    fn keen_mind_catalogs_grant_direction_knowledge() {
        let academy =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo/ruleset");
        for root in [ruleset_path("wands-wizards"), academy] {
            let ruleset = load_ruleset(&root).expect("W&W ruleset should load");
            let catalog = &ruleset.catalog;
            let feat = catalog
                .options
                .iter()
                .find(|option| option.id.as_str() == "ww.feat.keen-mind")
                .unwrap();
            assert_eq!(
                feat.effects,
                [AtomicEffect::AdjustAbility {
                    ability: ContentId::new("core.ability.intelligence").unwrap(),
                    amount: 1,
                    maximum: Some(20),
                }]
            );
            let feature = catalog
                .features
                .iter()
                .find(|feature| feature.id == feat.features[0])
                .unwrap();
            assert_eq!(
                feature.effects,
                [
                    AtomicEffect::KnowNorthAndDaylight,
                    AtomicEffect::RecallSeenScenes { days: 30 },
                ]
            );
            let direction = ruleset
                .sheet
                .sections
                .iter()
                .flat_map(|section| &section.fields)
                .find(|field| field.source == "knowledge.north_and_daylight")
                .unwrap();
            assert_eq!(direction.kind, storyforge_core::SheetFieldKind::Text);
        }
    }

    #[test]
    fn linguist_catalogs_grant_intelligence_and_language_choices() {
        let academy =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo/ruleset");
        for root in [ruleset_path("wands-wizards"), academy] {
            let ruleset = load_ruleset(&root).expect("W&W ruleset should load");
            let catalog = &ruleset.catalog;
            let feat = catalog
                .options
                .iter()
                .find(|option| option.id.as_str() == "ww.feat.linguist")
                .unwrap();
            assert_eq!(
                feat.effects,
                [AtomicEffect::AdjustAbility {
                    ability: ContentId::new("core.ability.intelligence").unwrap(),
                    amount: 1,
                    maximum: Some(20),
                }]
            );
            let category = catalog
                .creation_categories
                .iter()
                .find(|category| category.id.as_str() == "ww.category.linguist")
                .unwrap();
            assert_eq!(category.maximum, 3);
            for option_id in &category.options {
                let option = catalog.options.iter().find(|o| &o.id == option_id).unwrap();
                let [
                    AtomicEffect::GrantProficiency {
                        domain: ProficiencyDomain::Language,
                        id: language,
                    },
                ] = option.effects.as_slice()
                else {
                    panic!("expected one language proficiency");
                };
                assert!(option.prerequisites.contains(&RulePredicate::Not(Box::new(
                    RulePredicate::HasLanguageProficiency(language.clone())
                ))));
            }
        }
    }

    #[test]
    fn academy_linguist_requires_three_distinct_languages() {
        let academy =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo/ruleset");
        let ruleset = load_ruleset(&academy).unwrap();
        let data = &ruleset.catalog;
        let catalog = CreationCatalog {
            steps: &data.creation_steps,
            categories: &data.creation_categories,
            options: &data.options,
            abilities: &data.abilities,
            features: &data.features,
            ..CreationCatalog::default()
        };
        let step_index = catalog
            .steps
            .iter()
            .position(|step| step.id.as_str() == "ww.step.linguist")
            .unwrap();
        let mut draft = CharacterCreationState::new(42);
        draft.stage = CreationStage::Configured;
        assert!(!creation_step_is_available(
            &draft,
            &catalog.steps[step_index],
            &data.options,
            &data.features
        ));
        draft.draft.selections.insert(
            ContentId::new("ww.category.feat").unwrap(),
            vec![ContentId::new("ww.feat.linguist").unwrap()],
        );
        assert!(creation_step_is_available(
            &draft,
            &catalog.steps[step_index],
            &data.options,
            &data.features
        ));
        draft.configured_step = step_index;
        let category = ContentId::new("ww.category.linguist").unwrap();
        let choose = |id: &str| CreationCommand::ChooseConfiguredOption {
            category: category.clone(),
            option: ContentId::new(id).unwrap(),
        };
        let french = ContentId::new("ww.language.french").unwrap();
        for id in ["ww.linguist.french", "ww.linguist.latin"] {
            let events = handle_creation_command_with_catalog(&draft, &choose(id), catalog);
            assert!(matches!(
                events.as_slice(),
                [CreationEvent::ConfiguredOptionSelected { .. }]
            ));
            apply_creation_events(&mut draft, &events);
        }
        assert!(storyforge_core::creation_predicate_matches(
            &draft,
            &RulePredicate::HasLanguageProficiency(french),
            &data.options,
            &data.features
        ));
        assert!(matches!(
            handle_creation_command_with_catalog(&draft, &choose("ww.linguist.french"), catalog)
                .as_slice(),
            [CreationEvent::CreationRejected { .. }]
        ));
        assert!(matches!(
            handle_creation_command_with_catalog(&draft, &CreationCommand::AdvanceStage, catalog)
                .as_slice(),
            [CreationEvent::CreationRejected { .. }]
        ));
        let events =
            handle_creation_command_with_catalog(&draft, &choose("ww.linguist.german"), catalog);
        apply_creation_events(&mut draft, &events);
        assert!(matches!(
            handle_creation_command_with_catalog(&draft, &CreationCommand::AdvanceStage, catalog)
                .as_slice(),
            [CreationEvent::ConfiguredStepChanged { .. }]
        ));
    }

    #[test]
    fn academy_skilled_requires_three_distinct_choices_and_clears_them_when_removed() {
        let root =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo/ruleset");
        let ruleset = load_ruleset(&root).expect("Academy ruleset should load");
        let data = &ruleset.catalog;
        let catalog = CreationCatalog {
            steps: &data.creation_steps,
            categories: &data.creation_categories,
            options: &data.options,
            abilities: &data.abilities,
            features: &data.features,
            ..CreationCatalog::default()
        };
        let step_index = catalog
            .steps
            .iter()
            .position(|step| step.id.as_str() == "ww.step.skilled")
            .unwrap();
        let mut draft = CharacterCreationState::new(42);
        draft.stage = CreationStage::Configured;
        assert!(!creation_step_is_available(
            &draft,
            &catalog.steps[step_index],
            &data.options,
            &data.features
        ));
        draft.draft.selections.insert(
            ContentId::new("ww.category.feat").unwrap(),
            vec![ContentId::new("ww.feat.skilled").unwrap()],
        );
        assert!(creation_step_is_available(
            &draft,
            &catalog.steps[step_index],
            &data.options,
            &data.features
        ));
        draft.configured_step = step_index;
        let category = ContentId::new("ww.category.skilled").unwrap();
        let choose = |id: &str| CreationCommand::ChooseConfiguredOption {
            category: category.clone(),
            option: ContentId::new(id).unwrap(),
        };
        for id in ["ww.skilled.acrobatics", "ww.skilled.tool-art-tools"] {
            let events = handle_creation_command_with_catalog(&draft, &choose(id), catalog);
            assert!(matches!(
                events.as_slice(),
                [CreationEvent::ConfiguredOptionSelected { .. }]
            ));
            apply_creation_events(&mut draft, &events);
        }
        assert!(matches!(
            handle_creation_command_with_catalog(&draft, &CreationCommand::AdvanceStage, catalog)
                .as_slice(),
            [CreationEvent::CreationRejected { .. }]
        ));
        assert!(matches!(
            handle_creation_command_with_catalog(&draft, &choose("ww.skilled.acrobatics"), catalog)
                .as_slice(),
            [CreationEvent::CreationRejected { .. }]
        ));
        let events = handle_creation_command_with_catalog(
            &draft,
            &choose("ww.skilled.tool-broomstick"),
            catalog,
        );
        apply_creation_events(&mut draft, &events);
        assert!(matches!(
            handle_creation_command_with_catalog(&draft, &CreationCommand::AdvanceStage, catalog)
                .as_slice(),
            [CreationEvent::ConfiguredStepChanged { .. }]
        ));
        draft.configured_step = catalog
            .steps
            .iter()
            .position(|step| step.id.as_str() == "ww.step.feat")
            .unwrap();
        let events = handle_creation_command_with_catalog(
            &draft,
            &CreationCommand::ChooseConfiguredOption {
                category: ContentId::new("ww.category.feat").unwrap(),
                option: ContentId::new("ww.feat.veela-charm").unwrap(),
            },
            catalog,
        );
        apply_creation_events(&mut draft, &events);
        // Changing the feat hides the step and removes its previous choices.
        assert!(
            draft
                .draft
                .selections
                .get(&category)
                .is_none_or(Vec::is_empty)
        );
    }

    #[test]
    fn academy_veela_skill_step_is_gated_and_excludes_existing_proficiency() {
        let root =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo/ruleset");
        let ruleset = load_ruleset(&root).expect("Academy ruleset should load");
        let feat = ContentId::new("ww.feat.veela-charm").unwrap();
        let step = ruleset
            .catalog
            .creation_steps
            .iter()
            .find(|step| step.id.as_str() == "ww.step.veela-charm-skill")
            .expect("Academy creation should define the gated skill step");
        let skill_step_index = ruleset
            .catalog
            .creation_steps
            .iter()
            .position(|step| step.id.as_str() == "ww.step.skills")
            .expect("the Casting Style skill step should exist");
        let veela_step_index = ruleset
            .catalog
            .creation_steps
            .iter()
            .position(|candidate| candidate.id == step.id)
            .expect("the gated Veela step should exist");
        assert!(veela_step_index > skill_step_index);
        assert_eq!(step.prerequisites, [RulePredicate::HasOption(feat.clone())]);

        let mut creation = CharacterCreationState::new(0);
        assert!(!creation_step_is_available(
            &creation,
            step,
            &ruleset.catalog.options,
            &ruleset.catalog.features
        ));
        creation
            .draft
            .selections
            .insert(ContentId::new("ww.category.feat").unwrap(), vec![feat]);
        assert!(creation_step_is_available(
            &creation,
            step,
            &ruleset.catalog.options,
            &ruleset.catalog.features
        ));

        creation.draft.selections.insert(
            ContentId::new("ww.category.skills").unwrap(),
            vec![ContentId::new("ww.training.persuasion").unwrap()],
        );
        let persuasion = ruleset
            .catalog
            .options
            .iter()
            .find(|option| option.id.as_str() == "ww.veela-charm-skill.persuasion")
            .expect("Persuasion should be a Veela skill option");
        assert!(!creation_predicate_matches(
            &creation,
            &persuasion.prerequisites[0],
            &ruleset.catalog.options,
            &ruleset.catalog.features
        ));
    }

    #[test]
    fn spell_deflection_effect_requires_positive_cost_range_and_atomic_feature() {
        let mut ruleset = load_ruleset(&ruleset_path("wands-wizards")).unwrap();
        ruleset.catalog.features[0].effects = vec![AtomicEffect::DeflectIncomingSpell {
            sorcery_points_per_spell_level: 2,
            redirection_range_feet: 10,
        }];
        assert!(validate_ruleset(&ruleset).iter().all(|diagnostic| {
            diagnostic.code != "ruleset.invalid-spell-deflection"
                && diagnostic.code != "ruleset.invalid-passive-feature-effect"
        }));

        ruleset.catalog.features[0].effects = vec![AtomicEffect::DeflectIncomingSpell {
            sorcery_points_per_spell_level: 0,
            redirection_range_feet: 0,
        }];
        assert!(
            validate_ruleset(&ruleset)
                .iter()
                .any(|diagnostic| diagnostic.code == "ruleset.invalid-spell-deflection")
        );

        ruleset.catalog.options[0].effects = vec![AtomicEffect::DeflectIncomingSpell {
            sorcery_points_per_spell_level: 2,
            redirection_range_feet: 10,
        }];
        assert!(
            validate_ruleset(&ruleset)
                .iter()
                .any(|diagnostic| diagnostic.code == "ruleset.invalid-passive-feature-effect")
        );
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
    fn fighter_multiclass_defense_requires_a_valid_feature_bonus() {
        let mut ruleset = load_ruleset(&ruleset_path("dnd-5e-2014-srd")).unwrap();
        let feature = ruleset
            .catalog
            .features
            .iter_mut()
            .find(|feature| feature.id.as_str() == "srd2014.feature.fighter.defense")
            .unwrap();
        let AtomicEffect::ArmorClassBonusWhileEquipped { bonus, .. } = &mut feature.effects[0]
        else {
            panic!("Defense must use the equipped armor bonus");
        };
        *bonus = 0;
        assert!(
            validate_ruleset(&ruleset).iter().any(|diagnostic| {
                diagnostic.code == "ruleset.invalid-equipped-armor-class-bonus"
            })
        );
        let effect = AtomicEffect::ArmorClassBonusWhileEquipped {
            item_tag: ContentId::new("srd2014.item-tag.armor").unwrap(),
            bonus: 1,
        };
        ruleset.catalog.options[0].effects.push(effect);
        assert!(
            validate_ruleset(&ruleset).iter().any(|diagnostic| {
                diagnostic.code == "ruleset.invalid-equipped-armor-class-bonus"
            })
        );
    }

    #[test]
    fn light_melee_profiles_alone_are_eligible_for_the_offhand() {
        let mut ruleset = load_ruleset(&ruleset_path("dnd-5e-2014-srd")).unwrap();
        let light = ContentId::new("srd2014.item.shortsword").unwrap();
        let ranged = ContentId::new("srd2014.item.shortbow").unwrap();
        let heavy = ContentId::new("srd2014.item.greatsword").unwrap();
        ruleset
            .catalog
            .items
            .iter_mut()
            .find(|item| item.id == ranged)
            .unwrap()
            .weapon_profile
            .as_mut()
            .unwrap()
            .light = true;
        let rules = ruleset.inventory_rules().unwrap();
        assert!(rules.is_offhand_eligible(&light));
        assert!(!rules.is_offhand_eligible(&ranged));
        assert!(!rules.is_offhand_eligible(&heavy));
    }

    #[test]
    fn srd_2014_heavy_armor_checks_strength_and_feature_exemptions() {
        for root in [
            ruleset_path("dnd-5e-2014-srd"),
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/srd-2014-wizard/ruleset"),
        ] {
            let mut ruleset = load_ruleset(&root).unwrap();
            let id = |value: &str| ContentId::new(value).unwrap();
            let exemption = id("test.feature.armor-speed");
            ruleset
                .catalog
                .features
                .push(storyforge_core::FeatureDefinition {
                    id: exemption.clone(),
                    title: "Armor speed".to_owned(),
                    description: String::new(),
                    prerequisites: vec![],
                    effects: vec![AtomicEffect::IgnoreArmorStrengthSpeedPenalty],
                });
            let rules = ruleset.inventory_rules().unwrap();
            for (name, base, minimum) in [
                ("ring-mail", 14, None),
                ("chain-mail", 16, Some(13)),
                ("splint", 17, Some(15)),
                ("plate", 18, Some(15)),
            ] {
                let item_id = id(&format!("srd2014.item.{name}"));
                let item = ruleset
                    .catalog
                    .items
                    .iter()
                    .find(|item| item.id == item_id)
                    .unwrap();
                assert_eq!(
                    item.armor_proficiency,
                    Some(id("srd2014.proficiency.heavy-armor"))
                );
                assert_eq!(
                    item.equipped_skill_disadvantage,
                    Some(id("srd2014.skill.stealth"))
                );
                assert_eq!(
                    item.armor_strength_requirement
                        .as_ref()
                        .map(|r| r.minimum_score),
                    minimum
                );
                let mut inventory = storyforge_core::Inventory::new(1);
                let instance = inventory
                    .add_unique_item(
                        item_id,
                        None,
                        storyforge_core::ItemQuality::Standard,
                        None,
                        &rules,
                    )
                    .unwrap();
                let mut equipment = storyforge_core::Equipment::default();
                equipment.equip(&inventory, instance, &rules).unwrap();
                for strength in [12, 13, 14, 15] {
                    let mut character = CharacterAggregate::new(
                        ruleset.manifest.id.clone(),
                        ruleset.fingerprint.clone(),
                    );
                    character
                        .abilities
                        .insert(id("core.ability.strength"), strength);
                    character.abilities.insert(id("core.ability.dexterity"), 18);
                    let values = |character: &CharacterAggregate| {
                        storyforge_core::derive_character_with_equipment(
                            character,
                            &ruleset.catalog,
                            &inventory,
                            &equipment,
                        )
                        .unwrap()
                        .values
                    };
                    let derived = values(&character);
                    assert_eq!(derived[&id("core.derived.armor_class")], base);
                    assert_eq!(
                        derived[&id("core.derived.speed")],
                        if minimum.is_some_and(|score| strength < score) {
                            20
                        } else {
                            30
                        }
                    );
                    character.features.insert(exemption.clone());
                    assert_eq!(values(&character)[&id("core.derived.speed")], 30);
                }
            }
        }
    }

    #[test]
    fn validation_should_reject_invalid_armor_speed_requirements() {
        let mut ruleset = load_ruleset(&ruleset_path("dnd-5e-2014-srd")).unwrap();
        let plate = ruleset
            .catalog
            .items
            .iter_mut()
            .find(|item| item.id.as_str() == "srd2014.item.plate")
            .unwrap();
        let requirement = plate.armor_strength_requirement.as_mut().unwrap();
        requirement.speed_penalty_feet = 0;
        requirement.ability = ContentId::new("test.ability.missing").unwrap();
        assert!(
            validate_ruleset(&ruleset)
                .iter()
                .any(|diagnostic| diagnostic.code == "ruleset.invalid-armor-strength-requirement")
        );
    }

    #[test]
    fn srd_2014_medium_armor_caps_dexterity_and_marks_stealth_penalties() {
        for root in [
            ruleset_path("dnd-5e-2014-srd"),
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/srd-2014-wizard/ruleset"),
        ] {
            let ruleset = load_ruleset(&root).unwrap();
            let id = |value: &str| ContentId::new(value).unwrap();
            let rules = ruleset.inventory_rules().unwrap();
            for (name, base, stealth) in [
                ("hide-armor", 12, false),
                ("chain-shirt", 13, false),
                ("scale-mail", 14, true),
                ("breastplate", 14, false),
                ("half-plate", 15, true),
            ] {
                let item_id = id(&format!("srd2014.item.{name}"));
                let item = ruleset
                    .catalog
                    .items
                    .iter()
                    .find(|item| item.id == item_id)
                    .unwrap();
                assert_eq!(
                    item.armor_proficiency,
                    Some(id("srd2014.proficiency.medium-armor"))
                );
                assert_eq!(
                    item.equipped_skill_disadvantage,
                    stealth.then(|| id("srd2014.skill.stealth"))
                );
                let mut inventory = storyforge_core::Inventory::new(1);
                let instance = inventory
                    .add_unique_item(
                        item_id,
                        None,
                        storyforge_core::ItemQuality::Standard,
                        None,
                        &rules,
                    )
                    .unwrap();
                let mut equipment = storyforge_core::Equipment::default();
                equipment.equip(&inventory, instance, &rules).unwrap();
                for (score, modifier) in [(8, -1), (10, 0), (14, 2), (18, 2)] {
                    let mut character = CharacterAggregate::new(
                        ruleset.manifest.id.clone(),
                        ruleset.fingerprint.clone(),
                    );
                    character
                        .abilities
                        .insert(id("core.ability.dexterity"), score);
                    let ac = storyforge_core::derive_character_with_equipment(
                        &character,
                        &ruleset.catalog,
                        &inventory,
                        &equipment,
                    )
                    .unwrap()
                    .values[&id("core.derived.armor_class")];
                    assert_eq!(ac, base + modifier, "{name} with Dexterity {score}");
                }
            }
        }
    }

    #[test]
    fn srd_2014_light_armor_profiles_validate_stealth_disadvantage() {
        for root in [
            ruleset_path("dnd-5e-2014-srd"),
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/srd-2014-wizard/ruleset"),
        ] {
            let mut ruleset = load_ruleset(&root).unwrap();
            let id = |value: &str| ContentId::new(value).unwrap();
            for (name, bonus) in [("padded-armor", 1), ("studded-leather", 2)] {
                let item = ruleset
                    .catalog
                    .items
                    .iter()
                    .find(|item| item.id == id(&format!("srd2014.item.{name}")))
                    .unwrap();
                assert_eq!(
                    item.armor_proficiency,
                    Some(id("srd2014.proficiency.light-armor"))
                );
                assert_eq!(
                    item.modifiers[&id("core.derived.armor_class")],
                    [RuleFormula::Constant(bonus)]
                );
                assert_eq!(
                    item.equipped_skill_disadvantage,
                    (name == "padded-armor").then(|| id("srd2014.skill.stealth"))
                );
            }
            let padded = ruleset
                .catalog
                .items
                .iter_mut()
                .find(|item| item.id == id("srd2014.item.padded-armor"))
                .unwrap();
            padded.equipped_skill_disadvantage = Some(id("test.skill.missing"));
            assert!(
                validate_ruleset(&ruleset)
                    .iter()
                    .any(|diagnostic| diagnostic.code
                        == "ruleset.invalid-equipped-skill-disadvantage")
            );
        }
    }

    #[test]
    fn srd_2014_leather_armor_activates_defense_only_while_worn() {
        for root in [
            ruleset_path("dnd-5e-2014-srd"),
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/srd-2014-wizard/ruleset"),
        ] {
            let ruleset = load_ruleset(&root).unwrap();
            let id = |value| ContentId::new(value).unwrap();
            let leather = ruleset
                .catalog
                .items
                .iter()
                .find(|item| item.id == id("srd2014.item.leather-armor"))
                .unwrap();
            assert_eq!(
                leather.armor_proficiency,
                Some(id("srd2014.proficiency.light-armor"))
            );
            let mut character =
                CharacterAggregate::new(ruleset.manifest.id.clone(), ruleset.fingerprint.clone());
            character.abilities.insert(id("core.ability.dexterity"), 14);
            character
                .features
                .insert(id("srd2014.feature.fighter.defense"));
            let rules = ruleset.inventory_rules().unwrap();
            let mut inventory = storyforge_core::Inventory::new(2);
            let armor = inventory
                .add_unique_item(
                    leather.id.clone(),
                    None,
                    storyforge_core::ItemQuality::Standard,
                    None,
                    &rules,
                )
                .unwrap();
            let shield = inventory
                .add_unique_item(
                    id("srd2014.item.shield"),
                    None,
                    storyforge_core::ItemQuality::Standard,
                    None,
                    &rules,
                )
                .unwrap();
            let mut equipment = storyforge_core::Equipment::default();
            let ac = |equipment: &storyforge_core::Equipment| {
                storyforge_core::derive_character_with_equipment(
                    &character,
                    &ruleset.catalog,
                    &inventory,
                    equipment,
                )
                .unwrap()
                .values[&id("core.derived.armor_class")]
            };
            assert_eq!(ac(&equipment), 12);
            equipment.equip(&inventory, shield, &rules).unwrap();
            assert_eq!(ac(&equipment), 14);
            equipment.equip(&inventory, armor, &rules).unwrap();
            assert_eq!(ac(&equipment), 16);
            equipment.unequip(armor).unwrap();
            assert_eq!(ac(&equipment), 14);
        }
    }

    #[test]
    fn srd_2014_shield_and_two_handed_profiles_are_consistent() {
        for root in [
            ruleset_path("dnd-5e-2014-srd"),
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/srd-2014-wizard/ruleset"),
        ] {
            let mut ruleset = load_ruleset(&root).unwrap();
            let rules = ruleset.inventory_rules().unwrap();
            let id = |value| ContentId::new(value).unwrap();
            assert!(rules.is_two_handed(&id("srd2014.item.greatsword")));
            assert!(rules.is_two_handed(&id("srd2014.item.shortbow")));
            assert!(!rules.is_two_handed(&id("srd2014.item.longsword")));
            let shield = ruleset
                .catalog
                .items
                .iter()
                .find(|item| item.id == id("srd2014.item.shield"))
                .unwrap();
            assert_eq!(
                shield.inventory.as_ref().unwrap().equipment_slot,
                Some(storyforge_core::EquipmentSlot::Shield)
            );
            assert_eq!(
                shield.armor_proficiency,
                Some(id("srd2014.proficiency.shields"))
            );
            assert!(
                shield
                    .inventory
                    .as_ref()
                    .unwrap()
                    .equipment_requirements
                    .is_empty()
            );
            assert_eq!(
                shield.modifiers[&id("core.derived.armor_class")],
                [RuleFormula::Constant(2)]
            );
            ruleset
                .catalog
                .items
                .iter_mut()
                .find(|item| item.id == id("srd2014.item.greatsword"))
                .unwrap()
                .weapon_profile
                .as_mut()
                .unwrap()
                .light = true;
            assert!(
                validate_ruleset(&ruleset)
                    .iter()
                    .any(|diagnostic| diagnostic.code == "ruleset.invalid-item-weapon-profile")
            );
        }
    }

    #[test]
    fn dueling_requires_a_valid_feature_bonus_and_qualifying_item() {
        let mut ruleset = load_ruleset(&ruleset_path("dnd-5e-2014-srd")).unwrap();
        let feature = ruleset
            .catalog
            .features
            .iter_mut()
            .find(|feature| feature.id.as_str() == "srd2014.feature.fighter.dueling")
            .unwrap();
        let AtomicEffect::WeaponDamageBonusWhileSoleWeaponEquipped { item_tag, bonus } =
            &mut feature.effects[0]
        else {
            panic!("Dueling must use the equipped weapon bonus");
        };
        assert!(
            ruleset
                .catalog
                .items
                .iter()
                .any(|item| { item.tags.contains(item_tag) && item.weapon_profile.is_some() })
        );
        *bonus = 0;
        assert!(validate_ruleset(&ruleset).iter().any(|diagnostic| {
            diagnostic.code == "ruleset.invalid-equipped-weapon-damage-bonus"
        }));
    }

    #[test]
    fn archery_requires_a_valid_feature_bonus_and_ranged_profile() {
        let mut ruleset = load_ruleset(&ruleset_path("dnd-5e-2014-srd")).unwrap();
        let feature = ruleset
            .catalog
            .features
            .iter_mut()
            .find(|feature| feature.id.as_str() == "srd2014.feature.fighter.archery")
            .unwrap();
        let AtomicEffect::WeaponAttackBonusWhileEquipped { item_tag, bonus } =
            &mut feature.effects[0]
        else {
            panic!("Archery must use the equipped weapon attack bonus");
        };
        assert!(ruleset.catalog.items.iter().any(|item| {
            item.tags.contains(item_tag)
                && item
                    .weapon_profile
                    .as_ref()
                    .is_some_and(|profile| profile.normal_range_feet == Some(80))
        }));
        *bonus = 0;
        assert!(validate_ruleset(&ruleset).iter().any(|diagnostic| {
            diagnostic.code == "ruleset.invalid-equipped-weapon-attack-bonus"
        }));
        ruleset
            .catalog
            .items
            .iter_mut()
            .find(|item| item.id.as_str() == "srd2014.item.shortbow")
            .unwrap()
            .weapon_profile
            .as_mut()
            .unwrap()
            .normal_range_feet = Some(321);
        assert!(
            validate_ruleset(&ruleset)
                .iter()
                .any(|diagnostic| { diagnostic.code == "ruleset.invalid-item-weapon-profile" })
        );
    }

    #[test]
    fn great_weapon_fighting_requires_a_valid_tagged_profile_and_threshold() {
        let mut ruleset = load_ruleset(&ruleset_path("dnd-5e-2014-srd")).unwrap();
        let feature = ruleset
            .catalog
            .features
            .iter_mut()
            .find(|feature| feature.id.as_str() == "srd2014.feature.fighter.great-weapon-fighting")
            .unwrap();
        let AtomicEffect::RerollLowWeaponDamageDiceWhileEquipped { item_tag, maximum } =
            &mut feature.effects[0]
        else {
            panic!("Great Weapon Fighting must use a tagged damage reroll");
        };
        assert!(ruleset.catalog.items.iter().any(|item| {
            item.tags.contains(item_tag)
                && item.weapon_profile.as_ref().is_some_and(|profile| {
                    profile.damage_dice == [DiceGroup { count: 2, sides: 6 }]
                })
        }));
        *maximum = 0;
        assert!(validate_ruleset(&ruleset).iter().any(|diagnostic| {
            diagnostic.code == "ruleset.invalid-equipped-weapon-damage-reroll"
        }));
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
    fn protego_reaction_triggers_are_declared_and_require_a_self_condition_effect() {
        let roots = [
            ruleset_path("wands-wizards"),
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo/ruleset"),
        ];
        for root in roots {
            let ruleset = load_ruleset(&root).expect("W&W pack should load");
            for id in ["ww.spell.protego", "ww.spell.protego-maxima"] {
                let spell = ruleset
                    .catalog
                    .spells
                    .iter()
                    .find(|spell| spell.id.as_str() == id)
                    .expect("Protego spell should exist");
                assert_eq!(
                    spell.casting.reaction_trigger,
                    Some(SpellReactionTrigger::WhenHitByAttack)
                );
                assert_eq!(spell.casting.targets, SpellTargets::SelfOnly);
                assert!(
                    spell
                        .effects
                        .iter()
                        .any(|effect| matches!(effect, SpellEffect::ApplyCondition { .. }))
                );
            }
        }

        let mut ruleset =
            load_ruleset(&ruleset_path("wands-wizards")).expect("W&W pack should load");
        let protego = ruleset
            .catalog
            .spells
            .iter_mut()
            .find(|spell| spell.id.as_str() == "ww.spell.protego")
            .expect("Protego should exist");
        protego.casting.targets = SpellTargets::OpponentWithin { feet: 30 };

        assert!(validate_ruleset(&ruleset).iter().any(|diagnostic| {
            diagnostic.code == "ruleset.invalid-spell-reaction"
                && diagnostic.message.contains("ww.spell.protego")
        }));

        let protego = ruleset
            .catalog
            .spells
            .iter_mut()
            .find(|spell| spell.id.as_str() == "ww.spell.protego")
            .expect("Protego should exist");
        protego.casting.targets = SpellTargets::SelfOnly;
        protego.effects = vec![SpellEffect::PointWandNorth];

        assert!(validate_ruleset(&ruleset).iter().any(|diagnostic| {
            diagnostic.code == "ruleset.invalid-spell-reaction"
                && diagnostic.message.contains("ww.spell.protego")
        }));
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
    fn ruleset_validation_rejects_invalid_movement_trigger_references_and_damage() {
        let mut ruleset =
            load_ruleset(&ruleset_path("wands-wizards")).expect("W&W ruleset should load");
        let condition = ruleset
            .catalog
            .conditions
            .iter_mut()
            .find(|condition| condition.id.as_str() == "ww.condition.locomotor-mortis")
            .expect("Locomotor Mortis should be configured");
        let trigger = condition
            .movement_trigger
            .as_mut()
            .expect("Locomotor Mortis should configure its movement trigger");
        trigger.condition_on_failure =
            ContentId::new("ww.condition.missing-prone").expect("valid missing condition ID");
        trigger.damage_on_failure.dice[0].count = 0;

        let diagnostics = validate_ruleset(&ruleset);
        assert!(diagnostics.iter().any(|diagnostic| {
            diagnostic.code == "ruleset.invalid-condition"
                && diagnostic.message.contains("ww.condition.locomotor-mortis")
        }));
    }

    #[test]
    fn ruleset_validation_rejects_invalid_spell_delay_thresholds() {
        let mut ruleset =
            load_ruleset(&ruleset_path("wands-wizards")).expect("W&W ruleset should load");
        let condition = ruleset
            .catalog
            .conditions
            .iter_mut()
            .find(|condition| condition.id.as_str() == "ww.condition.impedimenta")
            .expect("Impedimenta should configure a condition");
        condition
            .tags
            .retain(|tag| !matches!(tag, storyforge_core::ConditionTag::DelayActionSpell { .. }));
        condition
            .tags
            .push(storyforge_core::ConditionTag::DelayActionSpell { minimum_roll: 0 });
        let diagnostics = validate_ruleset(&ruleset);
        assert!(diagnostics.iter().any(|diagnostic| {
            diagnostic.code == "ruleset.invalid-condition"
                && diagnostic.message.contains("ww.condition.impedimenta")
        }));
    }

    #[test]
    fn ruleset_validation_rejects_invalid_light_profiles() {
        let mut ruleset =
            load_ruleset(&ruleset_path("wands-wizards")).expect("W&W ruleset should load");
        let light = ruleset
            .catalog
            .conditions
            .iter_mut()
            .find(|condition| condition.id.as_str() == "ww.condition.lumos")
            .expect("Lumos should configure a light condition");
        light.tags.push(storyforge_core::ConditionTag::EmitsLight {
            bright_cone_feet: 0,
            dim_extension_feet: 10,
        });
        let diagnostics = validate_ruleset(&ruleset);
        assert!(diagnostics.iter().any(|diagnostic| {
            diagnostic.code == "ruleset.invalid-condition"
                && diagnostic.message.contains("ww.condition.lumos")
        }));
    }

    #[test]
    fn ruleset_validation_rejects_incomplete_grapple_contest_conditions() {
        let mut ruleset =
            load_ruleset(&ruleset_path("wands-wizards")).expect("W&W ruleset should load");
        let grappled = ruleset
            .catalog
            .conditions
            .iter_mut()
            .find(|condition| condition.id.as_str() == "ww.condition.grappled")
            .expect("Grappled should be configured");
        grappled
            .tags
            .retain(|tag| *tag != storyforge_core::ConditionTag::ActionRemovable);

        let diagnostics = validate_ruleset(&ruleset);

        assert!(diagnostics.iter().any(|diagnostic| {
            diagnostic.code == "ruleset.invalid-condition"
                && diagnostic.message.contains("ww.condition.grappled")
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
        paralyzed.auto_fail_saves = vec![strength.clone(), strength.clone()];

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
        let diffindo = ruleset
            .catalog
            .spells
            .iter_mut()
            .find(|spell| spell.id.as_str() == "ww.spell.diffindo")
            .expect("Diffindo should exist");
        if let SpellTargets::VisibleCreatureWithinSizeBySlot {
            base_slot_level, ..
        } = &mut diffindo.casting.targets
        {
            *base_slot_level = 2;
        } else {
            panic!("Diffindo should define a slot-based creature-size limit");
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
        assert!(diagnostics.iter().any(|diagnostic| {
            diagnostic.code == "ruleset.invalid-spell-target-upcast"
                && diagnostic.message.contains("ww.spell.diffindo")
        }));

        {
            let paralyzed = ruleset
                .catalog
                .conditions
                .iter_mut()
                .find(|condition| condition.id.as_str() == "ww.condition.petrificus-paralyzed")
                .expect("the paralyzed condition should exist");
            paralyzed.auto_fail_saves = vec![ContentId::new("core.ability.missing").unwrap()];
        }
        assert!(validate_ruleset(&ruleset).iter().any(|diagnostic| {
            diagnostic.code == "ruleset.invalid-condition"
                && diagnostic
                    .message
                    .contains("ww.condition.petrificus-paralyzed")
        }));
        {
            let paralyzed = ruleset
                .catalog
                .conditions
                .iter_mut()
                .find(|condition| condition.id.as_str() == "ww.condition.petrificus-paralyzed")
                .expect("the paralyzed condition should exist");
            paralyzed.auto_fail_saves = vec![strength];
            paralyzed
                .saving_throw_modifiers
                .insert(ContentId::new("core.ability.missing").unwrap(), -2);
        }
        assert!(validate_ruleset(&ruleset).iter().any(|diagnostic| {
            diagnostic.code == "ruleset.invalid-condition"
                && diagnostic
                    .message
                    .contains("ww.condition.petrificus-paralyzed")
        }));
    }

    #[test]
    fn impedimenta_uses_typed_save_ac_and_speed_effects_in_both_wands_packs() {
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
                .find(|spell| spell.id.as_str() == "ww.spell.impedimenta")
                .expect("W&W pack should include Impedimenta");
            assert_eq!(spell.level, 3);
            assert_eq!(spell.school, "Jinxes");
            assert_eq!(
                spell.casting.targets,
                SpellTargets::VisibleCreatureWithin { feet: 60 }
            );
            assert!(matches!(
                spell.effects.as_slice(),
                [SpellEffect::SavingThrow {
                    ability: save_ability,
                    on_success,
                    on_failure,
                    half_damage_on_success: false,
                    upcast,
                }] if save_ability.as_str() == "core.ability.wisdom"
                    && on_success.is_empty()
                    && on_failure.iter().any(|effect| matches!(
                        effect,
                        SpellEffect::ApplyCondition {
                            condition,
                            rounds: 10,
                            ends_on_save: Some(recovery_ability),
                            save_timing: storyforge_core::ConditionSaveTiming::EndOfTurn,
                            ..
                        } if condition.as_str() == "ww.condition.impedimenta"
                            && recovery_ability.as_str() == "core.ability.wisdom"
                    ))
                    && upcast.is_empty()
                    && save_ability.as_str() == "core.ability.wisdom"
            ));
            let condition = ruleset
                .catalog
                .conditions
                .iter()
                .find(|condition| condition.id.as_str() == "ww.condition.impedimenta")
                .expect("Impedimenta should define its active condition");
            assert_eq!(condition.armor_class_modifier, Some(-2));
            assert_eq!(
                condition
                    .saving_throw_modifiers
                    .get(&ContentId::new("core.ability.dexterity").unwrap()),
                Some(&-2)
            );
            assert_eq!(
                condition.movement_restriction,
                Some(storyforge_core::MovementRestriction::Halved)
            );
            assert!(
                condition
                    .tags
                    .contains(&storyforge_core::ConditionTag::PreventsReactions)
            );
            assert!(
                condition
                    .tags
                    .contains(&storyforge_core::ConditionTag::DelayActionSpell {
                        minimum_roll: 11,
                    })
            );
            assert!(spell.description.contains("d20 roll of 11 or higher"));
        }
    }

    #[test]
    fn infirma_cerebra_uses_a_typed_one_save_d4_penalty_in_both_wands_packs() {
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
                .find(|spell| spell.id.as_str() == "ww.spell.infirma-cerebra")
                .expect("W&W pack should include Infirma Cerebra");
            assert_eq!(spell.level, 0);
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
                panic!("Infirma Cerebra should have one ranged spell attack")
            };
            assert!(matches!(
                on_hit.as_slice(),
                [
                    SpellEffect::Damage { dice, damage_type, .. },
                    SpellEffect::ApplyCondition { condition, rounds: 2, .. }
                ] if dice == &[DiceGroup { count: 1, sides: 6 }]
                    && damage_type.as_str() == "ww.damage.psychic"
                    && condition.as_str() == "ww.condition.infirma-cerebra"
            ));
            assert_eq!(
                on_hit_cantrip_scaling
                    .iter()
                    .map(|scale| scale.character_level)
                    .collect::<Vec<_>>(),
                [5, 11, 17]
            );
            assert!(on_hit_upcast.is_empty());
            let condition = ruleset
                .catalog
                .conditions
                .iter()
                .find(|condition| condition.id.as_str() == "ww.condition.infirma-cerebra")
                .expect("Infirma Cerebra should define its active condition");
            assert_eq!(
                condition.tags,
                [storyforge_core::ConditionTag::SavingThrowPenaltyDie { sides: 4 }]
            );
            assert!(spell.description.contains("first modeled save"));
        }
    }

    #[test]
    fn obscuro_models_its_blindfold_and_action_removal_in_both_wands_packs() {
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
                .find(|spell| spell.id.as_str() == "ww.spell.obscuro")
                .expect("W&W pack should include Obscuro");
            assert_eq!(spell.level, 1);
            assert_eq!(spell.school, "Transfiguration");
            assert_eq!(
                spell.casting.targets,
                SpellTargets::VisibleCreatureWithin { feet: 60 }
            );
            assert!(matches!(
                spell.effects.as_slice(),
                [SpellEffect::SavingThrow {
                    ability,
                    on_success,
                    on_failure,
                    half_damage_on_success: false,
                    ..
                }] if ability.as_str() == "core.ability.dexterity"
                    && on_success.is_empty()
                    && matches!(
                        on_failure.as_slice(),
                        [SpellEffect::ApplyCondition {
                            condition,
                            rounds: 10,
                            ..
                        }] if condition.as_str() == "ww.condition.obscuro"
                    )
            ));
            assert!(spell.ritual);
            assert!(ruleset.catalog.magic_profiles.iter().all(|profile| {
                profile.spell_grants.iter().any(|grant| {
                    grant
                        .spells
                        .iter()
                        .any(|spell| spell.as_str() == "ww.spell.obscuro")
                })
            }));
            let condition = ruleset
                .catalog
                .conditions
                .iter()
                .find(|condition| condition.id.as_str() == "ww.condition.obscuro")
                .expect("Obscuro should define its blindfold condition");
            assert_eq!(
                condition.tags,
                [
                    storyforge_core::ConditionTag::Blinded,
                    storyforge_core::ConditionTag::ActionRemovable,
                    storyforge_core::ConditionTag::UntilDispelled,
                ]
            );
            for id in [
                "ww.condition.conjunctivia",
                "ww.condition.melofors",
                "ww.condition.obscuro",
            ] {
                let condition = ruleset
                    .catalog
                    .conditions
                    .iter()
                    .find(|condition| condition.id.as_str() == id)
                    .expect("W&W blindness spell should define its active condition");
                assert!(
                    condition
                        .tags
                        .contains(&storyforge_core::ConditionTag::Blinded)
                );
            }
            assert_eq!(
                condition.attack_rolls_against,
                Some(storyforge_core::RollMode::Advantage)
            );
            assert_eq!(
                condition.attack_rolls_by,
                Some(storyforge_core::RollMode::Disadvantage)
            );
        }
    }

    #[test]
    fn colloshoo_models_shoe_targeting_margin_prone_and_escape_in_both_wands_packs() {
        let roots = [
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../rulesets/wands-wizards"),
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo/ruleset"),
        ];
        for root in roots {
            let ruleset = load_ruleset(&root).expect("W&W ruleset should load");
            let spell = ruleset
                .catalog
                .spells
                .iter()
                .find(|spell| spell.id.as_str() == "ww.spell.colloshoo")
                .expect("W&W pack should include Colloshoo");
            assert_eq!(spell.level, 1);
            assert_eq!(spell.school, "Jinxes");
            assert!(spell.casting.concentration);
            assert_eq!(
                spell.casting.targets,
                SpellTargets::VisibleCreatureWearingShoesWithin { feet: 90 }
            );
            assert!(matches!(
                spell.effects.as_slice(),
                [SpellEffect::SavingThrow {
                    ability,
                    on_success,
                    on_failure,
                    half_damage_on_success: false,
                    ..
                }] if ability.as_str() == "core.ability.dexterity"
                    && on_success.is_empty()
                    && matches!(
                        on_failure.as_slice(),
                        [
                            SpellEffect::ApplyCondition {
                                condition: restrained,
                                rounds: 10,
                                ..
                            },
                            SpellEffect::ApplyConditionOnSaveFailureBy {
                                minimum_failure_by: 5,
                                effect,
                            },
                        ] if restrained.as_str() == "ww.condition.colloshoo"
                            && matches!(
                                effect.as_ref(),
                                SpellEffect::ApplyCondition {
                                    condition,
                                    rounds: 10,
                                    ..
                                } if condition.as_str() == "ww.condition.petrificus-prone"
                            )
                    )
            ));
            assert!(spell.description.contains("wearing shoes"));
            assert!(spell.description.contains("by 5 or more"));
            assert!(ruleset.catalog.magic_profiles.iter().all(|profile| {
                profile.spell_grants.iter().any(|grant| {
                    grant
                        .spells
                        .iter()
                        .any(|spell| spell.as_str() == "ww.spell.colloshoo")
                })
            }));
            let condition = ruleset
                .catalog
                .conditions
                .iter()
                .find(|condition| condition.id.as_str() == "ww.condition.colloshoo")
                .expect("Colloshoo should define its restraint condition");
            assert!(
                condition
                    .tags
                    .contains(&storyforge_core::ConditionTag::ActionRemovable)
            );
            assert_eq!(
                condition.action_escape_ability.as_ref().unwrap().as_str(),
                "core.ability.strength"
            );
            assert_eq!(
                condition.movement_restriction,
                Some(storyforge_core::MovementRestriction::Stopped)
            );
            assert_eq!(
                condition.attack_rolls_against,
                Some(storyforge_core::RollMode::Advantage)
            );
            assert_eq!(
                condition.attack_rolls_by,
                Some(storyforge_core::RollMode::Disadvantage)
            );
            assert!(
                condition
                    .disadvantage_on_saves
                    .iter()
                    .any(|ability| ability.as_str() == "core.ability.dexterity")
            );
        }
    }

    #[test]
    fn condition_save_advantage_requires_a_matching_typed_condition_tag() {
        let mut ruleset =
            load_ruleset(&ruleset_path("wands-wizards")).expect("the W&W ruleset should load");
        let frightened = ruleset
            .catalog
            .conditions
            .iter_mut()
            .find(|condition| condition.id.as_str() == "ww.condition.frightened")
            .expect("the ruleset should define its frightened condition");
        frightened.tags.clear();

        assert!(validate_ruleset(&ruleset).iter().any(|diagnostic| {
            diagnostic.code == "ruleset.invalid-condition"
                && diagnostic.message.contains("ww.condition.exhilaro-ward")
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
                ..,
            ] = spell.effects.as_mut_slice()
            else {
                panic!("Ferula should begin with its casting-ability healing effect");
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
                ..,
            ] = spell.effects.as_mut_slice()
            else {
                panic!("Ferula should begin with its casting-ability healing effect");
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
    fn ferula_bandaging_is_configured_in_both_wands_packs() {
        let roots = [
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../rulesets/wands-wizards"),
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo/ruleset"),
        ];
        for root in roots {
            let ruleset = load_ruleset(&root).expect("W&W ruleset should load");
            let spell = ruleset
                .catalog
                .spells
                .iter()
                .find(|spell| spell.id.as_str() == "ww.spell.ferula")
                .expect("Ferula should exist");
            assert!(matches!(
                spell.effects.as_slice(),
                [
                    SpellEffect::CastingAbilityHealing { .. },
                    SpellEffect::ApplyCondition { condition, rounds, .. },
                ] if condition.as_str() == "ww.condition.ferula-bandaged" && *rounds == 100
            ));
            let bandage = ruleset
                .catalog
                .conditions
                .iter()
                .find(|condition| condition.id.as_str() == "ww.condition.ferula-bandaged")
                .expect("Ferula's bandaging condition should exist");
            assert!(matches!(
                bandage.stabilization_check.as_ref(),
                Some(check)
                    if check.skill.as_str() == "ww.skill.medicine"
                        && check.ability == storyforge_core::Ability::Wisdom
                        && check.dc == 10
                        && check.mode == storyforge_core::RollMode::Advantage
                        && check.hit_points_on_success == 1
            ));
        }
    }

    #[test]
    fn ruleset_validation_rejects_stabilization_checks_with_mismatched_skills() {
        let mut ruleset =
            load_ruleset(&ruleset_path("wands-wizards")).expect("W&W ruleset should load");
        let bandage = ruleset
            .catalog
            .conditions
            .iter_mut()
            .find(|condition| condition.id.as_str() == "ww.condition.ferula-bandaged")
            .expect("Ferula's bandaging condition should exist");
        let check = bandage
            .stabilization_check
            .as_mut()
            .expect("Ferula should configure a stabilization check");
        check.skill = ContentId::new("ww.skill.unlisted").expect("valid skill ID");

        assert!(validate_ruleset(&ruleset).iter().any(|diagnostic| {
            diagnostic.code == "ruleset.invalid-condition"
                && diagnostic.message.contains("ww.condition.ferula-bandaged")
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
    fn condition_skill_disadvantages_require_valid_unique_references() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../campaigns/academy-demo/ruleset");
        let mut ruleset = load_ruleset(&path).unwrap();
        let rule = ruleset.catalog.condition_skill_check_disadvantages[0].clone();
        ruleset
            .catalog
            .condition_skill_check_disadvantages
            .push(rule);
        ruleset.catalog.condition_skill_check_disadvantages[1].skill =
            ContentId::new("test.skill.missing").unwrap();
        ruleset.catalog.condition_skill_check_disadvantages[2].condition =
            ContentId::new("test.condition.missing").unwrap();
        assert_eq!(
            validate_ruleset(&ruleset)
                .iter()
                .filter(|d| d.code == "ruleset.invalid-condition-skill-disadvantage")
                .count(),
            3
        );
    }

    #[test]
    fn condition_check_and_save_rules_require_valid_unique_references() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../campaigns/academy-demo/ruleset");
        let mut ruleset = load_ruleset(&path).unwrap();
        let check = ruleset.catalog.condition_ability_check_disadvantages[0].clone();
        ruleset
            .catalog
            .condition_ability_check_disadvantages
            .push(check);
        ruleset.catalog.condition_ability_check_disadvantages[1].condition =
            ContentId::new("test.condition.missing").unwrap();
        let save = ruleset.catalog.condition_saving_throw_advantage_excepts[0].clone();
        ruleset
            .catalog
            .condition_saving_throw_advantage_excepts
            .push(save);
        ruleset.catalog.condition_saving_throw_advantage_excepts[0].excluded_tag =
            storyforge_core::ConditionTag::Frightened;
        let diagnostics = validate_ruleset(&ruleset);
        assert_eq!(
            diagnostics
                .iter()
                .filter(|d| d.code == "ruleset.invalid-condition-check-disadvantage")
                .count(),
            2
        );
        assert!(
            diagnostics
                .iter()
                .any(|d| d.code == "ruleset.invalid-condition-save-advantage")
        );
    }

    #[test]
    fn condition_ability_floors_require_unique_known_references_and_valid_scores() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../campaigns/academy-demo/ruleset");
        let mut ruleset = load_ruleset(&path).unwrap();
        let floor = ruleset.catalog.condition_ability_score_floors[0].clone();
        ruleset.catalog.condition_ability_score_floors.push(floor);
        ruleset.catalog.condition_ability_score_floors[0].minimum = 31;
        ruleset.catalog.condition_ability_score_floors[1].ability =
            ContentId::new("test.ability.missing").unwrap();
        assert!(
            validate_ruleset(&ruleset)
                .iter()
                .filter(|diagnostic| diagnostic.code == "ruleset.invalid-condition-ability-floor")
                .count()
                >= 2
        );
        let duplicate = ruleset.catalog.condition_ability_score_floors[1].clone();
        ruleset
            .catalog
            .condition_ability_score_floors
            .push(duplicate);
        assert!(
            validate_ruleset(&ruleset)
                .iter()
                .filter(|diagnostic| diagnostic.code == "ruleset.invalid-condition-ability-floor")
                .count()
                >= 3
        );
    }

    #[test]
    fn condition_skill_advantages_require_unique_known_references() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../campaigns/academy-demo/ruleset");
        let mut ruleset = load_ruleset(&path).unwrap();
        let advantage = ruleset.catalog.condition_skill_check_advantages[0].clone();
        ruleset
            .catalog
            .condition_skill_check_advantages
            .push(advantage);
        ruleset.catalog.condition_skill_check_advantages[0].skill =
            ContentId::new("test.skill.missing").unwrap();
        ruleset.catalog.condition_skill_check_advantages[1].condition =
            ContentId::new("test.condition.missing").unwrap();
        assert!(
            validate_ruleset(&ruleset)
                .iter()
                .any(|diagnostic| diagnostic.code == "ruleset.invalid-condition-skill-advantage")
        );
        let duplicate = ruleset.catalog.condition_skill_check_advantages[2].clone();
        ruleset
            .catalog
            .condition_skill_check_advantages
            .push(duplicate);
        assert!(
            validate_ruleset(&ruleset)
                .iter()
                .filter(|diagnostic| diagnostic.code == "ruleset.invalid-condition-skill-advantage")
                .count()
                >= 3
        );
    }

    #[test]
    fn timed_doses_require_a_known_condition_and_positive_duration() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../campaigns/academy-demo/ruleset");
        let mut ruleset = load_ruleset(&path).unwrap();
        let index = ruleset
            .catalog
            .items
            .iter()
            .position(|item| item.id.as_str() == "ww.item.fire-protection-potion")
            .unwrap();
        let original = ruleset.catalog.items[index].clone();
        ruleset.catalog.items[index]
            .use_effects
            .get_mut(&storyforge_core::ItemQuality::Standard)
            .unwrap()
            .timed_condition
            .as_mut()
            .unwrap()
            .condition = ContentId::new("test.condition.missing").unwrap();
        assert!(
            validate_ruleset(&ruleset)
                .iter()
                .any(|diagnostic| diagnostic.code == "ruleset.unknown-item-condition")
        );
        ruleset.catalog.items[index] = original;
        ruleset.catalog.items[index]
            .use_effects
            .get_mut(&storyforge_core::ItemQuality::Standard)
            .unwrap()
            .timed_condition
            .as_mut()
            .unwrap()
            .rounds = 0;
        assert!(
            validate_ruleset(&ruleset)
                .iter()
                .any(|diagnostic| diagnostic.code == "ruleset.invalid-item-use")
        );
        let timed = ruleset.catalog.items[index]
            .use_effects
            .get_mut(&storyforge_core::ItemQuality::Standard)
            .unwrap()
            .timed_condition
            .as_mut()
            .unwrap();
        timed.rounds = 600;
        timed.condition = ContentId::new("ww.condition.lumos").unwrap();
        assert!(
            validate_ruleset(&ruleset)
                .iter()
                .any(|diagnostic| diagnostic.code == "ruleset.nonfinite-item-condition")
        );
    }

    #[test]
    fn magical_remedies_require_a_known_condition_and_exclusive_effect() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../campaigns/academy-demo/ruleset");
        let mut ruleset = load_ruleset(&path).unwrap();
        let index = ruleset
            .catalog
            .items
            .iter()
            .position(|item| item.id.as_str() == "ww.item.wiggenweld-potion")
            .unwrap();
        let original = ruleset.catalog.items[index].clone();
        let effect = ruleset.catalog.items[index]
            .use_effects
            .get_mut(&storyforge_core::ItemQuality::Standard)
            .unwrap();
        effect.removes_magical_condition = Some(ContentId::new("test.condition.missing").unwrap());
        assert!(
            validate_ruleset(&ruleset)
                .iter()
                .any(|diagnostic| diagnostic.code == "ruleset.unknown-item-condition")
        );
        ruleset.catalog.items[index] = original;
        ruleset.catalog.items[index]
            .use_effects
            .get_mut(&storyforge_core::ItemQuality::Standard)
            .unwrap()
            .stabilizes_downed_creature = true;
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
    fn srd_class_hit_points_follow_the_die_and_class_level_in_both_editions() {
        for (pack, class_id, hit_die) in [
            ("dnd-5e-2014-srd", "srd2014.class.fighter", 10),
            ("dnd-5e-2024-srd", "srd2024.class.fighter", 10),
        ] {
            let ruleset = load_ruleset(&ruleset_path(pack)).expect("SRD ruleset should load");
            let mut character =
                CharacterAggregate::new(ruleset.manifest.id.clone(), ruleset.fingerprint.clone());
            character
                .abilities
                .insert(ContentId::new("core.ability.constitution").unwrap(), 16);
            character.classes.push(storyforge_core::ClassLevel {
                class_id: ContentId::new(class_id).unwrap(),
                level: 1,
                hit_die,
            });
            let maximum = ContentId::new("core.derived.max_hit_points").unwrap();

            for (level, expected) in [(1, 13), (5, 49), (11, 103), (20, 184)] {
                character.classes[0].level = level;
                let derived = derive_character(&character, &ruleset.catalog)
                    .expect("class hit points should derive");
                assert_eq!(derived.values[&maximum], expected, "{pack} Fighter {level}");
            }
        }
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
    fn resistant_spell_is_willpower_only_and_matches_the_source_in_both_packs() {
        let academy_path =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo/ruleset");
        for path in [ruleset_path("wands-wizards"), academy_path] {
            let ruleset = load_ruleset(&path).expect("W&W ruleset should load");
            let profile = |class_id: &str| {
                ruleset
                    .catalog
                    .magic_profiles
                    .iter()
                    .find(|profile| profile.class_id.as_str() == class_id)
                    .expect("casting style should have a magic profile")
            };
            let resistant = profile("ww.casting.willpower")
                .resistant_spell
                .as_ref()
                .expect("Willpower should receive Resistant Spell");
            assert_eq!(resistant.minimum_class_level, 3);
            assert_eq!(resistant.sorcery_points_per_level, 1);
            assert!(profile("ww.casting.technique").resistant_spell.is_none());
            assert!(profile("ww.casting.intellect").resistant_spell.is_none());
            assert!(validate_ruleset(&ruleset).is_empty());
        }
    }

    #[test]
    fn resistant_spell_validation_rejects_invalid_unlock_cost_and_resource() {
        let mut ruleset = load_ruleset(&ruleset_path("wands-wizards"))
            .expect("Wands & Wizards ruleset should load");
        let profile = ruleset
            .catalog
            .magic_profiles
            .iter_mut()
            .find(|profile| profile.class_id.as_str() == "ww.casting.willpower")
            .expect("Willpower should have a magic profile");
        let resistant = profile
            .resistant_spell
            .as_mut()
            .expect("Willpower should receive Resistant Spell");
        resistant.minimum_class_level = 0;
        resistant.sorcery_points_per_level = 0;
        ruleset
            .catalog
            .resources
            .retain(|resource| resource.id.as_str() != "ww.resource.sorcery_points");

        let codes = validate_ruleset(&ruleset)
            .into_iter()
            .map(|diagnostic| diagnostic.code)
            .collect::<Vec<_>>();
        assert!(codes.contains(&"ruleset.invalid-resistant-spell-unlock"));
        assert!(codes.contains(&"ruleset.invalid-resistant-spell-cost"));
        assert!(codes.contains(&"ruleset.resistant-spell-resource-count"));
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
                [
                    SpellEffect::Damage { dice, damage_type, .. },
                    SpellEffect::ApplyCondition { condition, rounds: 1, .. }
                ]
                    if dice == &[DiceGroup { count: 1, sides: 6 }]
                        && damage_type.as_str() == "ww.damage.force"
                        && condition.as_str() == "ww.condition.devicto"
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
                    .all(|scale| scale.additional_effects.as_slice() == &on_hit[..1])
            );
            assert!(on_hit_upcast.is_empty());
            assert!(spell.upcast.is_empty());
            assert!(spell.description.contains("cannot take reactions"));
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
    fn protego_uses_a_self_only_action_condition_in_both_wands_packs() {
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
                .find(|spell| spell.id.as_str() == "ww.spell.protego")
                .expect("W&W pack should include Protego");
            assert_eq!(spell.level, 1);
            assert_eq!(spell.casting.targets, SpellTargets::SelfOnly);
            assert!(spell.casting.dedication);
            assert!(matches!(
                spell.effects.as_slice(),
                [SpellEffect::ApplyCondition {
                    condition,
                    rounds: 100,
                    ends_on_save: None,
                    ..
                }] if condition.as_str() == "ww.condition.protego"
            ));
            let condition = ruleset
                .catalog
                .conditions
                .iter()
                .find(|condition| condition.id.as_str() == "ww.condition.protego")
                .expect("Protego defense condition should be defined");
            assert_eq!(condition.armor_class_modifier, Some(5));
            assert!(
                condition
                    .tags
                    .contains(&ConditionTag::LowLevelSpellAttackWard)
            );
            assert!(
                spell
                    .description
                    .contains("at most half the protected character's proficiency bonus")
            );
            assert!(spell.description.contains("requires an action each turn"));
            assert!(spell.description.contains("reaction when hit by an attack"));
            assert!(spell.description.contains("rechecks the saved attack roll"));
            assert!(
                !spell
                    .description
                    .contains("does not yet pause to resolve it")
            );
        }
    }

    #[test]
    fn petrificus_totalus_uses_dedication_upkeep_in_both_wands_packs() {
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
                .find(|spell| spell.id.as_str() == "ww.spell.petrificus-totalus")
                .expect("W&W pack should include Petrificus Totalus");
            assert_eq!(spell.level, 1);
            assert!(spell.casting.dedication);
            assert!(matches!(
                spell.casting.targets,
                SpellTargets::BeingOrBeastWithin {
                    feet: 60,
                    beasts_from_slot: 3,
                }
            ));
            assert!(matches!(
                spell.effects.as_slice(),
                [SpellEffect::RangedSpellAttack { on_hit, .. }]
                    if on_hit.iter().filter(|effect| matches!(
                        effect,
                        SpellEffect::ApplyCondition { rounds: 10, .. }
                    )).count() == 2
            ));
            assert!(
                spell
                    .description
                    .contains("Dedication takes an action each turn")
            );
            assert!(
                spell
                    .description
                    .contains("Target sight-loss is not tracked")
            );
        }
    }

    #[test]
    fn protego_maxima_is_a_granted_second_level_dedication_in_both_wands_packs() {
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
                .find(|spell| spell.id.as_str() == "ww.spell.protego-maxima")
                .expect("W&W pack should include Protego Maxima");
            assert_eq!(spell.level, 2);
            assert_eq!(spell.school, "Charms");
            assert_eq!(spell.casting.targets, SpellTargets::SelfOnly);
            assert!(spell.casting.dedication);
            assert!(matches!(
                spell.effects.as_slice(),
                [SpellEffect::ApplyCondition {
                    condition,
                    rounds: 100,
                    ends_on_save: None,
                    ..
                }] if condition.as_str() == "ww.condition.protego-maxima"
            ));
            let condition = ruleset
                .catalog
                .conditions
                .iter()
                .find(|condition| condition.id.as_str() == "ww.condition.protego-maxima")
                .expect("Protego Maxima defense condition should be defined");
            assert_eq!(condition.armor_class_modifier, Some(3));
            assert!(
                !condition
                    .tags
                    .contains(&ConditionTag::LowLevelSpellAttackWard)
            );
            assert_eq!(
                condition.saving_throw_damage_adjustment,
                Some(storyforge_core::SavingThrowDamageAdjustment {
                    abilities: vec![
                        ContentId::new("core.ability.strength").unwrap(),
                        ContentId::new("core.ability.dexterity").unwrap(),
                    ],
                    on_success: storyforge_core::SaveDamageOutcome::Prevented,
                    on_failure: storyforge_core::SaveDamageOutcome::Half,
                })
            );
            assert_eq!(ruleset.catalog.magic_profiles.len(), 3);
            assert!(ruleset.catalog.magic_profiles.iter().all(|profile| {
                profile.spell_grants.iter().any(|grant| {
                    grant
                        .spells
                        .iter()
                        .any(|id| id.as_str() == "ww.spell.protego-maxima")
                })
            }));
            assert!(spell.description.contains("reaction when hit by an attack"));
            assert!(spell.description.contains("rechecks the saved attack roll"));
            assert!(
                !spell
                    .description
                    .contains("does not yet pause to resolve it")
            );
            assert!(spell.description.contains("no damage on a success"));
            assert!(
                !spell
                    .description
                    .contains("half the protected character's proficiency bonus")
            );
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
                [
                    SpellEffect::CastingAbilityHealing {
                        dice,
                        extra_die_per_slot: Some(10),
                        ability_modifier_multiplier: 1,
                        target_hp_at_most_percent: None,
                    },
                    SpellEffect::AddExhaustion {
                        levels: 1,
                        maximum: 6,
                    },
                ] if dice == &[DiceGroup { count: 5, sides: 10 }]
            ));
            assert!(spell.upcast.is_empty());
            assert!(spell.description.contains("one exhaustion level"));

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
    fn lunar_recovery_requires_valid_feature_parameters_and_exhaustion_rules() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../rulesets/wands-wizards");
        let mut ruleset = load_ruleset(&root).unwrap();
        let feature = ruleset
            .catalog
            .features
            .iter_mut()
            .find(|feature| feature.id.as_str() == "ww.feature.feat.lycanthropy")
            .unwrap();
        let effect = feature
            .effects
            .iter_mut()
            .find(|effect| matches!(effect, AtomicEffect::LunarRecovery { .. }))
            .unwrap();
        *effect = AtomicEffect::LunarRecovery {
            ability: storyforge_core::ContentId::new("missing.ability").unwrap(),
            score_penalty: 0,
            exhaustion_levels: 0,
            days_after: 3,
        };
        feature.effects.push(AtomicEffect::LunarTransformation {
            alignment: String::new(),
        });
        ruleset.catalog.exhaustion = None;
        let diagnostics = validate_ruleset(&ruleset);
        assert!(
            diagnostics
                .iter()
                .any(|diagnostic| diagnostic.code == "ruleset.invalid-lunar-recovery")
        );
        assert!(
            diagnostics
                .iter()
                .any(|diagnostic| diagnostic.code == "ruleset.invalid-lunar-transformation")
        );
        assert!(
            diagnostics
                .iter()
                .any(|diagnostic| diagnostic.code == "ruleset.missing-reference")
        );
        assert!(
            diagnostics
                .iter()
                .any(|diagnostic| diagnostic.code == "ruleset.missing-lunar-exhaustion-profile")
        );
    }

    #[test]
    fn exhaustion_profiles_are_pack_data_and_invalid_thresholds_are_rejected() {
        let roots = [
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../rulesets/dnd-5e-2014-srd"),
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../rulesets/dnd-5e-2024-srd"),
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../rulesets/wands-wizards"),
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo/ruleset"),
        ];

        for root in &roots {
            let ruleset = load_ruleset(root).expect("ruleset pack should load");
            let profile = ruleset
                .catalog
                .exhaustion
                .as_ref()
                .expect("profile should author exhaustion rules");
            assert_eq!(profile.maximum_level, 6);
            assert_eq!(profile.death_level, 6);
            assert_eq!(profile.long_rest_recovery_levels, 1);
            let rations = ruleset
                .catalog
                .items
                .iter()
                .find(|item| item.id.as_str() == "core.item.rations")
                .expect("classic provision rules should include food");
            let water = ruleset
                .catalog
                .items
                .iter()
                .find(|item| item.id.as_str() == "core.item.water-flask")
                .expect("classic provision rules should include drink");
            assert!(
                rations
                    .tags
                    .iter()
                    .any(|tag| tag.as_str() == "core.inventory-tag.food")
            );
            assert!(
                water
                    .tags
                    .iter()
                    .any(|tag| tag.as_str() == "core.inventory-tag.drink")
            );
            assert!(
                validate_ruleset(&ruleset)
                    .iter()
                    .all(|diagnostic| diagnostic.code != "ruleset.invalid-exhaustion-profile")
            );
        }

        let mut invalid = load_ruleset(&roots[0]).expect("2014 ruleset should load");
        invalid
            .catalog
            .exhaustion
            .as_mut()
            .expect("2014 profile should exist")
            .penalties[0]
            .minimum_level = 0;
        assert!(
            validate_ruleset(&invalid)
                .iter()
                .any(|diagnostic| diagnostic.code == "ruleset.invalid-exhaustion-profile")
        );
    }

    #[test]
    fn expelliarmus_is_granted_to_every_casting_style_in_both_wands_packs() {
        let roots = [
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../rulesets/wands-wizards"),
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo/ruleset"),
        ];
        for root in roots {
            let ruleset = load_ruleset(&root).expect("W&W pack should load");
            assert_eq!(ruleset.catalog.magic_profiles.len(), 3);
            for profile in &ruleset.catalog.magic_profiles {
                assert!(
                    profile.spell_grants.iter().any(|grant| {
                        grant
                            .spells
                            .iter()
                            .any(|id| id.as_str() == "ww.spell.expelliarmus")
                    }),
                    "{} should grant the shared unstarred spell list",
                    profile.class_id
                );
            }
        }
    }

    #[test]
    fn srd_2024_ray_of_frost_and_long_rest_exchange_are_configured() {
        let ruleset = load_ruleset(&ruleset_path("dnd-5e-2024-srd")).unwrap();
        let profile = ruleset
            .catalog
            .magic_profiles
            .iter()
            .find(|profile| profile.class_id.as_str() == "srd2024.class.wizard")
            .unwrap();
        assert!(profile.allow_cantrip_exchange_on_long_rest);
        let spell = ruleset
            .catalog
            .spells
            .iter()
            .find(|spell| spell.id.as_str() == "srd2024.spell.ray-of-frost")
            .unwrap();
        assert_eq!(spell.level, 0);
        assert!(
            profile.spell_grants.iter().any(|grant| {
                grant.source == profile.class_id && grant.spells.contains(&spell.id)
            })
        );
        assert!(matches!(
            spell.effects.as_slice(),
            [storyforge_core::SpellEffect::RangedSpellAttack { on_hit, on_hit_cantrip_scaling, .. }]
                if matches!(on_hit.as_slice(), [
                    storyforge_core::SpellEffect::Damage { .. },
                    storyforge_core::SpellEffect::ApplyCondition { rounds: 1, .. }
                ]) && on_hit_cantrip_scaling.len() == 3
        ));
        assert!(ruleset.catalog.conditions.iter().any(|condition| {
            condition.id.as_str() == "srd2024.condition.ray-of-frost"
                && condition.movement_restriction
                    == Some(storyforge_core::MovementRestriction::ReducedBy(10))
        }));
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
            assert_eq!(profile.spell_grants[0].spells.len(), 93);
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
                "ww.spell.obscuro",
                "ww.spell.expelliarmus",
                "ww.spell.finite-incantatem",
                "ww.spell.incarcerous",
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
            assert_eq!(profile.spell_grants[0].spells.len(), 93);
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
                required_when: None,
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
                required_when: None,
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
    fn class_progression_feature_grants_require_unique_existing_features() {
        let mut ruleset = load_ruleset(&ruleset_path("wands-wizards"))
            .expect("Wands & Wizards ruleset should load");
        let profile = ruleset
            .catalog
            .magic_profiles
            .iter_mut()
            .find(|profile| profile.class_id.as_str() == "ww.casting.willpower")
            .expect("Willpower profile should exist");
        let grants = &mut profile
            .class_progression
            .iter_mut()
            .find(|row| row.class_level == 3)
            .expect("Willpower level three should exist")
            .feature_grants;
        let missing = ContentId::new("ww.feature.missing-level-grant").unwrap();
        grants.extend([missing.clone(), missing]);

        assert!(
            validate_ruleset(&ruleset)
                .iter()
                .any(|diagnostic| { diagnostic.code == "ruleset.invalid-class-feature-grant" })
        );
    }

    #[test]
    fn spell_deflection_is_granted_to_willpower_at_level_three_in_both_packs() {
        let standalone = ruleset_path("wands-wizards");
        let academy =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo/ruleset");
        let feature_id = "ww.feature.willpower.spell-deflection";
        for root in [&standalone, &academy] {
            let ruleset = load_ruleset(root).expect("W&W ruleset should load");
            let profile = ruleset
                .catalog
                .magic_profiles
                .iter()
                .find(|profile| profile.class_id.as_str() == "ww.casting.willpower")
                .expect("Willpower profile should exist");
            let progression = profile
                .progression_at(3)
                .expect("Willpower level three should exist");
            assert!(
                progression
                    .feature_grants
                    .iter()
                    .any(|grant| grant.as_str() == feature_id)
            );
            let feature = ruleset
                .catalog
                .features
                .iter()
                .find(|feature| feature.id.as_str() == feature_id)
                .expect("Spell Deflection feature should exist");
            assert_eq!(
                feature.effects,
                [AtomicEffect::DeflectIncomingSpell {
                    sorcery_points_per_spell_level: 2,
                    redirection_range_feet: 10,
                }]
            );
        }
    }

    #[test]
    fn spell_mastery_choices_require_action_spells_and_matching_ids() {
        let mut ruleset = load_ruleset(&ruleset_path("dnd-5e-2024-srd")).unwrap();
        let spell_id = ContentId::new("srd2024.spell.mage-armor").unwrap();
        assert!(
            !validate_ruleset(&ruleset)
                .iter()
                .any(|diagnostic| diagnostic.code == "ruleset.invalid-at-will-spell")
        );
        ruleset
            .catalog
            .spells
            .iter_mut()
            .find(|spell| spell.id == spell_id)
            .unwrap()
            .casting
            .reaction_trigger = Some(storyforge_core::SpellReactionTrigger::WhenHitByAttack);
        assert!(
            validate_ruleset(&ruleset)
                .iter()
                .any(|diagnostic| diagnostic.code == "ruleset.invalid-at-will-spell")
        );
        ruleset
            .catalog
            .options
            .iter_mut()
            .find(|option| option.id == spell_id)
            .unwrap()
            .effects = vec![AtomicEffect::GrantAtWillSpellCast {
            spell: ContentId::new("srd2024.spell.magic-missile").unwrap(),
            always_prepared: true,
            requires_action: false,
            exchange_on_long_rest: false,
        }];
        assert!(
            validate_ruleset(&ruleset)
                .iter()
                .any(|diagnostic| diagnostic.code == "ruleset.invalid-at-will-spell")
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
    fn forceful_magic_is_typed_in_both_wands_wizards_catalogs() {
        let paths = [
            ruleset_path("wands-wizards"),
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo/ruleset"),
        ];
        let expected = storyforge_core::AtomicEffect::BonusSpellDamageDice {
            dice: vec![storyforge_core::DiceGroup { count: 1, sides: 6 }],
        };

        for path in paths {
            let ruleset = load_ruleset(&path).expect("the W&W ruleset should load");
            let feature = ruleset
                .catalog
                .features
                .iter()
                .find(|feature| feature.id.as_str() == "ww.feature.school.jinxes.forceful-magic")
                .expect("Jinxes should define Forceful Magic");
            assert_eq!(feature.effects.as_slice(), std::slice::from_ref(&expected));
        }
    }

    #[test]
    fn beast_whisperer_uses_a_recoverable_check_in_both_wands_packs() {
        let roots = [
            ruleset_path("wands-wizards"),
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo/ruleset"),
        ];
        for root in roots {
            let mut ruleset = load_ruleset(&root).expect("W&W ruleset should load");
            let feature = ruleset
                .catalog
                .features
                .iter()
                .find(|feature| {
                    feature.id.as_str() == "ww.feature.school.magizoology.beast-whisperer"
                })
                .expect("Beast Whisperer is defined");
            assert!(feature.effects.iter().any(|effect| matches!(effect,
                AtomicEffect::CalmBeast { skill, dc: 15, condition, .. }
                    if skill.as_str() == "ww.skill.magical_creatures" && condition.as_str() == "ww.condition.beast-calmed"
            )));
            assert!(
                ruleset
                    .catalog
                    .resources
                    .iter()
                    .any(
                        |resource| resource.id.as_str() == "ww.resource.beast-whisperer-uses"
                            && resource.recovery.as_deref() == Some("short-or-long-rest")
                    )
            );
            ruleset.catalog.options[0]
                .effects
                .push(AtomicEffect::CalmBeast {
                    resource: ContentId::new("missing.resource").unwrap(),
                    skill: ContentId::new("missing.skill").unwrap(),
                    dc: 0,
                    condition: ContentId::new("missing.condition").unwrap(),
                });
            assert!(
                validate_ruleset(&ruleset)
                    .iter()
                    .any(|diagnostic| diagnostic.code == "ruleset.invalid-calm-beast")
            );
        }
    }

    #[test]
    fn dark_duelist_is_typed_in_both_wands_packs() {
        let roots = [
            ruleset_path("wands-wizards"),
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo/ruleset"),
        ];
        for root in roots {
            let mut ruleset = load_ruleset(&root).expect("W&W ruleset should load");
            let feature = ruleset
                .catalog
                .features
                .iter()
                .find(|feature| feature.id.as_str() == "ww.feature.school.jinxes.dark-duelist")
                .expect("Dark Duelist is defined");
            assert_eq!(
                feature.effects,
                [
                    AtomicEffect::GrantSaveAdvantageAgainstSpellTag(
                        storyforge_core::SpellTag::Dark
                    ),
                    AtomicEffect::IncreaseTaggedSpellLevel {
                        tag: storyforge_core::SpellTag::Dark,
                        levels: 1
                    },
                ]
            );
            ruleset.catalog.options[0].effects.push(
                AtomicEffect::GrantSaveAdvantageAgainstSpellTag(storyforge_core::SpellTag::Dark),
            );
            assert!(
                validate_ruleset(&ruleset)
                    .iter()
                    .any(|diagnostic| diagnostic.code == "ruleset.invalid-passive-feature-effect")
            );
        }
    }

    #[test]
    fn defensive_arts_and_spell_tags_are_typed_in_both_wands_packs() {
        let roots = [
            ruleset_path("wands-wizards"),
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo/ruleset"),
        ];
        for root in roots {
            let mut ruleset = load_ruleset(&root).expect("W&W ruleset should load");
            let feature = ruleset
                .catalog
                .features
                .iter()
                .find(|feature| feature.id.as_str() == "ww.feature.school.jinxes.defensive-arts")
                .expect("Defensive Arts is defined");
            assert_eq!(
                feature.effects,
                [AtomicEffect::IncreaseTaggedSpellLevel {
                    tag: storyforge_core::SpellTag::Defensive,
                    levels: 2,
                }]
            );
            for (id, tag) in [
                ("ww.spell.protego", storyforge_core::SpellTag::Defensive),
                (
                    "ww.spell.finite-incantatem",
                    storyforge_core::SpellTag::Defensive,
                ),
                ("ww.spell.incendio", storyforge_core::SpellTag::Dark),
                ("ww.spell.confringo", storyforge_core::SpellTag::Dark),
            ] {
                let spell = ruleset
                    .catalog
                    .spells
                    .iter()
                    .find(|spell| spell.id.as_str() == id)
                    .unwrap();
                assert_eq!(spell.tags, [tag]);
            }
            ruleset.catalog.options[0]
                .effects
                .push(AtomicEffect::IncreaseTaggedSpellLevel {
                    tag: storyforge_core::SpellTag::Defensive,
                    levels: 0,
                });
            assert!(
                validate_ruleset(&ruleset)
                    .iter()
                    .any(|diagnostic| diagnostic.code == "ruleset.invalid-passive-feature-effect")
            );
        }
    }

    #[test]
    fn extended_assistance_and_touch_ranges_are_typed_in_both_wands_packs() {
        let roots = [
            ruleset_path("wands-wizards"),
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo/ruleset"),
        ];
        for root in roots {
            let mut ruleset = load_ruleset(&root).expect("W&W ruleset should load");
            let feature = ruleset
                .catalog
                .features
                .iter()
                .find(|feature| {
                    feature.id.as_str() == "ww.feature.school.healing.extended-assistance"
                })
                .expect("Extended Assistance is defined");
            assert_eq!(feature.effects, [AtomicEffect::ExtendHealingSpellRange]);
            for id in ["ww.spell.brackium-emendo", "ww.spell.reparifors"] {
                let spell = ruleset
                    .catalog
                    .spells
                    .iter_mut()
                    .find(|spell| spell.id.as_str() == id)
                    .expect("the touch spell is defined");
                assert!(spell.casting.touch_range);
                assert!(spell.has_valid_effects());
                spell.casting.targets = SpellTargets::SelfOnly;
                assert!(!spell.has_valid_effects());
            }
            ruleset.catalog.options[0]
                .effects
                .push(AtomicEffect::ExtendHealingSpellRange);
            assert!(
                validate_ruleset(&ruleset)
                    .iter()
                    .any(|diagnostic| diagnostic.code == "ruleset.invalid-passive-feature-effect")
            );
        }
    }

    #[test]
    fn protective_enchantments_is_typed_in_both_wands_wizards_catalogs() {
        let roots = [
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../rulesets/wands-wizards"),
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo/ruleset"),
        ];

        for root in roots {
            let mut ruleset = load_ruleset(&root).expect("W&W ruleset should load");
            let feature = ruleset
                .catalog
                .features
                .iter()
                .find(|feature| {
                    feature.id.as_str() == "ww.feature.school.charms.protective-enchantments"
                })
                .expect("both W&W packs should define Protective Enchantments");
            assert_eq!(
                feature.effects,
                [storyforge_core::AtomicEffect::DoubleCharmAreaSize]
            );

            ruleset.catalog.options[0]
                .effects
                .push(storyforge_core::AtomicEffect::DoubleCharmAreaSize);
            assert!(
                validate_ruleset(&ruleset)
                    .iter()
                    .any(|diagnostic| diagnostic.code == "ruleset.invalid-passive-feature-effect")
            );
        }
    }

    #[test]
    fn typed_damage_defenses_are_feature_passives() {
        let root = ruleset_path("wands-wizards");
        let mut ruleset = load_ruleset(&root).expect("W&W ruleset should load");
        let effect = storyforge_core::AtomicEffect::ResistDamageType {
            damage_type: ContentId::new("ww.damage.fire").expect("damage type ID is valid"),
        };
        ruleset.catalog.features[0].effects.push(effect.clone());
        let immunity = storyforge_core::AtomicEffect::ImmuneToDamageType {
            damage_type: ContentId::new("ww.damage.fire").expect("damage type ID is valid"),
        };
        ruleset.catalog.features[0].effects.push(immunity.clone());
        let vulnerability = storyforge_core::AtomicEffect::VulnerableToDamageType {
            damage_type: ContentId::new("ww.damage.fire").expect("damage type ID is valid"),
        };
        ruleset.catalog.features[0]
            .effects
            .push(vulnerability.clone());
        assert!(
            !validate_ruleset(&ruleset)
                .iter()
                .any(|diagnostic| diagnostic.code == "ruleset.invalid-passive-feature-effect"),
            "an atomic feature may grant typed resistance, vulnerability, and immunity"
        );

        ruleset.catalog.options[0].effects.push(effect);
        assert!(
            validate_ruleset(&ruleset)
                .iter()
                .any(|diagnostic| diagnostic.code == "ruleset.invalid-passive-feature-effect"),
            "a selectable option should not declare resistance directly"
        );
        ruleset.catalog.options[0].effects.pop();
        ruleset.catalog.options[0].effects.push(immunity);
        assert!(
            validate_ruleset(&ruleset)
                .iter()
                .any(|diagnostic| diagnostic.code == "ruleset.invalid-passive-feature-effect"),
            "a selectable option should not declare immunity directly"
        );
        ruleset.catalog.options[0].effects.pop();
        ruleset.catalog.options[0].effects.push(vulnerability);
        assert!(
            validate_ruleset(&ruleset)
                .iter()
                .any(|diagnostic| diagnostic.code == "ruleset.invalid-passive-feature-effect"),
            "a selectable option should not declare vulnerability directly"
        );
    }

    #[test]
    fn condition_damage_resistance_requires_a_known_condition_and_unique_pair() {
        let root = ruleset_path("wands-wizards");
        let mut ruleset = load_ruleset(&root).expect("W&W ruleset should load");
        let resistance = storyforge_core::ConditionDamageResistance {
            condition: ruleset.catalog.conditions[0].id.clone(),
            damage_type: ContentId::new("ww.damage.fire").expect("damage type ID is valid"),
            nonmagical_only: false,
        };
        ruleset
            .catalog
            .condition_damage_resistances
            .push(resistance.clone());
        assert!(
            !validate_ruleset(&ruleset).iter().any(|diagnostic| {
                diagnostic.code == "ruleset.missing-condition-damage-resistance-condition"
                    || diagnostic.code == "ruleset.duplicate-condition-damage-resistance"
            }),
            "a known condition should grant one typed resistance"
        );

        ruleset
            .catalog
            .condition_damage_resistances
            .push(resistance);
        assert!(
            validate_ruleset(&ruleset).iter().any(
                |diagnostic| diagnostic.code == "ruleset.duplicate-condition-damage-resistance"
            ),
            "the same condition and damage type pair should not be repeated"
        );

        ruleset.catalog.condition_damage_resistances[1].condition =
            ContentId::new("test.condition.missing").expect("condition ID is valid");
        assert!(
            validate_ruleset(&ruleset)
                .iter()
                .any(|diagnostic| diagnostic.code
                    == "ruleset.missing-condition-damage-resistance-condition"),
            "a resistance must reference a declared condition"
        );
    }

    #[test]
    fn condition_damage_immunity_requires_a_known_condition_and_unique_pair() {
        let root = ruleset_path("wands-wizards");
        let mut ruleset = load_ruleset(&root).expect("W&W ruleset should load");
        let immunity = storyforge_core::ConditionDamageImmunity {
            condition: ruleset.catalog.conditions[0].id.clone(),
            damage_type: ContentId::new("ww.damage.fire").expect("damage type ID is valid"),
        };
        ruleset
            .catalog
            .condition_damage_immunities
            .push(immunity.clone());
        assert!(
            !validate_ruleset(&ruleset).iter().any(|diagnostic| {
                diagnostic.code == "ruleset.missing-condition-damage-immunity-condition"
                    || diagnostic.code == "ruleset.duplicate-condition-damage-immunity"
            }),
            "a known condition should grant one typed immunity"
        );

        ruleset.catalog.condition_damage_immunities.push(immunity);
        assert!(validate_ruleset(&ruleset).iter().any(|diagnostic| {
            diagnostic.code == "ruleset.duplicate-condition-damage-immunity"
        }));

        ruleset.catalog.condition_damage_immunities[1].condition =
            ContentId::new("test.condition.missing").expect("condition ID is valid");
        assert!(validate_ruleset(&ruleset).iter().any(|diagnostic| {
            diagnostic.code == "ruleset.missing-condition-damage-immunity-condition"
        }));
    }

    #[test]
    fn ne_ustio_fire_ward_is_typed_in_both_wands_catalogs() {
        let roots = [
            ruleset_path("wands-wizards"),
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo/ruleset"),
        ];
        let spell_id = ContentId::new("ww.spell.ne-ustio").expect("spell ID is valid");
        let fire_condition =
            ContentId::new("ww.condition.ne-ustio").expect("condition ID is valid");
        let dragon_condition =
            ContentId::new("ww.condition.ne-ustio-dragonfire").expect("condition ID is valid");

        for root in roots {
            let ruleset = load_ruleset(&root).expect("W&W pack should load");
            let spell = ruleset
                .catalog
                .spells
                .iter()
                .find(|spell| spell.id == spell_id)
                .expect("Ne Ustio is declared in both packs");
            assert_eq!(spell.level, 5);
            assert_eq!(spell.school, "Charms");
            assert!(spell.casting.concentration);
            assert_eq!(
                spell.casting.concentration_required_through_slot_level,
                Some(7)
            );
            assert_eq!(
                spell.casting.targets,
                storyforge_core::SpellTargets::VisibleCreatureWithin { feet: 5 }
            );
            assert!(matches!(
                spell.effects.as_slice(),
                [storyforge_core::SpellEffect::ApplyCondition {
                    condition,
                    rounds: 600,
                    ..
                }] if condition == &fire_condition
            ));
            let upcast_durations = spell
                .upcast
                .iter()
                .map(|step| {
                    let effects = &step.additional_effects;
                    let fire_duration = effects.iter().find_map(|effect| match effect {
                        storyforge_core::SpellEffect::ApplyCondition {
                            condition, rounds, ..
                        } if condition == &fire_condition => Some(*rounds),
                        _ => None,
                    });
                    let dragon_duration = effects.iter().find_map(|effect| match effect {
                        storyforge_core::SpellEffect::ApplyCondition {
                            condition, rounds, ..
                        } if condition == &dragon_condition => Some(*rounds),
                        _ => None,
                    });
                    (step.slot_level, fire_duration, dragon_duration)
                })
                .collect::<Vec<_>>();
            assert_eq!(
                upcast_durations,
                [
                    (6, Some(1200), None),
                    (7, Some(2400), None),
                    (8, Some(4800), Some(4800)),
                    (9, Some(9600), Some(9600)),
                ]
            );
            assert!(ruleset.catalog.condition_damage_immunities.contains(
                &storyforge_core::ConditionDamageImmunity {
                    condition: fire_condition.clone(),
                    damage_type: ContentId::new("ww.damage.fire").unwrap(),
                }
            ));
            assert!(ruleset.catalog.condition_damage_immunities.contains(
                &storyforge_core::ConditionDamageImmunity {
                    condition: dragon_condition.clone(),
                    damage_type: ContentId::new("ww.damage.dragon-fire").unwrap(),
                }
            ));
            assert!(ruleset.catalog.bonus_spell_grants.iter().any(|grant| {
                grant.source.as_str() == "ww.school.charms"
                    && grant.slot_level == Some(5)
                    && grant.spells.contains(&spell_id)
            }));
        }
    }

    #[test]
    fn novum_spirare_models_breathing_and_inhaled_poison_in_both_wands_catalogs() {
        let roots = [
            ruleset_path("wands-wizards"),
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo/ruleset"),
        ];
        let spell_id = ContentId::new("ww.spell.novum-spirare").expect("spell ID is valid");
        let condition_id =
            ContentId::new("ww.condition.novum-spirare").expect("condition ID is valid");
        let inhaled_poison =
            ContentId::new("ww.damage.inhaled-poison").expect("damage type ID is valid");

        for root in roots {
            let ruleset = load_ruleset(&root).expect("W&W pack should load");
            let spell = ruleset
                .catalog
                .spells
                .iter()
                .find(|spell| spell.id == spell_id)
                .expect("Novum Spirare is declared in both packs");
            assert_eq!(spell.level, 3);
            assert_eq!(spell.school, "Charms");
            assert_eq!(
                spell.casting.targets,
                storyforge_core::SpellTargets::SelfOnly
            );
            assert!(matches!(
                spell.effects.as_slice(),
                [storyforge_core::SpellEffect::ApplyCondition {
                    condition,
                    rounds: 14400,
                    ..
                }] if condition == &condition_id
            ));

            let condition = ruleset
                .catalog
                .conditions
                .iter()
                .find(|condition| condition.id == condition_id)
                .expect("Novum Spirare condition is declared in both packs");
            assert!(
                condition
                    .tags
                    .contains(&storyforge_core::ConditionTag::BreathesUnderwater)
            );
            assert!(
                condition
                    .tags
                    .contains(&storyforge_core::ConditionTag::BreathesInVacuum)
            );
            assert!(
                condition
                    .tags
                    .contains(&storyforge_core::ConditionTag::ActionRemovable)
            );
            assert!(ruleset.catalog.condition_damage_immunities.contains(
                &storyforge_core::ConditionDamageImmunity {
                    condition: condition_id.clone(),
                    damage_type: inhaled_poison.clone(),
                }
            ));
        }
    }

    #[test]
    fn concentration_slot_waiver_requires_a_valid_concentration_spell_level() {
        let mut ruleset =
            load_ruleset(&ruleset_path("wands-wizards")).expect("W&W ruleset should load");
        let spell_id = ContentId::new("ww.spell.ne-ustio").expect("spell ID is valid");
        ruleset
            .catalog
            .spells
            .iter_mut()
            .find(|spell| spell.id == spell_id)
            .expect("Ne Ustio should be in the W&W catalog")
            .casting
            .concentration_required_through_slot_level = Some(4);
        assert!(
            validate_ruleset(&ruleset).iter().any(|diagnostic| {
                diagnostic.code == "ruleset.invalid-concentration-slot-level"
            })
        );

        ruleset
            .catalog
            .spells
            .iter_mut()
            .find(|spell| spell.id == spell_id)
            .unwrap()
            .casting
            .concentration_required_through_slot_level = Some(9);
        assert!(
            validate_ruleset(&ruleset).iter().any(|diagnostic| {
                diagnostic.code == "ruleset.invalid-concentration-slot-level"
            })
        );

        let spell = ruleset
            .catalog
            .spells
            .iter_mut()
            .find(|spell| spell.id == spell_id)
            .unwrap();
        spell.casting.concentration = false;
        spell.casting.concentration_required_through_slot_level = Some(7);
        assert!(
            validate_ruleset(&ruleset).iter().any(|diagnostic| {
                diagnostic.code == "ruleset.invalid-concentration-slot-level"
            })
        );
    }

    #[test]
    fn condition_damage_vulnerability_requires_a_known_condition_and_unique_pair() {
        let root = ruleset_path("wands-wizards");
        let mut ruleset = load_ruleset(&root).expect("W&W ruleset should load");
        let vulnerability = storyforge_core::ConditionDamageVulnerability {
            condition: ruleset.catalog.conditions[0].id.clone(),
            damage_type: ContentId::new("ww.damage.fire").expect("damage type ID is valid"),
        };
        ruleset
            .catalog
            .condition_damage_vulnerabilities
            .push(vulnerability.clone());
        assert!(
            !validate_ruleset(&ruleset).iter().any(|diagnostic| {
                diagnostic.code == "ruleset.missing-condition-damage-vulnerability-condition"
                    || diagnostic.code == "ruleset.duplicate-condition-damage-vulnerability"
            }),
            "a known condition should grant one typed vulnerability"
        );

        ruleset
            .catalog
            .condition_damage_vulnerabilities
            .push(vulnerability);
        assert!(validate_ruleset(&ruleset).iter().any(|diagnostic| {
            diagnostic.code == "ruleset.duplicate-condition-damage-vulnerability"
        }));

        ruleset.catalog.condition_damage_vulnerabilities[1].condition =
            ContentId::new("test.condition.missing").expect("condition ID is valid");
        assert!(validate_ruleset(&ruleset).iter().any(|diagnostic| {
            diagnostic.code == "ruleset.missing-condition-damage-vulnerability-condition"
        }));
    }

    #[test]
    fn magical_adrenaline_resources_and_hit_dice_sheet_field_are_configured_in_both_packs() {
        let roots = [
            ruleset_path("wands-wizards"),
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo/ruleset"),
        ];
        for root in roots {
            let ruleset = load_ruleset(&root).expect("W&W ruleset should load");
            let hit_dice = ruleset
                .catalog
                .resources
                .iter()
                .find(|resource| resource.id.as_str() == "ww.resource.hit-dice")
                .expect("each pack should configure the Hit Dice pool");
            assert_eq!(hit_dice.maximum, storyforge_core::RuleFormula::TotalLevel);
            assert_eq!(hit_dice.recovery.as_deref(), Some("long-rest-half"));

            let uses = ruleset
                .catalog
                .resources
                .iter()
                .find(|resource| resource.id.as_str() == "ww.resource.magical-adrenaline-uses")
                .expect("each pack should configure Magical Adrenaline uses");
            assert_eq!(uses.maximum, storyforge_core::RuleFormula::ProficiencyBonus);
            assert_eq!(uses.recovery.as_deref(), Some("long-rest"));
            let feature = ruleset
                .catalog
                .features
                .iter()
                .find(|feature| {
                    feature.id.as_str() == "ww.feature.school.jinxes.magical-adrenaline"
                })
                .expect("each pack should define Magical Adrenaline");
            assert_eq!(
                feature.effects,
                [storyforge_core::AtomicEffect::GrantResource {
                    resource: uses.id.clone(),
                    maximum: storyforge_core::RuleFormula::ProficiencyBonus,
                }]
            );
            assert!(ruleset.sheet.sections.iter().any(|section| {
                section.fields.iter().any(|field| {
                    field.kind == storyforge_core::SheetFieldKind::Resource
                        && field.source == "resources.ww.resource.hit-dice"
                })
            }));
        }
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
            let lightning_fast = ruleset
                .catalog
                .features
                .iter()
                .find(|feature| {
                    feature.id.as_str() == "ww.feature.school.charms.lightning-fast-wand"
                })
                .expect("Charms should define Lightning-Fast Wand");
            assert!(lightning_fast.effects.contains(
                &storyforge_core::AtomicEffect::GrantMetamagicOption(
                    ContentId::new("ww.metamagic.quickened-spell").unwrap()
                )
            ));
            assert!(
                lightning_fast.effects.contains(
                    &storyforge_core::AtomicEffect::AllowLeveledActionSpellAfterQuickened
                )
            );
            let accelerated_recovery = ruleset
                .catalog
                .features
                .iter()
                .find(|feature| {
                    feature.id.as_str() == "ww.feature.school.healing.accelerated-recovery"
                })
                .expect("Healing should define Accelerated Recovery");
            assert_eq!(
                accelerated_recovery.effects,
                [storyforge_core::AtomicEffect::BonusSpellHealing {
                    minimum_spell_level: 1,
                    base_bonus: 2,
                    bonus_per_spell_level: 1,
                }]
            );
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
                    let mut expected_grants = vec![LevelUpChoiceGrant {
                        category: ContentId::new(category_id)
                            .expect("category IDs should be valid"),
                        prerequisites: Vec::new(),
                        required_when: None,
                        minimum: 1,
                        maximum: 1,
                        spell_level: None,
                    }];
                    if level == 10 {
                        let school_prerequisite = RulePredicate::HasOption(
                            ContentId::new("ww.school.magizoology").unwrap(),
                        );
                        let survivalist_requirement = RulePredicate::HasFeature(
                            ContentId::new("ww.feature.school.magizoology.survivalist").unwrap(),
                        );
                        expected_grants.extend([
                            LevelUpChoiceGrant {
                                category: ContentId::new(
                                    "ww.category.survivalist_skill_proficiency",
                                )
                                .unwrap(),
                                prerequisites: vec![school_prerequisite.clone()],
                                required_when: Some(survivalist_requirement.clone()),
                                minimum: 1,
                                maximum: 1,
                                spell_level: None,
                            },
                            LevelUpChoiceGrant {
                                category: ContentId::new("ww.category.survivalist_skill_expertise")
                                    .unwrap(),
                                prerequisites: vec![school_prerequisite],
                                required_when: Some(survivalist_requirement),
                                minimum: 1,
                                maximum: 1,
                                spell_level: None,
                            },
                        ]);
                    }
                    assert_eq!(
                        row.feature_choices, expected_grants,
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
                                required_when: None,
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
                                required_when: None,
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
                                required_when: None,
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
    fn preparation_capacity_validates_policy_formulas_and_full_tables() {
        let mut ruleset = load_ruleset(&ruleset_path("wands-wizards")).unwrap();
        ruleset.catalog.magic_profiles[0].preparation_capacity = Some(
            storyforge_core::PreparedSpellCapacity::ClassLevelTable(vec![4, 0]),
        );
        let has_invalid = |ruleset: &_| {
            validate_ruleset(ruleset)
                .iter()
                .any(|d| d.code == "ruleset.invalid-preparation-capacity")
        };
        assert!(has_invalid(&ruleset));
        ruleset.catalog.magic_profiles[0].preparation = SpellPreparation::Prepared { capacity: 1 };
        assert!(has_invalid(&ruleset));
        ruleset.catalog.magic_profiles[0].preparation_capacity =
            Some(storyforge_core::PreparedSpellCapacity::Formula(
                RuleFormula::AbilityModifier(ContentId::new("missing.ability").unwrap()),
            ));
        assert!(
            validate_ruleset(&ruleset)
                .iter()
                .any(|d| d.code == "ruleset.missing-reference")
        );
        ruleset.catalog.magic_profiles[0].preparation_capacity = Some(
            storyforge_core::PreparedSpellCapacity::ClassLevelTable(vec![4; 20]),
        );
        assert!(validate_ruleset(&ruleset).is_empty());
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
        for ruleset in [&classic, &revised, &wizarding] {
            assert_eq!(
                ruleset.catalog.runtime_capabilities.as_ref(),
                Some(&ruleset.manifest.capabilities)
            );
        }
    }

    #[test]
    fn srd_second_wind_uses_fighter_level_and_edition_recovery() {
        for edition in ["2014", "2024"] {
            for root in [
                ruleset_path(&format!("dnd-5e-{edition}-srd")),
                Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join(format!("../../campaigns/srd-{edition}-wizard/ruleset")),
            ] {
                let ruleset = load_ruleset(&root).unwrap();
                let catalog = &ruleset.catalog;
                let fighter = catalog
                    .classes
                    .iter()
                    .find(|class| class.title == "Fighter")
                    .unwrap();
                let resource = catalog
                    .resources
                    .iter()
                    .find(|resource| resource.title == "Second Wind")
                    .unwrap();
                let feature = catalog
                    .features
                    .iter()
                    .find(|feature| feature.title == "Second Wind")
                    .unwrap();
                let profile = catalog
                    .magic_profiles
                    .iter()
                    .find(|profile| profile.class_id == fighter.id)
                    .unwrap();
                assert!(
                    profile
                        .progression_at(1)
                        .unwrap()
                        .feature_grants
                        .contains(&feature.id)
                );
                assert_eq!(
                    resource.recovery.as_deref(),
                    Some(if edition == "2014" {
                        "short-or-long-rest"
                    } else {
                        "long-rest"
                    })
                );
                assert_eq!(
                    resource
                        .short_rest_recovery
                        .as_ref()
                        .map(|recovery| recovery.amount),
                    (edition == "2024").then_some(1)
                );
                for level in [1, 3, 4, 9, 10, 20] {
                    let mut character = storyforge_core::CharacterAggregate::new(
                        ruleset.manifest.id.clone(),
                        ruleset.fingerprint.clone(),
                    );
                    for ability in &catalog.abilities {
                        character.abilities.insert(ability.id.clone(), 13);
                    }
                    character.classes.push(storyforge_core::ClassLevel {
                        class_id: fighter.id.clone(),
                        level,
                        hit_die: 10,
                    });
                    let derived = storyforge_core::derive_character(&character, catalog).unwrap();
                    let expected = if edition == "2014" {
                        1
                    } else if level < 4 {
                        2
                    } else if level < 10 {
                        3
                    } else {
                        4
                    };
                    assert_eq!(
                        derived.resources[&resource.id].maximum, expected,
                        "{edition} Fighter {level}"
                    );
                }
            }
        }
    }

    #[test]
    fn srd_multiclass_entry_requires_both_classes_ability_scores() {
        for edition in ["2014", "2024"] {
            for root in [
                ruleset_path(&format!("dnd-5e-{edition}-srd")),
                Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join(format!("../../campaigns/srd-{edition}-wizard/ruleset")),
            ] {
                let ruleset = load_ruleset(&root).unwrap();
                let catalog = &ruleset.catalog;
                let fighter = catalog
                    .classes
                    .iter()
                    .find(|class| class.title == "Fighter")
                    .unwrap();
                let wizard = catalog
                    .classes
                    .iter()
                    .find(|class| class.title == "Wizard")
                    .unwrap();
                let ability = |name: &str| ContentId::new(format!("core.ability.{name}")).unwrap();
                let mut character = storyforge_core::CharacterAggregate::new(
                    ruleset.manifest.id.clone(),
                    ruleset.fingerprint.clone(),
                );
                character.abilities.insert(ability("strength"), 13);
                character.abilities.insert(ability("dexterity"), 12);
                character.abilities.insert(ability("intelligence"), 12);
                character
                    .add_class_level(wizard, &ruleset.manifest.capabilities, catalog)
                    .unwrap();
                assert!(
                    character
                        .validate_class_level(fighter, &ruleset.manifest.capabilities, catalog)
                        .is_err()
                );
                character.abilities.insert(ability("intelligence"), 13);
                character.abilities.insert(ability("strength"), 12);
                assert!(
                    character
                        .validate_class_level(fighter, &ruleset.manifest.capabilities, catalog)
                        .is_err()
                );
                character.abilities.insert(ability("dexterity"), 13);
                character
                    .add_class_level(fighter, &ruleset.manifest.capabilities, catalog)
                    .unwrap();

                character.classes.reverse();
                character.abilities.insert(ability("strength"), 12);
                character.abilities.insert(ability("dexterity"), 12);
                character
                    .classes
                    .retain(|class| class.class_id == fighter.id);
                assert!(
                    character
                        .validate_class_level(wizard, &ruleset.manifest.capabilities, catalog)
                        .is_err()
                );
            }
        }
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "the test verifies complete entry, replay, and resume for both editions"
    )]
    fn srd_wizard_multiclass_entry_grants_spellbook_and_replays() {
        for edition in ["2014", "2024"] {
            let ruleset = load_ruleset(&ruleset_path(&format!("dnd-5e-{edition}-srd"))).unwrap();
            let catalog = &ruleset.catalog;
            let fighter = catalog
                .classes
                .iter()
                .find(|class| class.title == "Fighter")
                .unwrap();
            let wizard = catalog
                .classes
                .iter()
                .find(|class| class.title == "Wizard")
                .unwrap();
            let mut character = storyforge_core::CharacterAggregate::new(
                ruleset.manifest.id.clone(),
                ruleset.fingerprint.clone(),
            );
            for ability in &catalog.abilities {
                character.abilities.insert(ability.id.clone(), 13);
            }
            character
                .add_class_level(fighter, &ruleset.manifest.capabilities, catalog)
                .unwrap();
            character.experience = 900;
            let profile = catalog
                .magic_profiles
                .iter()
                .find(|profile| profile.class_id == wizard.id)
                .unwrap();
            let grants: BTreeSet<_> = profile
                .spell_grants
                .iter()
                .filter(|grant| grant.source == wizard.id)
                .flat_map(|grant| &grant.spells)
                .collect();
            let spells = |level| {
                catalog
                    .spells
                    .iter()
                    .filter(|spell| spell.level == level && grants.contains(&spell.id))
                    .map(|spell| spell.id.clone())
                    .collect::<Vec<_>>()
            };
            let selection = storyforge_core::LevelUpSelection {
                class_id: wizard.id.clone(),
                roll_hit_points: false,
                new_cantrips: spells(0).into_iter().take(3).collect(),
                new_spells: spells(1).into_iter().take(6).collect(),
                replacements: Vec::new(),
                new_metamagic: Vec::new(),
                new_feature_choices: std::collections::BTreeMap::new(),
            };
            let mut state = storyforge_core::GameState::new(ContentId::new("test.scene").unwrap());
            state.character = Some(character);
            let mut replayed = state.clone();
            let mut engine = storyforge_core::GameEngine::new_with_magic_rules(
                state,
                42,
                storyforge_core::InventoryRules::default(),
                catalog.clone(),
                storyforge_core::LootRules::default(),
                storyforge_core::MagicRules::default(),
            );
            let events =
                engine.dispatch(storyforge_core::GameCommand::LevelUp(Box::new(selection)));
            assert!(
                matches!(
                    events.as_slice(),
                    [storyforge_core::GameEvent::CharacterLeveledUp {
                        previous_level: 0,
                        current_level: 1,
                        ..
                    }]
                ),
                "{edition}: {events:?}"
            );
            let character = engine.state().character.as_ref().unwrap();
            assert_eq!(character.classes.len(), 2);
            assert_eq!(character.spellcasting.known_spells.len(), 9);
            assert_eq!(
                character
                    .spellcasting
                    .casting_ability
                    .as_ref()
                    .unwrap()
                    .as_str(),
                "core.ability.intelligence"
            );
            assert!(
                character
                    .inventory
                    .iter()
                    .any(|item| item.as_str() == format!("srd{edition}.item.spellbook"))
            );
            assert!(
                character
                    .features
                    .iter()
                    .any(|feature| feature.as_str()
                        == format!("srd{edition}.feature.arcane-recovery"))
            );
            storyforge_core::apply_events_with_magic_rules(
                &mut replayed,
                &events,
                &storyforge_core::InventoryRules::default(),
                &storyforge_core::LootRules::default(),
                catalog,
                &storyforge_core::MagicRules::default(),
            );
            assert_eq!(replayed.character, engine.state().character);
            let saved: storyforge_core::GameState =
                ron::from_str(&ron::to_string(engine.state()).unwrap()).unwrap();
            assert_eq!(saved.character, engine.state().character);
        }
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
            armor_proficiency: None,
            armor_strength_requirement: None,
            equipped_skill_disadvantage: None,
            weapon_profile: None,
        });

        let diagnostics = validate_ruleset(&ruleset);

        assert!(diagnostics.iter().any(|diagnostic| {
            diagnostic.code == "ruleset.invalid-item"
                && diagnostic.message.contains("ww.item.untitled")
        }));
    }

    #[test]
    fn validation_should_require_an_armor_slot_for_armor_proficiency() {
        let mut ruleset = load_ruleset(&ruleset_path("dnd-5e-2014-srd")).unwrap();
        let shield = ruleset
            .catalog
            .items
            .iter_mut()
            .find(|item| item.id.as_str() == "srd2014.item.shield")
            .unwrap();
        shield.inventory.as_mut().unwrap().equipment_slot = Some(EquipmentSlot::Weapon);

        assert!(validate_ruleset(&ruleset).iter().any(|diagnostic| {
            diagnostic.code == "ruleset.invalid-armor-proficiency-profile"
                && diagnostic.message.contains("srd2014.item.shield")
        }));
    }

    #[test]
    fn validation_should_require_a_valid_profile_for_weapon_slot_items() {
        let mut ruleset = load_ruleset(&ruleset_path("wands-wizards")).unwrap();
        ruleset.catalog.items.push(ItemDefinition {
            id: ContentId::new("test.item.training-sword").unwrap(),
            title: "Training sword".to_owned(),
            kind: ItemKind::Equipment,
            description: String::new(),
            tags: BTreeSet::new(),
            modifiers: std::collections::BTreeMap::new(),
            use_effects: std::collections::BTreeMap::new(),
            inventory: Some(InventoryItemRules {
                slot_cost: 1,
                stack_limit: None,
                quest_item: false,
                equipment_slot: Some(EquipmentSlot::Weapon),
                equipment_requirements: Vec::new(),
                requires_attunement: false,
                attunement_requirements: Vec::new(),
                incompatible_equipment_tags: BTreeSet::new(),
            }),
            armor_proficiency: None,
            armor_strength_requirement: None,
            equipped_skill_disadvantage: None,
            weapon_profile: Some(WeaponProfile {
                attack_ability: Ability::Strength,
                damage_dice: vec![DiceGroup { count: 1, sides: 6 }],
                damage_type: ContentId::new("core.damage.slashing").unwrap(),
                reach_feet: 10,
                normal_range_feet: None,
                light: false,
                two_handed: false,
                proficiency: ContentId::new("test.weapon.simple").unwrap(),
                magical: false,
            }),
        });

        assert!(
            !validate_ruleset(&ruleset)
                .iter()
                .any(|diagnostic| { diagnostic.code == "ruleset.invalid-item-weapon-profile" })
        );
        ruleset
            .catalog
            .items
            .last_mut()
            .unwrap()
            .weapon_profile
            .as_mut()
            .unwrap()
            .damage_dice[0]
            .count = 0;

        assert!(
            validate_ruleset(&ruleset)
                .iter()
                .any(|diagnostic| { diagnostic.code == "ruleset.invalid-item-weapon-profile" })
        );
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
    fn srd_dispel_magic_uses_all_spell_dispels_and_creature_range() {
        for (root, spell_id, wizard_id) in [
            (
                ruleset_path("dnd-5e-2014-srd"),
                "srd2014.spell.dispel-magic",
                "srd2014.class.wizard",
            ),
            (
                Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join("../../campaigns/srd-2014-wizard/ruleset"),
                "srd2014.spell.dispel-magic",
                "srd2014.class.wizard",
            ),
            (
                ruleset_path("dnd-5e-2024-srd"),
                "srd2024.spell.dispel-magic",
                "srd2024.class.wizard",
            ),
            (
                Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join("../../campaigns/srd-2024-wizard/ruleset"),
                "srd2024.spell.dispel-magic",
                "srd2024.class.wizard",
            ),
        ] {
            let ruleset = load_ruleset(&root).unwrap();
            let spell = ruleset
                .catalog
                .spells
                .iter()
                .find(|spell| spell.id.as_str() == spell_id)
                .unwrap();
            assert_eq!(spell.level, 3);
            assert_eq!(
                spell.casting.targets,
                storyforge_core::SpellTargets::CreatureWithin { feet: 120 }
            );
            assert_eq!(spell.effects, [SpellEffect::DispelAllSpells]);
            assert!(ruleset.catalog.magic_profiles.iter().any(|profile| {
                profile.class_id.as_str() == wizard_id
                    && profile
                        .spell_grants
                        .iter()
                        .any(|grant| grant.spells.contains(&spell.id))
            }));
        }
    }

    #[test]
    fn always_prepared_free_casts_require_the_spell_base_level() {
        let mut ruleset = load_ruleset(&ruleset_path("dnd-5e-2024-srd")).unwrap();
        assert!(validate_ruleset(&ruleset).is_empty());
        let option = ruleset
            .catalog
            .options
            .iter_mut()
            .find(|option| option.id.as_str() == "srd2024.spell.fireball")
            .unwrap();
        let AtomicEffect::GrantFreeSpellCast { cast_level, .. } = &mut option.effects[0] else {
            panic!("Signature Spell should grant a free cast");
        };
        *cast_level = 4;
        assert!(
            validate_ruleset(&ruleset)
                .iter()
                .any(|diagnostic| diagnostic.code == "ruleset.invalid-free-spell-cast")
        );
    }

    #[test]
    fn deferred_feature_categories_require_a_matching_class_grant() {
        let mut ruleset = load_ruleset(&ruleset_path("dnd-5e-2024-srd")).unwrap();
        assert!(validate_ruleset(&ruleset).is_empty());
        let profile = ruleset
            .catalog
            .magic_profiles
            .iter_mut()
            .find(|profile| profile.class_id.as_str() == "srd2024.class.wizard")
            .unwrap();
        profile.class_progression[1].feature_choices.clear();
        assert!(
            validate_ruleset(&ruleset)
                .iter()
                .any(|diagnostic| diagnostic.code == "ruleset.invalid-deferred-feature-choice")
        );
    }

    #[test]
    fn deferred_recipe_categories_reject_non_recipe_effects() {
        let root =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo/ruleset");
        let mut ruleset = load_ruleset(&root).expect("Academy ruleset should load");
        let option = ruleset
            .catalog
            .options
            .iter_mut()
            .find(|option| {
                option.id.as_str() == "ww.recipe-choice.common.antidote-of-common-poisons"
            })
            .unwrap();
        option.effects.clear();
        assert!(
            validate_ruleset(&ruleset)
                .iter()
                .any(|diagnostic| diagnostic.code == "ruleset.invalid-deferred-recipe-choice")
        );
    }

    #[test]
    fn potioneer_recipe_choices_follow_the_background_and_record_recipe_ids() {
        let roots = [
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo/ruleset"),
            ruleset_path("wands-wizards"),
        ];
        for root in roots {
            let ruleset = load_ruleset(&root).expect("W&W ruleset should load");
            let mut draft = CharacterCreationState::new(42);
            for (category_id, sample_recipe) in [
                (
                    "ww.category.common-potion-recipe",
                    "ww.recipe.star-grass-salve",
                ),
                (
                    "ww.category.uncommon-potion-recipe",
                    "ww.recipe.wiggenweld-potion",
                ),
            ] {
                let category = ruleset
                    .catalog
                    .creation_categories
                    .iter()
                    .find(|category| category.id.as_str() == category_id)
                    .expect("recipe category should exist");
                assert_eq!((category.minimum, category.maximum), (1, 1));
                let mut found_sample = false;
                for id in &category.options {
                    let option = ruleset
                        .catalog
                        .options
                        .iter()
                        .find(|option| &option.id == id)
                        .expect("recipe choice should exist");
                    assert_eq!(option.category, category.id);
                    assert!(!creation_predicate_matches(
                        &draft,
                        &option.prerequisites[0],
                        &ruleset.catalog.options,
                        &ruleset.catalog.features
                    ));
                    let [AtomicEffect::LearnRecipe(recipe)] = option.effects.as_slice() else {
                        panic!("recipe choice must grant exactly one recipe");
                    };
                    found_sample |= recipe.as_str() == sample_recipe;
                }
                assert!(found_sample, "missing {sample_recipe}");
            }
            draft.draft.selections.insert(
                ContentId::new("ww.category.background").unwrap(),
                vec![ContentId::new("ww.background.potioneer").unwrap()],
            );
            assert!(creation_predicate_matches(
                &draft,
                &RulePredicate::HasOption(ContentId::new("ww.background.potioneer").unwrap()),
                &ruleset.catalog.options,
                &ruleset.catalog.features
            ));
            for step in ruleset.catalog.creation_steps.iter().filter(|step| {
                matches!(&step.kind, CreationStepKind::Category(id) if id.as_str().ends_with("-potion-recipe"))
            }) {
                assert!(creation_step_is_available(&draft, step, &ruleset.catalog.options, &ruleset.catalog.features));
            }
        }
    }

    #[test]
    fn changing_background_removes_potioneer_recipe_choices() {
        let path =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo/ruleset");
        let ruleset = load_ruleset(&path).expect("Academy ruleset should load");
        let catalog = CreationCatalog {
            steps: &ruleset.catalog.creation_steps,
            categories: &ruleset.catalog.creation_categories,
            options: &ruleset.catalog.options,
            abilities: &ruleset.catalog.abilities,
            features: &ruleset.catalog.features,
            ..CreationCatalog::default()
        };
        let mut draft = CharacterCreationState::new(42);
        draft.stage = CreationStage::Configured;
        draft.draft.selections.insert(
            ContentId::new("ww.category.background").unwrap(),
            vec![ContentId::new("ww.background.potioneer").unwrap()],
        );
        for (step_id, category_id, option_id) in [
            (
                "ww.step.common-potion-recipe",
                "ww.category.common-potion-recipe",
                "ww.recipe-choice.common.star-grass-salve",
            ),
            (
                "ww.step.uncommon-potion-recipe",
                "ww.category.uncommon-potion-recipe",
                "ww.recipe-choice.uncommon.wiggenweld-potion",
            ),
        ] {
            draft.configured_step = catalog
                .steps
                .iter()
                .position(|step| step.id.as_str() == step_id)
                .unwrap();
            let command = CreationCommand::ChooseConfiguredOption {
                category: ContentId::new(category_id).unwrap(),
                option: ContentId::new(option_id).unwrap(),
            };
            let events = handle_creation_command_with_catalog(&draft, &command, catalog);
            assert!(matches!(
                events.as_slice(),
                [CreationEvent::ConfiguredOptionSelected { .. }]
            ));
            apply_creation_events(&mut draft, &events);
        }
        draft.configured_step = catalog
            .steps
            .iter()
            .position(|step| step.id.as_str() == "ww.step.background")
            .unwrap();
        let events = handle_creation_command_with_catalog(
            &draft,
            &CreationCommand::ChooseConfiguredOption {
                category: ContentId::new("ww.category.background").unwrap(),
                option: ContentId::new("ww.background.artist").unwrap(),
            },
            catalog,
        );
        apply_creation_events(&mut draft, &events);
        assert!(
            draft
                .draft
                .selections
                .get(&ContentId::new("ww.category.common-potion-recipe").unwrap())
                .is_none_or(Vec::is_empty)
        );
        assert!(
            draft.draft.selections[&ContentId::new("ww.category.uncommon-potion-recipe").unwrap()]
                .is_empty()
        );
    }

    #[test]
    fn potioneer_background_grants_its_source_tool_proficiency_and_kit() {
        let ruleset_roots = [
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo/ruleset"),
            ruleset_path("wands-wizards"),
        ];
        let potioneer = ContentId::new("ww.background.potioneer").unwrap();
        let potion_making_kit = ContentId::new("ww.item.potioneers-kit").unwrap();
        let notebook = ContentId::new("ww.item.recipe-notebook").unwrap();

        for root in ruleset_roots {
            let ruleset = load_ruleset(&root).expect("W&W ruleset should load");
            let item = ruleset
                .catalog
                .items
                .iter()
                .find(|item| item.id == potion_making_kit)
                .expect("both packs should define the Potioneer's Kit");
            assert_eq!(item.kind, ItemKind::Tool);

            let option = ruleset
                .catalog
                .options
                .iter()
                .find(|option| option.id == potioneer)
                .expect("both packs should offer the Potioneer background");
            assert!(option.effects.contains(&AtomicEffect::GrantProficiency {
                domain: ProficiencyDomain::Tool,
                id: potion_making_kit.clone(),
            }));
            assert!(
                option
                    .effects
                    .contains(&AtomicEffect::GrantItem(potion_making_kit.clone()))
            );
            assert!(
                option
                    .effects
                    .contains(&AtomicEffect::GrantItem(notebook.clone()))
            );

            let mut character =
                CharacterAggregate::new(ruleset.manifest.id.clone(), ruleset.fingerprint.clone());
            apply_option(&mut character, option, &ruleset.catalog)
                .expect("the source-defined background should apply");
            assert!(character.inventory.contains(&potion_making_kit));
            assert!(character.inventory.contains(&notebook));
            assert!(
                character
                    .proficiencies
                    .get(&ProficiencyDomain::Tool)
                    .is_some_and(|tools| tools.contains(&potion_making_kit))
            );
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
                | RulePredicate::HasSkillProficiency(_)
                | RulePredicate::HasToolProficiency(_)
                | RulePredicate::HasArmorProficiency(_)
                | RulePredicate::HasLanguageProficiency(_)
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
                !creation_step_is_available(
                    &creation,
                    step,
                    &ruleset.catalog.options,
                    &ruleset.catalog.features
                ),
                "{step_id} should stay hidden until a wand is selected"
            );

            creation.draft.selections.insert(
                ContentId::new("ww.category.wand").unwrap(),
                vec![ContentId::new("ww.wand.pine-unicorn").unwrap()],
            );
            assert!(creation_step_is_available(
                &creation,
                step,
                &ruleset.catalog.options,
                &ruleset.catalog.features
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
                ("ww.spell.tarantallegra", 2, "Jinxes"),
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
            ("ww.school.charms", "selection", 5, "ww.spell.ne-ustio"),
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
                SpellTargets::BeingOrBeastWithin {
                    feet: 60,
                    beasts_from_slot: 4,
                }
            );
            let [
                SpellEffect::RangedSpellAttack {
                    on_hit,
                    on_hit_upcast,
                    on_hit_cantrip_scaling,
                    ..
                },
            ] = stupefy.effects.as_slice()
            else {
                panic!("Stupefy should use one ranged spell attack");
            };
            assert!(matches!(
                on_hit.as_slice(),
                [SpellEffect::ApplyCondition {
                    condition,
                    rounds: 100,
                    ..
                }] if condition.as_str() == "ww.condition.unconscious"
            ));
            assert_eq!(
                on_hit_upcast
                    .iter()
                    .map(|step| step.slot_level)
                    .collect::<Vec<_>>(),
                vec![3, 4, 5, 6]
            );
            assert!(matches!(
                on_hit_upcast[0].additional_effects.as_slice(),
                [SpellEffect::ApplyCondition { rounds: 600, .. }]
            ));
            for (step, beast_rounds) in on_hit_upcast[1..].iter().zip([100, 600, 4_800]) {
                assert!(matches!(
                    step.additional_effects.as_slice(),
                    [SpellEffect::ApplyCondition {
                        rounds: 4_800,
                        target_duration_overrides,
                        ..
                    }] if target_duration_overrides == &[storyforge_core::SpellConditionDurationOverride {
                        target_kind: storyforge_core::DuelCreatureKind::Beast,
                        rounds: beast_rounds,
                    }]
                ));
            }
            assert!(on_hit_cantrip_scaling.is_empty());
            assert!(stupefy.description.contains("target a beast"));
            assert!(stupefy.upcast.is_empty());

            let rennervate = find_spell("ww.spell.rennervate");
            assert_eq!(
                rennervate.casting.targets,
                SpellTargets::VisibleBeingWithin { feet: 10 }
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
                    SpellEffect::RemoveOneCondition {
                        conditions,
                        must_meet_source_spell_level,
                    }
                ] if dice == &[DiceGroup { count: 1, sides: 8 }]
                    && *must_meet_source_spell_level
                    && conditions.iter().map(ContentId::as_str).collect::<Vec<_>>()
                        == [
                            "ww.condition.conjunctivia",
                            "ww.condition.melofors",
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
                [
                    SpellEffect::CastingAbilityHealing {
                        dice,
                        ability_modifier_multiplier: 2,
                        target_hp_at_most_percent: Some(50),
                        ..
                    },
                    SpellEffect::ApplyCondition { condition, rounds, .. },
                ] if dice.is_empty()
                    && condition.as_str() == "ww.condition.ferula-bandaged"
                    && *rounds == 100
            ));
            assert!(ferula.description.contains("For 10 minutes"));
            assert!(ferula.description.contains("Wisdom (Medicine)"));
            let bandaged = ruleset
                .catalog
                .conditions
                .iter()
                .find(|condition| condition.id.as_str() == "ww.condition.ferula-bandaged")
                .expect("Ferula should define its bandaging condition");
            assert!(matches!(
                bandaged.stabilization_check.as_ref(),
                Some(check)
                    if check.ability == storyforge_core::Ability::Wisdom
                        && check.skill.as_str() == "ww.skill.medicine"
                        && check.dc == 10
                        && check.mode == storyforge_core::RollMode::Advantage
                        && check.hit_points_on_success == 1
            ));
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
                    && condition.movement_restriction
                        == Some(storyforge_core::MovementRestriction::Halved)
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

    #[expect(
        clippy::too_many_lines,
        reason = "the source assertions cover both Sectumsempra catalogs and save branches"
    )]
    #[test]
    fn sectumsempra_matches_pdf_page_86_attack_saves_damage_and_upcasting() {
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
                .find(|spell| spell.id.as_str() == "ww.spell.sectumsempra")
                .expect("W&W pack should include Sectumsempra");
            assert_eq!(spell.level, 4);
            assert_eq!(spell.school, "Jinxes");
            assert_eq!(
                spell.casting.targets,
                SpellTargets::OpponentWithin { feet: 60 }
            );
            let [
                SpellEffect::RangedSpellAttack {
                    on_hit,
                    on_hit_upcast,
                    on_hit_cantrip_scaling,
                    ..
                },
            ] = spell.effects.as_slice()
            else {
                panic!("Sectumsempra should make one ranged spell attack")
            };
            assert!(on_hit_upcast.is_empty());
            assert!(on_hit_cantrip_scaling.is_empty());
            let [
                SpellEffect::SavingThrow {
                    ability,
                    on_success,
                    on_failure,
                    half_damage_on_success,
                    upcast,
                },
            ] = on_hit.as_slice()
            else {
                panic!("a Sectumsempra hit should require one saving throw")
            };
            assert_eq!(ability.as_str(), "core.ability.constitution");
            assert!(*half_damage_on_success);

            let assert_branch = |branch: &[SpellEffect]| {
                let [
                    SpellEffect::Damage {
                        dice, damage_type, ..
                    },
                    SpellEffect::ApplyCondition {
                        condition,
                        rounds,
                        ends_on_save,
                        damage_at_target_turn_end,
                        ..
                    },
                ] = branch
                else {
                    panic!("each save outcome should apply immediate and delayed damage")
                };
                assert_eq!(
                    dice,
                    &[DiceGroup {
                        count: 10,
                        sides: 6
                    }]
                );
                assert_eq!(damage_type.as_str(), "ww.damage.slashing");
                assert_eq!(condition.as_str(), "ww.condition.sectumsempra");
                assert_eq!(*rounds, 1);
                assert!(ends_on_save.is_none());
                let damage = damage_at_target_turn_end
                    .as_ref()
                    .expect("the wound should schedule its next-turn damage");
                assert_eq!(damage.dice, [DiceGroup { count: 5, sides: 6 }]);
                assert_eq!(damage.damage_type.as_str(), "ww.damage.slashing");
            };
            assert_branch(on_success);
            assert_branch(on_failure);
            assert_eq!(
                upcast
                    .iter()
                    .map(|step| step.slot_level)
                    .collect::<Vec<_>>(),
                [5, 6, 7, 8, 9]
            );
            assert!(upcast.iter().all(|step| {
                matches!(
                    step.additional_effects.as_slice(),
                    [SpellEffect::Damage { dice, damage_type, .. }]
                        if dice == &[DiceGroup { count: 2, sides: 6 }]
                            && damage_type.as_str() == "ww.damage.slashing"
                )
            }));
            assert!(
                ruleset
                    .catalog
                    .conditions
                    .iter()
                    .any(|condition| { condition.id.as_str() == "ww.condition.sectumsempra" })
            );
        }
    }

    #[test]
    fn melofors_matches_pdf_save_duration_and_blinded_deafened_rules() {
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
                .find(|spell| spell.id.as_str() == "ww.spell.melofors")
                .expect("W&W pack should include Melofors");
            assert_eq!(spell.level, 3);
            assert_eq!(spell.school, "Transfiguration");
            assert_eq!(
                spell.casting.targets,
                SpellTargets::VisibleCreatureWithin { feet: 60 }
            );
            assert!(
                spell
                    .description
                    .contains("extra targets from higher slots are not modeled")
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
                panic!("Melofors should use one Wisdom saving throw")
            };
            assert_eq!(ability.as_str(), "core.ability.wisdom");
            assert!(on_success.is_empty());
            assert!(!half_damage_on_success);
            assert!(upcast.is_empty());
            assert!(matches!(
                on_failure.as_slice(),
                [SpellEffect::ApplyCondition {
                    condition,
                    rounds: 10,
                    ends_on_save: Some(ability),
                    damage_at_target_turn_end: None,
                    ..
                }] if condition.as_str() == "ww.condition.melofors"
                    && ability.as_str() == "core.ability.wisdom"
            ));
            assert!(ruleset.catalog.conditions.iter().any(|condition| {
                condition.id.as_str() == "ww.condition.melofors"
                    && condition
                        .description
                        .contains("Hearing-dependent checks are not modeled")
                    && condition
                        .tags
                        .contains(&storyforge_core::ConditionTag::Blinded)
                    && condition
                        .tags
                        .contains(&storyforge_core::ConditionTag::Deafened)
                    && condition.attack_rolls_against == Some(storyforge_core::RollMode::Advantage)
                    && condition.attack_rolls_by == Some(storyforge_core::RollMode::Disadvantage)
                    && !condition.prevents_actions
            }));
        }
    }

    #[test]
    fn confringo_matches_pdf_page_69_damage_save_and_upcasting_in_both_wands_packs() {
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
                .find(|spell| spell.id.as_str() == "ww.spell.confringo")
                .expect("W&W pack should include Confringo");
            assert_eq!(spell.level, 3);
            assert_eq!(spell.school, "Jinxes");
            assert_eq!(
                spell.casting.targets,
                SpellTargets::VisibleCreatureWithin { feet: 90 }
            );
            assert!(spell.description.contains("10-foot-radius sphere"));
            assert!(
                spell
                    .description
                    .contains("igniting unattended flammable objects")
            );
            let [
                SpellEffect::Area {
                    radius_feet,
                    radius_feet_per_slot_above,
                    effects,
                    ..
                },
            ] = spell.effects.as_slice()
            else {
                panic!("Confringo should use one duel-centered area effect")
            };
            assert_eq!(*radius_feet, 10);
            assert_eq!(*radius_feet_per_slot_above, 5);
            let [
                SpellEffect::SavingThrow {
                    ability,
                    on_success,
                    on_failure,
                    half_damage_on_success,
                    upcast,
                },
            ] = effects.as_slice()
            else {
                panic!("Confringo should use one Dexterity saving throw")
            };
            assert_eq!(ability.as_str(), "core.ability.dexterity");
            assert!(*half_damage_on_success);
            let assert_damage = |effects: &[SpellEffect]| {
                assert!(matches!(
                    effects,
                    [SpellEffect::Damage { dice, damage_type, .. }]
                        if dice == &[DiceGroup { count: 8, sides: 6 }]
                            && damage_type.as_str() == "ww.damage.fire"
                ));
            };
            assert_damage(on_success);
            assert_damage(on_failure);
            assert_eq!(
                upcast
                    .iter()
                    .map(|step| step.slot_level)
                    .collect::<Vec<_>>(),
                [4, 5, 6, 7, 8, 9]
            );
            assert!(upcast.iter().all(|step| matches!(
                step.additional_effects.as_slice(),
                [SpellEffect::Damage { dice, damage_type, .. }]
                    if dice == &[DiceGroup { count: 1, sides: 6 }]
                        && damage_type.as_str() == "ww.damage.fire"
            )));
        }
    }

    #[test]
    fn riddikulus_changes_only_visible_boggarts_in_both_packs() {
        for root in [
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../rulesets/wands-wizards"),
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo/ruleset"),
        ] {
            let catalog = load_ruleset(&root).unwrap().catalog;
            let spell = catalog
                .spells
                .iter()
                .find(|spell| spell.id.as_str() == "ww.spell.riddikulus")
                .unwrap();
            assert_eq!(spell.level, 1);
            assert_eq!(
                spell.casting.targets,
                SpellTargets::VisibleCreatureKindWithin {
                    feet: 30,
                    kind: storyforge_core::DuelCreatureKind::Boggart,
                }
            );
            let [SpellEffect::ApplyCondition { condition, .. }] = spell.effects.as_slice() else {
                panic!("Riddikulus should transform its target without a saving throw");
            };
            assert!(catalog.conditions.iter().any(|entry| {
                entry.id == *condition
                    && entry
                        .tags
                        .contains(&storyforge_core::ConditionTag::PersistentForm)
            }));
        }
    }

    #[test]
    fn crinus_muto_has_a_timed_describable_self_effect_in_both_packs() {
        for root in [
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../rulesets/wands-wizards"),
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo/ruleset"),
        ] {
            let catalog = load_ruleset(&root).unwrap().catalog;
            let spell = catalog
                .spells
                .iter()
                .find(|spell| spell.id.as_str() == "ww.spell.crinus-muto")
                .unwrap();
            assert_eq!(spell.level, 0);
            assert_eq!(spell.casting.targets, SpellTargets::SelfOnly);
            let [
                SpellEffect::ApplyCondition {
                    condition,
                    rounds: 600,
                    ..
                },
            ] = spell.effects.as_slice()
            else {
                panic!("Crinus Muto should apply a one-hour condition");
            };
            assert!(catalog.conditions.iter().any(|entry| {
                &entry.id == condition
                    && entry
                        .tags
                        .contains(&storyforge_core::ConditionTag::DescribableAppearance)
                    && entry
                        .tags
                        .contains(&storyforge_core::ConditionTag::InspectableDisguise)
            }));
        }
    }

    #[test]
    fn incendio_matches_pdf_page_78_initial_save_and_damage_upcasting_in_both_wands_packs() {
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
                .find(|spell| spell.id.as_str() == "ww.spell.incendio")
                .expect("W&W pack should include Incendio");
            assert_eq!(spell.level, 1);
            assert_eq!(spell.school, "Transfiguration");
            assert_eq!(
                spell.casting.targets,
                SpellTargets::VisibleCreatureWithin { feet: 90 }
            );
            assert!(spell.description.contains("Concentration"));
            assert!(spell.description.contains("repeat saves and damage"));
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
                panic!("Incendio should use one Dexterity saving throw")
            };
            assert_eq!(ability.as_str(), "core.ability.dexterity");
            assert!(*half_damage_on_success);
            let assert_damage = |effects: &[SpellEffect]| {
                assert!(matches!(
                    effects,
                    [SpellEffect::Damage { dice, damage_type, .. }]
                        if dice == &[DiceGroup { count: 3, sides: 6 }]
                            && damage_type.as_str() == "ww.damage.fire"
                ));
            };
            assert_damage(on_success);
            assert_damage(on_failure);
            assert_eq!(
                upcast
                    .iter()
                    .map(|step| step.slot_level)
                    .collect::<Vec<_>>(),
                [3, 4, 5, 6, 7, 8, 9]
            );
            assert!(upcast.iter().all(|step| matches!(
                step.additional_effects.as_slice(),
                [SpellEffect::Damage { dice, damage_type, .. }]
                    if dice == &[DiceGroup { count: 2, sides: 6 }]
                        && damage_type.as_str() == "ww.damage.fire"
            )));
            if root
                .file_name()
                .is_some_and(|name| name.to_string_lossy() == "ruleset")
            {
                for id in [
                    "ww.magic.willpower-incendio",
                    "ww.magic.technique-incendio",
                    "ww.magic.intellect-incendio",
                ] {
                    let choice = ruleset
                        .catalog
                        .options
                        .iter()
                        .find(|choice| choice.id.as_str() == id)
                        .expect("Academy should expose Incendio for each Casting Style");
                    assert!(choice.description.contains("3d6 fire damage"));
                    assert!(choice.description.contains("one creature's initial save"));
                    assert!(choice.description.contains("not modeled"));
                }
            }
        }
    }

    #[test]
    fn orbis_matches_pdf_page_82_size_gate_save_condition_and_upcasting_in_both_packs() {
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
                .find(|spell| spell.id.as_str() == "ww.spell.orbis")
                .expect("W&W pack should include Orbis");
            assert_eq!(spell.level, 2);
            assert_eq!(spell.school, "Transfiguration");
            assert!(spell.casting.concentration);
            assert!(ruleset.catalog.conditions.iter().any(|condition| {
                condition.id.as_str() == "ww.condition.orbis"
                    && condition.disadvantage_on_saves.len() == 1
                    && condition.disadvantage_on_saves[0].as_str() == "core.ability.dexterity"
                    && condition.sustained_action.as_ref().is_some_and(|action| {
                        action.title == "Crush with Orbis"
                            && action.save_ability.as_str() == "core.ability.strength"
                            && action.escape_ability.as_str() == "core.ability.strength"
                            && action.dice == (DiceGroup { count: 3, sides: 6 })
                            && action.extra_die_per_level == Some(6)
                            && action.damage_type.as_str() == "ww.damage.bludgeoning"
                    })
            }));
            assert_eq!(
                spell.casting.targets,
                SpellTargets::VisibleGroundedOpponentAtMostSizeWithin {
                    feet: 60,
                    maximum_size: storyforge_core::CreatureSize::Large,
                }
            );
            for rule in [
                "space on the ground",
                "Strength save",
                "Strength check",
                "one opponent",
            ] {
                assert!(spell.description.contains(rule), "{rule}");
            }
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
                panic!("Orbis should use one Dexterity saving throw")
            };
            assert_eq!(ability.as_str(), "core.ability.dexterity");
            assert!(on_success.is_empty());
            assert!(!half_damage_on_success);
            assert!(matches!(
                on_failure.as_slice(),
                [
                    SpellEffect::Damage { dice, damage_type, .. },
                    SpellEffect::ApplyCondition { condition, rounds: 10, .. }
                ] if dice == &[DiceGroup { count: 3, sides: 6 }]
                    && damage_type.as_str() == "ww.damage.bludgeoning"
                    && condition.as_str() == "ww.condition.orbis"
            ));
            assert_eq!(
                upcast
                    .iter()
                    .map(|step| step.slot_level)
                    .collect::<Vec<_>>(),
                [3, 4, 5, 6, 7, 8, 9]
            );
            assert!(upcast.iter().all(|step| matches!(
                step.additional_effects.as_slice(),
                [SpellEffect::Damage { dice, damage_type, .. }]
                    if dice == &[DiceGroup { count: 1, sides: 6 }]
                        && damage_type.as_str() == "ww.damage.bludgeoning"
            )));
            let condition = ruleset
                .catalog
                .conditions
                .iter()
                .find(|condition| condition.id.as_str() == "ww.condition.orbis")
                .expect("Orbis condition should be defined");
            assert_eq!(
                condition.attack_rolls_against,
                Some(storyforge_core::RollMode::Advantage)
            );
            assert_eq!(
                condition.attack_rolls_by,
                Some(storyforge_core::RollMode::Disadvantage)
            );
            assert_eq!(
                condition.movement_restriction,
                Some(storyforge_core::MovementRestriction::Stopped)
            );
        }
    }

    #[test]
    fn expulso_matches_pdf_page_73_area_push_and_damage_upcasting_in_both_wands_packs() {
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
                .find(|spell| spell.id.as_str() == "ww.spell.expulso")
                .expect("W&W pack should include Expulso");
            assert_eq!(spell.level, 3);
            assert_eq!(spell.school, "Jinxes");
            assert_eq!(
                spell.casting.targets,
                SpellTargets::VisibleCreatureWithin { feet: 90 }
            );
            assert!(spell.description.contains("unattended objects"));
            assert!(spell.description.contains("audible boom"));
            let [
                SpellEffect::Area {
                    radius_feet: 10,
                    radius_feet_per_slot_above: 0,
                    push_non_center_on_failure_feet: Some(10),
                    effects,
                },
            ] = spell.effects.as_slice()
            else {
                panic!("Expulso should use one 10-foot area with a 10-foot push")
            };
            let [
                SpellEffect::SavingThrow {
                    ability,
                    on_success,
                    on_failure,
                    half_damage_on_success: true,
                    upcast,
                },
            ] = effects.as_slice()
            else {
                panic!("Expulso should use one Constitution save")
            };
            assert_eq!(ability.as_str(), "core.ability.constitution");
            let check_damage = |branch: &[SpellEffect]| {
                assert!(matches!(
                    branch,
                    [SpellEffect::Damage { dice, damage_type, .. }]
                        if dice == &[DiceGroup { count: 4, sides: 8 }]
                            && damage_type.as_str() == "ww.damage.thunder"
                ));
            };
            check_damage(on_success);
            check_damage(on_failure);
            assert_eq!(
                upcast
                    .iter()
                    .map(|step| step.slot_level)
                    .collect::<Vec<_>>(),
                [4, 5, 6, 7, 8, 9]
            );
            assert!(upcast.iter().all(|step| matches!(
                step.additional_effects.as_slice(),
                [SpellEffect::Damage { dice, damage_type, .. }]
                    if dice == &[DiceGroup { count: 1, sides: 8 }]
                        && damage_type.as_str() == "ww.damage.thunder"
            )));
        }
    }

    #[test]
    fn point_me_points_the_casters_wand_north_in_both_wands_packs() {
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
                .find(|spell| spell.id.as_str() == "ww.spell.point-me")
                .expect("W&W pack should include Point Me");
            assert_eq!(spell.level, 0);
            assert_eq!(spell.school, "Divination");
            assert_eq!(spell.casting.targets, SpellTargets::SelfOnly);
            assert!(spell.description.contains("Advantage"));
            assert!(spell.description.contains("Wisdom (Survival)"));
            assert_eq!(spell.effects, [SpellEffect::PointWandNorth]);

            let prior_incantato = ruleset
                .catalog
                .spells
                .iter()
                .find(|spell| spell.id.as_str() == "ww.spell.prior-incantato")
                .expect("W&W pack should include Prior Incantato");
            assert_eq!(prior_incantato.level, 0);
            assert_eq!(prior_incantato.school, "Divination");
            assert_eq!(prior_incantato.casting.targets, SpellTargets::SelfOnly);
            assert!(
                prior_incantato
                    .description
                    .contains("three consecutive casts")
            );
            assert_eq!(prior_incantato.effects, [SpellEffect::PriorIncantato]);
            assert!(validate_ruleset(&ruleset).is_empty());
        }
    }

    #[test]
    fn omnifracto_targets_a_creature_and_dispels_defensive_magic_in_both_wands_packs() {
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
                .find(|spell| spell.id.as_str() == "ww.spell.omnifracto")
                .expect("W&W pack should include Omnifracto");
            assert_eq!(spell.level, 5);
            assert_eq!(spell.school, "Jinxes");
            assert_eq!(
                spell.casting.targets,
                SpellTargets::OpponentWithin { feet: 90 }
            );
            assert!(matches!(
                spell.effects.as_slice(),
                [SpellEffect::DispelSpellsByConditionTag {
                    tag: storyforge_core::ConditionTag::DefensiveMagic
                }]
            ));
            for condition_id in ["ww.condition.protego", "ww.condition.protego-maxima"] {
                let condition = ruleset
                    .catalog
                    .conditions
                    .iter()
                    .find(|condition| condition.id.as_str() == condition_id)
                    .expect("modeled Protego conditions should be present");
                assert!(
                    condition
                        .tags
                        .contains(&storyforge_core::ConditionTag::DefensiveMagic)
                );
            }
            assert!(validate_ruleset(&ruleset).is_empty());
        }
    }

    #[test]
    fn finite_incantatem_uses_the_jinxes_unravelling_magic_feature_in_both_packs() {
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
                .find(|spell| spell.id.as_str() == "ww.spell.finite-incantatem")
                .expect("W&W pack should include Finite Incantatem");
            assert_eq!(spell.level, 2);
            assert_eq!(spell.school, "Charms");
            assert!(matches!(
                spell.effects.as_slice(),
                [SpellEffect::DispelSpell {
                    automatic_spell_level: 2,
                    excludes_transfiguration: true,
                    required_school: None,
                    automatic_success_feature: Some(feature),
                }] if feature.as_str() == "ww.feature.school.jinxes.unravelling-magic"
            ));
            assert!(ruleset.catalog.features.iter().any(|feature| {
                feature.id.as_str() == "ww.feature.school.jinxes.unravelling-magic"
            }));
            assert!(ruleset.catalog.options.iter().any(|option| {
                option.id.as_str() == "ww.school_feature.jinxes.unravelling-magic"
                    && option.features.iter().any(|feature| {
                        feature.as_str() == "ww.feature.school.jinxes.unravelling-magic"
                    })
            }));
        }
    }

    #[test]
    fn reparifarge_ends_only_transfiguration_effects_in_both_wands_packs() {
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
                .find(|spell| spell.id.as_str() == "ww.spell.reparifarge")
                .expect("W&W pack should include Reparifarge");
            assert_eq!(spell.level, 2);
            assert_eq!(spell.school, "Transfiguration");
            assert_eq!(
                spell.casting.targets,
                SpellTargets::OpponentWithin { feet: 90 }
            );
            assert!(matches!(
                spell.effects.as_slice(),
                [SpellEffect::DispelSpell {
                    automatic_spell_level: 2,
                    excludes_transfiguration: false,
                    required_school: Some(school),
                    automatic_success_feature: None,
                }] if school == "Transfiguration"
            ));
            assert!(
                spell
                    .description
                    .contains("objects and non-condition effects are not modeled")
            );
            assert!(validate_ruleset(&ruleset).is_empty());
        }
    }

    #[test]
    fn srd_blur_uses_concentration_and_disadvantage_in_both_editions() {
        let roots = [
            ("2024", "../../rulesets/dnd-5e-2024-srd"),
            ("2024", "../../campaigns/srd-2024-wizard/ruleset"),
            ("2014", "../../rulesets/dnd-5e-2014-srd"),
            ("2014", "../../campaigns/srd-2014-wizard/ruleset"),
        ];
        for (edition, root) in roots {
            let root = Path::new(env!("CARGO_MANIFEST_DIR")).join(root);
            let ruleset = load_ruleset(&root).expect("SRD pack should load");
            let prefix = format!("srd{edition}");
            let blur = ruleset
                .catalog
                .spells
                .iter()
                .find(|spell| spell.id.as_str() == format!("{prefix}.spell.blur"))
                .unwrap();
            assert_eq!(blur.level, 2);
            assert_eq!(blur.casting.targets, SpellTargets::SelfOnly);
            assert!(blur.casting.concentration);
            assert!(blur.casting.verbal_component);
            assert!(!blur.casting.somatic_component);
            assert!(
                matches!(blur.effects.as_slice(), [SpellEffect::ApplyCondition {
                condition, rounds: 10, ..
            }] if condition.as_str() == format!("{prefix}.condition.blur"))
            );
            let condition = ruleset
                .catalog
                .conditions
                .iter()
                .find(|condition| condition.id.as_str() == format!("{prefix}.condition.blur"))
                .unwrap();
            assert_eq!(
                condition.attack_rolls_against,
                Some(storyforge_core::RollMode::Disadvantage)
            );
            assert!(
                ruleset
                    .catalog
                    .magic_profiles
                    .iter()
                    .flat_map(|profile| &profile.spell_grants)
                    .any(
                        |grant| grant.source.as_str() == format!("{prefix}.class.wizard")
                            && grant.spells.contains(&blur.id)
                    )
            );
        }
    }

    #[test]
    fn spell_save_disadvantage_requires_a_saving_throw() {
        let mut ruleset = load_ruleset(&ruleset_path("dnd-5e-2024-srd")).unwrap();
        let spell = ruleset
            .catalog
            .spells
            .iter_mut()
            .find(|spell| spell.id.as_str() == "srd2024.spell.magic-missile")
            .unwrap();
        spell.casting.save_disadvantage_for = Some(storyforge_core::DuelCreatureKind::Construct);
        assert!(!spell.has_valid_effects());
        assert!(
            validate_ruleset(&ruleset)
                .iter()
                .any(|diagnostic| diagnostic.code == "ruleset.invalid-spell-effect")
        );
    }

    #[test]
    fn srd_2014_stoneskin_grants_only_nonmagical_physical_resistance() {
        for root in [
            "../../rulesets/dnd-5e-2014-srd",
            "../../campaigns/srd-2014-wizard/ruleset",
        ] {
            let ruleset = load_ruleset(&Path::new(env!("CARGO_MANIFEST_DIR")).join(root)).unwrap();
            let spell = ruleset
                .catalog
                .spells
                .iter()
                .find(|spell| spell.id.as_str() == "srd2014.spell.stoneskin")
                .unwrap();
            assert_eq!(spell.level, 4);
            assert_eq!(spell.casting.targets, SpellTargets::SelfOnly);
            assert!(spell.casting.concentration);
            assert!(matches!(
                spell.effects.as_slice(),
                [SpellEffect::ApplyCondition { condition, rounds: 600, .. }]
                    if condition.as_str() == "srd2014.condition.stoneskin"
            ));
            assert!(
                ruleset
                    .catalog
                    .magic_profiles
                    .iter()
                    .flat_map(|profile| &profile.spell_grants)
                    .any(|grant| grant.source.as_str() == "srd2014.class.wizard"
                        && grant.spells.contains(&spell.id))
            );
            let mut resistances: Vec<_> = ruleset
                .catalog
                .condition_damage_resistances
                .iter()
                .filter(|resistance| resistance.condition.as_str() == "srd2014.condition.stoneskin")
                .map(|resistance| (resistance.damage_type.as_str(), resistance.nonmagical_only))
                .collect();
            resistances.sort_unstable();
            assert_eq!(
                resistances,
                [
                    ("srd2014.damage.bludgeoning", true),
                    ("srd2014.damage.piercing", true),
                    ("srd2014.damage.slashing", true),
                ]
            );
        }
    }

    #[test]
    fn srd_2014_chain_lightning_resolves_the_initial_target() {
        for root in [
            "../../rulesets/dnd-5e-2014-srd",
            "../../campaigns/srd-2014-wizard/ruleset",
        ] {
            let ruleset = load_ruleset(&Path::new(env!("CARGO_MANIFEST_DIR")).join(root)).unwrap();
            let spell = ruleset
                .catalog
                .spells
                .iter()
                .find(|spell| spell.id.as_str() == "srd2014.spell.chain-lightning")
                .unwrap();
            assert_eq!(spell.level, 6);
            assert_eq!(
                spell.casting.targets,
                SpellTargets::VisibleCreatureWithin { feet: 150 }
            );
            assert!(
                ruleset
                    .catalog
                    .magic_profiles
                    .iter()
                    .flat_map(|profile| &profile.spell_grants)
                    .any(|grant| grant.source.as_str() == "srd2014.class.wizard"
                        && grant.spells.contains(&spell.id))
            );
            for slot in [6, 7, 9] {
                let effects =
                    storyforge_core::spell_effects_for_cast_level(spell, slot, 11).unwrap();
                let [
                    SpellEffect::SavingThrow {
                        ability,
                        on_success,
                        on_failure,
                        half_damage_on_success: true,
                        ..
                    },
                ] = effects.as_slice()
                else {
                    panic!("expected a save for half damage")
                };
                assert_eq!(ability.as_str(), "core.ability.dexterity");
                assert_eq!(on_success, on_failure);
                assert!(
                    matches!(on_failure.as_slice(), [SpellEffect::Damage { dice, damage_type, .. }]
                    if dice == &[storyforge_core::DiceGroup { count: 10, sides: 8 }]
                    && damage_type.as_str() == "srd2014.damage.lightning")
                );
            }
        }
    }

    #[test]
    fn srd_2024_chain_lightning_resolves_the_initial_target() {
        for root in [
            "../../rulesets/dnd-5e-2024-srd",
            "../../campaigns/srd-2024-wizard/ruleset",
        ] {
            let ruleset = load_ruleset(&Path::new(env!("CARGO_MANIFEST_DIR")).join(root)).unwrap();
            let spell = ruleset
                .catalog
                .spells
                .iter()
                .find(|spell| spell.id.as_str() == "srd2024.spell.chain-lightning")
                .unwrap();
            assert_eq!(spell.level, 6);
            assert_eq!(
                spell.casting.targets,
                SpellTargets::VisibleCreatureWithin { feet: 150 }
            );
            assert!(
                ruleset
                    .catalog
                    .magic_profiles
                    .iter()
                    .flat_map(|profile| &profile.spell_grants)
                    .any(|grant| grant.source.as_str() == "srd2024.class.wizard"
                        && grant.spells.contains(&spell.id))
            );
            for slot in [6, 7, 9] {
                let effects =
                    storyforge_core::spell_effects_for_cast_level(spell, slot, 11).unwrap();
                let [
                    SpellEffect::SavingThrow {
                        ability,
                        on_success,
                        on_failure,
                        half_damage_on_success: true,
                        ..
                    },
                ] = effects.as_slice()
                else {
                    panic!("expected a save for half damage")
                };
                assert_eq!(ability.as_str(), "core.ability.dexterity");
                assert_eq!(on_success, on_failure);
                assert!(
                    matches!(on_failure.as_slice(), [SpellEffect::Damage { dice, damage_type, .. }]
                    if dice == &[storyforge_core::DiceGroup { count: 10, sides: 8 }]
                    && damage_type.as_str() == "srd2024.damage.lightning")
                );
            }
        }
    }

    #[test]
    fn srd_wizards_grant_ice_storm_with_edition_specific_upcasts() {
        for (edition, die, root) in [
            ("2014", 8, "../../rulesets/dnd-5e-2014-srd"),
            ("2014", 8, "../../campaigns/srd-2014-wizard/ruleset"),
            ("2024", 10, "../../rulesets/dnd-5e-2024-srd"),
            ("2024", 10, "../../campaigns/srd-2024-wizard/ruleset"),
        ] {
            let ruleset = load_ruleset(&Path::new(env!("CARGO_MANIFEST_DIR")).join(root)).unwrap();
            let spell = ruleset
                .catalog
                .spells
                .iter()
                .find(|spell| spell.id.as_str() == format!("srd{edition}.spell.ice-storm"))
                .unwrap();
            assert_eq!(spell.level, 4);
            assert_eq!(
                spell.casting.targets,
                SpellTargets::PointWithin { feet: 300 }
            );
            assert!(
                ruleset
                    .catalog
                    .magic_profiles
                    .iter()
                    .flat_map(|profile| &profile.spell_grants)
                    .any(
                        |grant| grant.source.as_str() == format!("srd{edition}.class.wizard")
                            && grant.spells.contains(&spell.id)
                    )
            );
            let [
                SpellEffect::Area {
                    radius_feet: 20,
                    effects,
                    ..
                },
                SpellEffect::CreateCombatArea {
                    kind: storyforge_core::CombatAreaKind::DifficultTerrain,
                    radius_feet: 20,
                    duration_rounds: 2,
                    range_feet: 300,
                    ..
                },
            ] = spell.effects.as_slice()
            else {
                panic!("expected a 20-foot area")
            };
            let [
                SpellEffect::SavingThrow {
                    ability,
                    on_success,
                    on_failure,
                    half_damage_on_success: true,
                    upcast,
                },
            ] = effects.as_slice()
            else {
                panic!("expected a Dexterity save for half damage")
            };
            assert_eq!(ability.as_str(), "core.ability.dexterity");
            assert_eq!(on_success, on_failure);
            assert_eq!(on_success.len(), 2);
            for (effect, count, sides, damage_type) in [
                (&on_success[0], 2, die, "bludgeoning"),
                (&on_success[1], 4, 6, "cold"),
            ] {
                assert!(
                    matches!(effect, SpellEffect::Damage { dice, damage_type: actual, .. }
                    if dice == &[storyforge_core::DiceGroup { count, sides }]
                    && actual.as_str() == format!("srd{edition}.damage.{damage_type}"))
                );
            }
            assert_eq!(upcast.len(), 5);
            for (level, step) in (5..=9).zip(upcast) {
                assert_eq!(step.slot_level, level);
                assert!(matches!(step.additional_effects.as_slice(),
                    [SpellEffect::Damage { dice, damage_type, .. }]
                        if dice == &[storyforge_core::DiceGroup { count: 1, sides: die }]
                        && damage_type.as_str() == format!("srd{edition}.damage.bludgeoning")));
            }
        }
    }

    #[test]
    fn srd_2014_wizard_grants_sunburst_with_creature_specific_saves() {
        for root in [
            "../../rulesets/dnd-5e-2014-srd",
            "../../campaigns/srd-2014-wizard/ruleset",
        ] {
            let ruleset = load_ruleset(&Path::new(env!("CARGO_MANIFEST_DIR")).join(root)).unwrap();
            let spell = ruleset
                .catalog
                .spells
                .iter()
                .find(|spell| spell.id.as_str() == "srd2014.spell.sunburst")
                .unwrap();
            assert_eq!(spell.level, 8);
            assert_eq!(
                spell.casting.targets,
                SpellTargets::PointWithin { feet: 150 }
            );
            assert_eq!(
                spell.casting.save_disadvantage_for_kinds,
                [
                    storyforge_core::DuelCreatureKind::Undead,
                    storyforge_core::DuelCreatureKind::Ooze,
                ]
            );
            assert!(
                ruleset
                    .catalog
                    .magic_profiles
                    .iter()
                    .flat_map(|profile| &profile.spell_grants)
                    .any(|grant| grant.source.as_str() == "srd2014.class.wizard"
                        && grant.spells.contains(&spell.id))
            );
            let [
                SpellEffect::Area {
                    radius_feet: 60,
                    effects,
                    ..
                },
            ] = spell.effects.as_slice()
            else {
                panic!("expected a 60-foot area")
            };
            let [
                SpellEffect::SavingThrow {
                    ability,
                    on_success,
                    on_failure,
                    half_damage_on_success: true,
                    ..
                },
            ] = effects.as_slice()
            else {
                panic!("expected a Constitution save for half damage")
            };
            assert_eq!(ability.as_str(), "core.ability.constitution");
            let [
                SpellEffect::Damage {
                    dice, damage_type, ..
                },
            ] = on_success.as_slice()
            else {
                panic!("expected radiant damage on success")
            };
            assert_eq!(
                dice,
                &[storyforge_core::DiceGroup {
                    count: 12,
                    sides: 6
                }]
            );
            assert_eq!(damage_type.as_str(), "srd2014.damage.radiant");
            let [
                damage,
                SpellEffect::ApplyCondition {
                    condition,
                    rounds: 10,
                    ends_on_save: Some(save),
                    save_timing,
                    ..
                },
            ] = on_failure.as_slice()
            else {
                panic!("expected damage and repeat-save blindness on failure")
            };
            assert_eq!(damage, &on_success[0]);
            assert_eq!(condition.as_str(), "srd2014.condition.sunburst-blinded");
            assert_eq!(save, ability);
            assert_eq!(
                *save_timing,
                storyforge_core::ConditionSaveTiming::EndOfTurn
            );
        }
    }

    #[test]
    fn srd_2024_wizard_grants_sunburst_with_repeat_blindness_save() {
        for root in [
            "../../rulesets/dnd-5e-2024-srd",
            "../../campaigns/srd-2024-wizard/ruleset",
        ] {
            let ruleset = load_ruleset(&Path::new(env!("CARGO_MANIFEST_DIR")).join(root)).unwrap();
            let spell = ruleset
                .catalog
                .spells
                .iter()
                .find(|spell| spell.id.as_str() == "srd2024.spell.sunburst")
                .unwrap();
            assert_eq!(spell.level, 8);
            assert_eq!(
                spell.casting.targets,
                SpellTargets::PointWithin { feet: 150 }
            );
            assert!(
                ruleset
                    .catalog
                    .magic_profiles
                    .iter()
                    .flat_map(|profile| &profile.spell_grants)
                    .any(|grant| grant.source.as_str() == "srd2024.class.wizard"
                        && grant.spells.contains(&spell.id))
            );
            let [
                SpellEffect::Area {
                    radius_feet: 60,
                    effects,
                    ..
                },
            ] = spell.effects.as_slice()
            else {
                panic!("expected a 60-foot area")
            };
            let [
                SpellEffect::SavingThrow {
                    ability,
                    on_success,
                    on_failure,
                    half_damage_on_success: true,
                    ..
                },
            ] = effects.as_slice()
            else {
                panic!("expected a Constitution save for half damage")
            };
            assert_eq!(ability.as_str(), "core.ability.constitution");
            let [
                SpellEffect::Damage {
                    dice, damage_type, ..
                },
            ] = on_success.as_slice()
            else {
                panic!("expected radiant damage on success")
            };
            assert_eq!(
                dice,
                &[storyforge_core::DiceGroup {
                    count: 12,
                    sides: 6
                }]
            );
            assert_eq!(damage_type.as_str(), "srd2024.damage.radiant");
            let [
                damage,
                SpellEffect::ApplyCondition {
                    condition,
                    rounds: 10,
                    ends_on_save: Some(save),
                    save_timing,
                    ..
                },
            ] = on_failure.as_slice()
            else {
                panic!("expected damage and repeat-save blindness on failure")
            };
            assert_eq!(damage, &on_success[0]);
            assert_eq!(condition.as_str(), "srd2024.condition.sunburst-blinded");
            assert_eq!(save, ability);
            assert_eq!(
                *save_timing,
                storyforge_core::ConditionSaveTiming::EndOfTurn
            );
            assert!(
                ruleset
                    .catalog
                    .conditions
                    .iter()
                    .any(|definition| definition.id == *condition
                        && definition.attack_rolls_against
                            == Some(storyforge_core::RollMode::Advantage)
                        && definition.attack_rolls_by
                            == Some(storyforge_core::RollMode::Disadvantage))
            );
        }
    }

    #[test]
    fn srd_wizards_grant_meteor_swarm_with_two_damage_types() {
        for (edition, root) in [
            ("2014", "../../rulesets/dnd-5e-2014-srd"),
            ("2014", "../../campaigns/srd-2014-wizard/ruleset"),
            ("2024", "../../rulesets/dnd-5e-2024-srd"),
            ("2024", "../../campaigns/srd-2024-wizard/ruleset"),
        ] {
            let ruleset = load_ruleset(&Path::new(env!("CARGO_MANIFEST_DIR")).join(root)).unwrap();
            let prefix = format!("srd{edition}");
            let spell = ruleset
                .catalog
                .spells
                .iter()
                .find(|spell| spell.id.as_str() == format!("{prefix}.spell.meteor-swarm"))
                .unwrap();
            assert_eq!(spell.level, 9);
            assert_eq!(
                spell.casting.targets,
                SpellTargets::VisibleCreatureWithin { feet: 5280 }
            );
            assert!(
                ruleset
                    .catalog
                    .magic_profiles
                    .iter()
                    .flat_map(|p| &p.spell_grants)
                    .any(
                        |grant| grant.source.as_str() == format!("{prefix}.class.wizard")
                            && grant.spells.contains(&spell.id)
                    )
            );
            let [
                SpellEffect::SavingThrow {
                    ability,
                    on_success,
                    on_failure,
                    half_damage_on_success: true,
                    ..
                },
            ] = spell.effects.as_slice()
            else {
                panic!("expected a Dexterity save for half damage")
            };
            assert_eq!(ability.as_str(), "core.ability.dexterity");
            assert_eq!(on_success, on_failure);
            assert_eq!(on_failure.len(), 2);
            for (effect, damage_type) in on_failure.iter().zip(["fire", "bludgeoning"]) {
                assert!(
                    matches!(effect, SpellEffect::Damage { dice, damage_type: actual, .. }
                    if dice == &[storyforge_core::DiceGroup { count: 20, sides: 6 }]
                    && actual.as_str() == format!("{prefix}.damage.{damage_type}"))
                );
            }
        }
    }

    #[test]
    fn srd_2014_blight_scales_constitution_saves() {
        for root in [
            "../../rulesets/dnd-5e-2014-srd",
            "../../campaigns/srd-2014-wizard/ruleset",
        ] {
            let ruleset = load_ruleset(&Path::new(env!("CARGO_MANIFEST_DIR")).join(root)).unwrap();
            let spell = ruleset
                .catalog
                .spells
                .iter()
                .find(|spell| spell.id.as_str() == "srd2014.spell.blight")
                .unwrap();
            assert_eq!(spell.level, 4);
            assert_eq!(
                spell.casting.targets,
                SpellTargets::VisibleLivingWithin { feet: 30 }
            );
            assert!(
                ruleset
                    .catalog
                    .magic_profiles
                    .iter()
                    .flat_map(|profile| &profile.spell_grants)
                    .any(|grant| grant.source.as_str() == "srd2014.class.wizard"
                        && grant.spells.contains(&spell.id))
            );
            for slot in [4, 5, 9] {
                let effects =
                    storyforge_core::spell_effects_for_cast_level(spell, slot, 9).unwrap();
                let [
                    SpellEffect::SavingThrow {
                        ability,
                        on_success,
                        on_failure,
                        half_damage_on_success: true,
                        ..
                    },
                ] = effects.as_slice()
                else {
                    panic!("expected a save for half damage")
                };
                assert_eq!(ability.as_str(), "core.ability.constitution");
                assert_eq!(on_success, on_failure);
                assert!(
                    matches!(on_failure.as_slice(), [SpellEffect::Damage { dice, damage_type, .. }]
                    if dice == &[storyforge_core::DiceGroup { count: 8 + slot - 4, sides: 8 }]
                    && damage_type.as_str() == "srd2014.damage.necrotic")
                );
            }
        }
    }

    #[test]
    fn srd_2024_blight_scales_constitution_saves() {
        for root in [
            "../../rulesets/dnd-5e-2024-srd",
            "../../campaigns/srd-2024-wizard/ruleset",
        ] {
            let ruleset = load_ruleset(&Path::new(env!("CARGO_MANIFEST_DIR")).join(root)).unwrap();
            let spell = ruleset
                .catalog
                .spells
                .iter()
                .find(|spell| spell.id.as_str() == "srd2024.spell.blight")
                .unwrap();
            assert_eq!(spell.level, 4);
            assert_eq!(
                spell.casting.targets,
                SpellTargets::VisibleCreatureWithin { feet: 30 }
            );
            assert!(
                ruleset
                    .catalog
                    .magic_profiles
                    .iter()
                    .flat_map(|profile| &profile.spell_grants)
                    .any(|grant| grant.source.as_str() == "srd2024.class.wizard"
                        && grant.spells.contains(&spell.id))
            );
            for slot in [4, 5, 9] {
                let effects =
                    storyforge_core::spell_effects_for_cast_level(spell, slot, 9).unwrap();
                let [
                    SpellEffect::SavingThrow {
                        ability,
                        on_success,
                        on_failure,
                        half_damage_on_success: true,
                        ..
                    },
                ] = effects.as_slice()
                else {
                    panic!("expected a save for half damage")
                };
                assert_eq!(ability.as_str(), "core.ability.constitution");
                assert_eq!(on_success, on_failure);
                assert!(
                    matches!(on_failure.as_slice(), [SpellEffect::Damage { dice, damage_type, .. }]
                    if dice == &[storyforge_core::DiceGroup { count: 8 + slot - 4, sides: 8 }]
                    && damage_type.as_str() == "srd2024.damage.necrotic")
                );
            }
        }
    }

    #[test]
    fn srd_2024_stoneskin_grants_only_physical_resistance() {
        for root in [
            "../../rulesets/dnd-5e-2024-srd",
            "../../campaigns/srd-2024-wizard/ruleset",
        ] {
            let ruleset = load_ruleset(&Path::new(env!("CARGO_MANIFEST_DIR")).join(root)).unwrap();
            let spell = ruleset
                .catalog
                .spells
                .iter()
                .find(|spell| spell.id.as_str() == "srd2024.spell.stoneskin")
                .unwrap();
            assert_eq!(spell.level, 4);
            assert_eq!(spell.casting.targets, SpellTargets::SelfOnly);
            assert!(spell.casting.concentration);
            assert!(matches!(
                spell.effects.as_slice(),
                [SpellEffect::ApplyCondition { condition, rounds: 600, .. }]
                    if condition.as_str() == "srd2024.condition.stoneskin"
            ));
            assert!(
                ruleset
                    .catalog
                    .magic_profiles
                    .iter()
                    .flat_map(|profile| &profile.spell_grants)
                    .any(|grant| grant.source.as_str() == "srd2024.class.wizard"
                        && grant.spells.contains(&spell.id))
            );
            let mut damage_types: Vec<_> = ruleset
                .catalog
                .condition_damage_resistances
                .iter()
                .filter(|resistance| resistance.condition.as_str() == "srd2024.condition.stoneskin")
                .inspect(|resistance| assert!(!resistance.nonmagical_only))
                .map(|resistance| resistance.damage_type.as_str())
                .collect();
            damage_types.sort_unstable();
            assert_eq!(
                damage_types,
                [
                    "srd2024.damage.bludgeoning",
                    "srd2024.damage.piercing",
                    "srd2024.damage.slashing"
                ]
            );
        }
    }

    #[test]
    fn srd_cone_of_cold_scales_constitution_saves_in_both_editions() {
        for edition in ["2014", "2024"] {
            for root in [
                format!("../../rulesets/dnd-5e-{edition}-srd"),
                format!("../../campaigns/srd-{edition}-wizard/ruleset"),
            ] {
                let ruleset =
                    load_ruleset(&Path::new(env!("CARGO_MANIFEST_DIR")).join(root)).unwrap();
                let spell = ruleset
                    .catalog
                    .spells
                    .iter()
                    .find(|spell| spell.id.as_str() == format!("srd{edition}.spell.cone-of-cold"))
                    .unwrap();
                assert_eq!(spell.level, 5);
                assert_eq!(
                    spell.casting.targets,
                    SpellTargets::OpponentWithin { feet: 60 }
                );
                assert!(
                    ruleset
                        .catalog
                        .magic_profiles
                        .iter()
                        .flat_map(|profile| &profile.spell_grants)
                        .any(
                            |grant| grant.source.as_str() == format!("srd{edition}.class.wizard")
                                && grant.spells.contains(&spell.id)
                        )
                );
                for slot in [5, 6, 9] {
                    let effects =
                        storyforge_core::spell_effects_for_cast_level(spell, slot, 9).unwrap();
                    let [
                        SpellEffect::SavingThrow {
                            ability,
                            on_success,
                            on_failure,
                            half_damage_on_success: true,
                            ..
                        },
                    ] = effects.as_slice()
                    else {
                        panic!("expected a save for half damage")
                    };
                    assert_eq!(ability.as_str(), "core.ability.constitution");
                    assert_eq!(on_success, on_failure);
                    assert!(
                        matches!(on_failure.as_slice(), [SpellEffect::Damage { dice, damage_type, .. }]
                        if dice == &[storyforge_core::DiceGroup { count: 8 + slot - 5, sides: 8 }]
                        && damage_type.as_str() == format!("srd{edition}.damage.cold"))
                    );
                }
            }
        }
    }

    #[test]
    fn srd_level_three_damage_spells_match_the_source_in_both_editions() {
        let roots = [
            ("2024", "../../rulesets/dnd-5e-2024-srd"),
            ("2024", "../../campaigns/srd-2024-wizard/ruleset"),
            ("2014", "../../rulesets/dnd-5e-2014-srd"),
            ("2014", "../../campaigns/srd-2014-wizard/ruleset"),
        ];
        for (edition, root) in roots {
            let root = Path::new(env!("CARGO_MANIFEST_DIR")).join(root);
            let ruleset = load_ruleset(&root).unwrap();
            let prefix = format!("srd{edition}");
            let wizard = ruleset
                .catalog
                .magic_profiles
                .iter()
                .flat_map(|profile| &profile.spell_grants)
                .find(|grant| grant.source.as_str() == format!("{prefix}.class.wizard"))
                .unwrap();
            for (id, damage_type, targeting, radius) in [
                (
                    format!("{prefix}.spell.fireball"),
                    format!("{prefix}.damage.fire"),
                    SpellTargets::PointWithin { feet: 150 },
                    Some(20),
                ),
                (
                    format!("{prefix}.spell.lightning-bolt"),
                    format!("{prefix}.damage.lightning"),
                    SpellTargets::OpponentWithin { feet: 100 },
                    None,
                ),
            ] {
                let spell = ruleset
                    .catalog
                    .spells
                    .iter()
                    .find(|spell| spell.id.as_str() == id)
                    .unwrap();
                assert_eq!(spell.level, 3);
                assert_eq!(spell.casting.targets, targeting);
                assert!(wizard.spells.contains(&spell.id));
                for slot in [3, 4, 9] {
                    let effects =
                        storyforge_core::spell_effects_for_cast_level(spell, slot, 5).unwrap();
                    let effects = if let Some(expected_radius) = radius {
                        let [
                            SpellEffect::Area {
                                radius_feet,
                                effects,
                                ..
                            },
                        ] = effects.as_slice()
                        else {
                            panic!("Fireball should have a sphere")
                        };
                        assert_eq!(*radius_feet, expected_radius);
                        effects.as_slice()
                    } else {
                        effects.as_slice()
                    };
                    let [
                        SpellEffect::SavingThrow {
                            ability,
                            on_success,
                            on_failure,
                            half_damage_on_success: true,
                            ..
                        },
                    ] = effects
                    else {
                        panic!("the spell should allow a Dexterity save for half damage")
                    };
                    assert_eq!(ability.as_str(), "core.ability.dexterity");
                    assert_eq!(on_success, on_failure);
                    assert!(
                        matches!(on_success.as_slice(), [SpellEffect::Damage { dice, damage_type: actual, .. }]
                        if dice == &[storyforge_core::DiceGroup { count: 8 + slot - 3, sides: 6 }]
                            && actual.as_str() == damage_type)
                    );
                }
            }
        }
    }

    #[test]
    fn srd_wizard_spellbooks_support_advancement_through_level_five() {
        for edition in ["2014", "2024"] {
            for root in [
                format!("../../rulesets/dnd-5e-{edition}-srd"),
                format!("../../campaigns/srd-{edition}-wizard/ruleset"),
            ] {
                let ruleset =
                    load_ruleset(&Path::new(env!("CARGO_MANIFEST_DIR")).join(root)).unwrap();
                let class = format!("srd{edition}.class.wizard");
                let profile = ruleset
                    .catalog
                    .magic_profiles
                    .iter()
                    .find(|profile| profile.class_id.as_str() == class)
                    .unwrap();
                let grants = profile
                    .spell_grants
                    .iter()
                    .find(|grant| grant.source.as_str() == class)
                    .unwrap();
                let spells = grants
                    .spells
                    .iter()
                    .filter_map(|id| ruleset.catalog.spells.iter().find(|spell| &spell.id == id))
                    .collect::<Vec<_>>();
                for row in profile.class_progression.iter().take(5) {
                    let max_level = row
                        .slot_maxima
                        .iter()
                        .rposition(|slots| *slots > 0)
                        .unwrap()
                        + 1;
                    assert!(
                        spells.iter().filter(|spell| spell.level == 0).count()
                            >= usize::from(row.cantrips_known)
                    );
                    assert!(spells.iter().filter(|spell| spell.level > 0 && usize::from(spell.level) <= max_level).count()
                        >= usize::from(row.spells_known));
                }
                let hold = spells
                    .iter()
                    .find(|spell| spell.id.as_str() == format!("srd{edition}.spell.hold-person"))
                    .unwrap();
                assert_eq!(
                    hold.casting.targets,
                    SpellTargets::VisibleHumanoidWithin { feet: 60 }
                );
                assert!(hold.casting.concentration);
                assert!(
                    matches!(hold.effects.as_slice(), [SpellEffect::SavingThrow {
                    ability, on_success, on_failure, ..
                }] if ability.as_str() == "core.ability.wisdom" && on_success.is_empty()
                    && matches!(on_failure.as_slice(), [SpellEffect::ApplyCondition {
                        condition, rounds: 10, ends_on_save: Some(save), ..
                    }] if condition.as_str() == format!("srd{edition}.condition.paralyzed")
                        && save.as_str() == "core.ability.wisdom"))
                );
                let monster = spells
                    .iter()
                    .find(|spell| spell.id.as_str() == format!("srd{edition}.spell.hold-monster"))
                    .unwrap();
                assert_eq!(monster.level, 5);
                assert!(monster.casting.concentration);
                assert_eq!(
                    monster.casting.targets,
                    if edition == "2014" {
                        SpellTargets::VisibleCreatureExceptUndeadWithin { feet: 90 }
                    } else {
                        SpellTargets::VisibleCreatureWithin { feet: 90 }
                    }
                );
                assert_eq!(monster.effects, hold.effects);
                let condition = ruleset
                    .catalog
                    .conditions
                    .iter()
                    .find(|condition| {
                        condition.id.as_str() == format!("srd{edition}.condition.paralyzed")
                    })
                    .unwrap();
                assert!(condition.prevents_actions);
                assert_eq!(
                    condition.attack_rolls_against,
                    Some(storyforge_core::RollMode::Advantage)
                );
                assert_eq!(
                    condition.movement_restriction,
                    Some(storyforge_core::MovementRestriction::Stopped)
                );
                assert_eq!(condition.auto_fail_saves.len(), 2);
            }
        }
    }

    #[test]
    fn srd_fog_cloud_scales_its_area_in_both_editions() {
        for edition in ["2014", "2024"] {
            for root in [
                format!("../../rulesets/dnd-5e-{edition}-srd"),
                format!("../../campaigns/srd-{edition}-wizard/ruleset"),
            ] {
                let ruleset =
                    load_ruleset(&Path::new(env!("CARGO_MANIFEST_DIR")).join(root)).unwrap();
                let spell = ruleset
                    .catalog
                    .spells
                    .iter()
                    .find(|spell| spell.id.as_str() == format!("srd{edition}.spell.fog-cloud"))
                    .unwrap();
                assert_eq!(spell.level, 1);
                assert!(spell.casting.concentration);
                for (slot, radius) in [(1, 20), (3, 60), (9, 180)] {
                    let effects =
                        storyforge_core::spell_effects_for_cast_level(spell, slot, 5).unwrap();
                    assert!(
                        matches!(effects.as_slice(), [SpellEffect::CreateCombatArea {
                        radius_feet, duration_rounds: 600, range_feet: 120,
                        disperses_at_wind_speed_mph: Some(10), ..
                    }] if *radius_feet == radius)
                    );
                }
            }
        }
    }

    #[test]
    fn point_targeting_requires_an_area_and_positive_range() {
        let mut ruleset = load_ruleset(&ruleset_path("dnd-5e-2024-srd")).unwrap();
        let spell = ruleset
            .catalog
            .spells
            .iter_mut()
            .find(|spell| spell.id.as_str() == "srd2024.spell.magic-missile")
            .unwrap();
        spell.casting.targets = SpellTargets::PointWithin { feet: 0 };
        let diagnostics = validate_ruleset(&ruleset);
        assert!(
            diagnostics
                .iter()
                .any(|diagnostic| diagnostic.code == "ruleset.invalid-spell-point-target")
        );
        assert!(
            diagnostics
                .iter()
                .any(|diagnostic| diagnostic.code == "ruleset.invalid-spell-target-range")
        );
    }

    #[test]
    fn persistent_areas_accept_point_targeting() {
        let mut ruleset = load_ruleset(&ruleset_path("dnd-5e-2024-srd")).unwrap();
        let spell = ruleset
            .catalog
            .spells
            .iter_mut()
            .find(|spell| spell.id.as_str() == "srd2024.spell.fog-cloud")
            .unwrap();
        spell.casting.targets = SpellTargets::PointWithin { feet: 60 };
        assert!(matches!(
            spell.effects.as_slice(),
            [SpellEffect::CreateCombatArea { .. }]
        ));
        assert!(
            !validate_ruleset(&ruleset)
                .iter()
                .any(|diagnostic| diagnostic.code == "ruleset.invalid-spell-point-target")
        );
    }

    #[test]
    fn srd_scorching_ray_and_shatter_match_the_source_in_both_editions() {
        let roots = [
            ("2024", "../../rulesets/dnd-5e-2024-srd"),
            ("2024", "../../campaigns/srd-2024-wizard/ruleset"),
            ("2014", "../../rulesets/dnd-5e-2014-srd"),
            ("2014", "../../campaigns/srd-2014-wizard/ruleset"),
        ];
        for (edition, root) in roots {
            let root = Path::new(env!("CARGO_MANIFEST_DIR")).join(root);
            let ruleset = load_ruleset(&root).expect("SRD pack should load");
            let prefix = format!("srd{edition}");
            let wizard = ruleset
                .catalog
                .magic_profiles
                .iter()
                .flat_map(|profile| &profile.spell_grants)
                .find(|grant| grant.source.as_str() == format!("{prefix}.class.wizard"))
                .expect("Wizard spell grants should exist");
            let find_spell = |id: &str| {
                let spell = ruleset
                    .catalog
                    .spells
                    .iter()
                    .find(|spell| spell.id.as_str() == id)
                    .expect("spell should exist");
                assert_eq!(spell.level, 2);
                assert!(wizard.spells.contains(&spell.id));
                spell
            };
            let ray = find_spell(&format!("{prefix}.spell.scorching-ray"));
            assert_eq!(
                ray.casting.targets,
                SpellTargets::OpponentWithin { feet: 120 }
            );
            assert_eq!(ray.casting.save_disadvantage_for, None);
            for (slot, attacks) in [(2, 3), (3, 4), (9, 10)] {
                let effects = storyforge_core::spell_effects_for_cast_level(ray, slot, 5).unwrap();
                assert_eq!(effects.len(), attacks);
                assert!(effects.iter().all(|effect| matches!(effect,
                    SpellEffect::RangedSpellAttack { on_hit, .. }
                        if matches!(on_hit.as_slice(), [SpellEffect::Damage { dice, damage_type, .. }]
                            if dice == &[storyforge_core::DiceGroup { count: 2, sides: 6 }]
                                && damage_type.as_str() == format!("{prefix}.damage.fire"))
                )));
            }
            let shatter = find_spell(&format!("{prefix}.spell.shatter"));
            assert_eq!(
                shatter.casting.targets,
                SpellTargets::PointWithin { feet: 60 }
            );
            assert_eq!(
                shatter.casting.save_disadvantage_for,
                Some(storyforge_core::DuelCreatureKind::Construct)
            );
            for (slot, count) in [(2, 3), (3, 4), (9, 10)] {
                let effects =
                    storyforge_core::spell_effects_for_cast_level(shatter, slot, 5).unwrap();
                let [
                    SpellEffect::Area {
                        radius_feet: 10,
                        effects,
                        ..
                    },
                ] = effects.as_slice()
                else {
                    panic!("Shatter should have a ten-foot sphere")
                };
                let [
                    SpellEffect::SavingThrow {
                        ability,
                        on_success,
                        on_failure,
                        half_damage_on_success: true,
                        ..
                    },
                ] = effects.as_slice()
                else {
                    panic!("Shatter should allow a Constitution save for half damage")
                };
                assert_eq!(ability.as_str(), "core.ability.constitution");
                assert_eq!(on_success, on_failure);
                assert!(
                    matches!(on_success.as_slice(), [SpellEffect::Damage { dice, damage_type, .. }]
                    if dice == &[storyforge_core::DiceGroup { count, sides: 8 }]
                        && damage_type.as_str() == format!("{prefix}.damage.thunder"))
                );
            }
        }
    }

    #[test]
    fn tarantallegra_matches_pdf_page_87_and_class_spell_grants_in_both_wands_packs() {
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
                .find(|spell| spell.id.as_str() == "ww.spell.tarantallegra")
                .expect("W&W pack should include Tarantallegra");
            assert_eq!(spell.level, 2);
            assert_eq!(spell.school, "Jinxes");
            assert!(spell.casting.concentration);
            assert_eq!(
                spell.casting.targets,
                SpellTargets::OpponentWithin { feet: 60 }
            );
            assert!(matches!(
                spell.effects.as_slice(),
                [SpellEffect::RangedSpellAttack { on_hit, .. }]
                    if matches!(
                        on_hit.as_slice(),
                        [
                            SpellEffect::ApplyCondition {
                                condition,
                                rounds: 10,
                                ends_on_save: Some(ability),
                                save_timing: storyforge_core::ConditionSaveTiming::SpendAction,
                                ..
                            },
                            SpellEffect::ApplyCondition {
                                condition: movement_condition,
                                rounds: 1,
                                ..
                            }
                        ]
                            if condition.as_str() == "ww.condition.tarantallegra"
                                && ability.as_str() == "core.ability.wisdom"
                                && movement_condition.as_str() == "ww.condition.tarantallegra-dance"
                    )
            ));

            let condition = ruleset
                .catalog
                .conditions
                .iter()
                .find(|condition| condition.id.as_str() == "ww.condition.tarantallegra")
                .expect("Tarantallegra condition should be defined");
            assert_eq!(
                condition.attack_rolls_against,
                Some(storyforge_core::RollMode::Advantage)
            );
            assert_eq!(
                condition.attack_rolls_by,
                Some(storyforge_core::RollMode::Disadvantage)
            );
            assert_eq!(
                condition.disadvantage_on_saves,
                [ContentId::new("core.ability.dexterity").unwrap()]
            );
            let movement_condition = ruleset
                .catalog
                .conditions
                .iter()
                .find(|condition| condition.id.as_str() == "ww.condition.tarantallegra-dance")
                .expect("Tarantallegra movement condition should be defined");
            assert!(
                movement_condition
                    .tags
                    .contains(&storyforge_core::ConditionTag::DancingInPlace)
            );
            assert!(ruleset.catalog.magic_profiles.iter().all(|profile| {
                profile.spell_grants.iter().any(|grant| {
                    grant
                        .spells
                        .iter()
                        .any(|spell| spell.as_str() == "ww.spell.tarantallegra")
                })
            }));
            assert!(spell.description.contains("spends its action"));
            assert!(spell.description.contains("forgoes its attack"));
            assert!(
                spell
                    .description
                    .contains("spends all its movement dancing in place")
            );
            assert!(spell.description.contains("one-turn movement cost"));
            assert!(validate_ruleset(&ruleset).is_empty());
        }
    }

    #[test]
    fn slugulus_eructo_matches_pdf_page_87_attack_and_upcasting_in_both_wands_packs() {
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
                .find(|spell| spell.id.as_str() == "ww.spell.slugulus-eructo")
                .expect("W&W pack should include Slugulus Eructo");
            assert_eq!(spell.level, 2);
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
                panic!("Slugulus Eructo should make one ranged spell attack")
            };
            assert_eq!(on_hit.len(), 3);
            assert!(matches!(
                on_hit.first(),
                Some(SpellEffect::Damage { dice, damage_type, .. })
                    if dice == &[DiceGroup { count: 3, sides: 8 }]
                        && damage_type.as_str() == "ww.damage.psychic"
            ));
            assert!(matches!(
                on_hit.get(1),
                Some(SpellEffect::AddExhaustion {
                    levels: 1,
                    maximum: 5
                })
            ));
            assert!(matches!(
                on_hit.get(2),
                Some(SpellEffect::ApplyCondition {
                    condition,
                    rounds: 1,
                    ends_on_save: None,
                    ..
                }) if condition.as_str() == "ww.condition.slug-vomiting"
            ));
            assert!(on_hit_cantrip_scaling.is_empty());
            assert_eq!(
                on_hit_upcast
                    .iter()
                    .map(|step| step.slot_level)
                    .collect::<Vec<_>>(),
                [3, 4, 5, 6, 7, 8, 9]
            );
            assert!(on_hit_upcast.iter().all(|step| matches!(
                step.additional_effects.as_slice(),
                [SpellEffect::Damage { dice, damage_type, .. }]
                    if dice == &[DiceGroup { count: 1, sides: 8 }]
                        && damage_type.as_str() == "ww.damage.psychic"
            )));
            assert!(spell.description.contains("gains one exhaustion level"));
            assert!(spell.description.contains("maximum of five levels"));
            assert!(
                spell
                    .description
                    .contains("one-round slug-vomiting condition")
            );
            assert!(spell.description.contains("Constitution save"));
            let slug_vomiting = ruleset
                .catalog
                .conditions
                .iter()
                .find(|condition| condition.id.as_str() == "ww.condition.slug-vomiting")
                .expect("Slugulus Eructo should define its condition");
            assert!(slug_vomiting.tags.iter().any(|tag| matches!(
                tag,
                storyforge_core::ConditionTag::VerbalSpellSave {
                    ability: storyforge_core::Ability::Constitution
                }
            )));
            assert!(ruleset.catalog.magic_profiles.iter().all(|profile| {
                profile.spell_grants.iter().any(|grant| {
                    grant
                        .spells
                        .iter()
                        .any(|id| id.as_str() == "ww.spell.slugulus-eructo")
                })
            }));
            assert!(validate_ruleset(&ruleset).is_empty());
        }
    }

    #[test]
    fn mimblewimble_matches_pdf_page_80_and_requires_dexterity_to_cast_verbal_spells() {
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
                .find(|spell| spell.id.as_str() == "ww.spell.mimblewimble")
                .expect("W&W pack should include Mimblewimble");
            assert_eq!(spell.level, 1);
            assert_eq!(spell.school, "Jinxes");
            assert_eq!(
                spell.casting.targets,
                SpellTargets::VisibleBeingWithin { feet: 90 }
            );
            assert!(matches!(
                spell.effects.as_slice(),
                [SpellEffect::ApplyCondition { condition, rounds: 1, .. }]
                    if condition.as_str() == "ww.condition.mimblewimble"
            ));
            assert!(spell.description.contains("Dexterity save"));
            assert!(spell.description.contains("90 feet"));
            let condition = ruleset
                .catalog
                .conditions
                .iter()
                .find(|condition| condition.id.as_str() == "ww.condition.mimblewimble")
                .expect("W&W pack should define the Mimblewimble condition");
            assert!(condition.tags.iter().any(|tag| matches!(
                tag,
                storyforge_core::ConditionTag::VerbalSpellSave {
                    ability: storyforge_core::Ability::Dexterity
                }
            )));
            assert!(ruleset.catalog.magic_profiles.iter().all(|profile| {
                profile.spell_grants.iter().any(|grant| {
                    grant
                        .spells
                        .iter()
                        .any(|id| id.as_str() == "ww.spell.mimblewimble")
                })
            }));
            assert!(validate_ruleset(&ruleset).is_empty());
        }
    }

    #[test]
    fn spell_dispel_success_features_must_resolve() {
        let mut ruleset =
            load_ruleset(&ruleset_path("wands-wizards")).expect("W&W ruleset should load");
        let spell = ruleset
            .catalog
            .spells
            .iter_mut()
            .find(|spell| spell.id.as_str() == "ww.spell.finite-incantatem")
            .expect("W&W pack should include Finite Incantatem");
        let [
            SpellEffect::DispelSpell {
                automatic_success_feature,
                ..
            },
        ] = spell.effects.as_mut_slice()
        else {
            panic!("Finite Incantatem should use a typed dispel effect")
        };
        *automatic_success_feature = Some(ContentId::new("ww.feature.missing").unwrap());

        let diagnostics = validate_ruleset(&ruleset);

        assert!(diagnostics.iter().any(|diagnostic| {
            diagnostic.code == "ruleset.missing-spell-effect-feature"
                && diagnostic.message.contains("ww.feature.missing")
        }));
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
                    && condition
                        .tags
                        .contains(&storyforge_core::ConditionTag::DisadvantageOnNextAttack)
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
        reason = "the fixture verifies creation, serialization and edition progression together"
    )]
    fn srd_wizard_creation_uses_edition_rules_and_round_trips() {
        let ruleset = load_ruleset(&ruleset_path("dnd-5e-2014-srd")).unwrap();
        let embedded_path =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/srd-2014-wizard/ruleset");
        let embedded = load_ruleset(&embedded_path).unwrap();
        assert_eq!(ruleset.fingerprint, embedded.fingerprint);
        assert!(validate_ruleset(&ruleset).is_empty());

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
        state.draft.name = "Mira".to_owned();
        state.draft.pronouns = "she/her".to_owned();
        state.draft.ability_scores = Some(storyforge_core::AbilityScores {
            strength: 12,
            dexterity: 15,
            constitution: 13,
            intelligence: 14,
            wisdom: 10,
            charisma: 8,
        });
        for category in &ruleset.catalog.creation_categories {
            if ruleset.catalog.creation_steps.iter().any(|step| {
                matches!(&step.kind, CreationStepKind::Category(id) if id == &category.id)
                    && !creation_step_is_available(
                        &state,
                        step,
                        &ruleset.catalog.options,
                        &ruleset.catalog.features,
                    )
            }) {
                continue;
            }
            state.draft.selections.insert(
                category.id.clone(),
                category
                    .options
                    .iter()
                    .take(usize::from(category.minimum))
                    .cloned()
                    .collect(),
            );
        }
        assert!(configured_creation_problems(&state, catalog).is_empty());
        state.stage = CreationStage::Complete;
        let outcome = complete_configured_character(
            &state,
            ruleset.manifest.id.clone(),
            ruleset.fingerprint.clone(),
            &ruleset.catalog,
            &ruleset.manifest.capabilities,
            ContentId::new("observatory.scene.arrival").unwrap(),
        )
        .unwrap();
        assert!(
            super::super::character::validate_character(&outcome.aggregate, &ruleset).is_empty()
        );
        assert_eq!(
            outcome.character.casting_style,
            storyforge_core::CastingStyle::Configured(Some(Ability::Intelligence))
        );
        assert_eq!(outcome.character.spellcasting.known_cantrips.len(), 3);
        assert_eq!(outcome.character.spellcasting.known_spells.len(), 6);
        assert!(outcome.character.spellcasting.prepared_spells.is_empty());
        assert_eq!(outcome.character.spellcasting.slots[0].maximum, 2);
        let rules = ruleset
            .catalog
            .magic_rules_for_character(&outcome.aggregate)
            .unwrap()
            .unwrap();
        assert_eq!(
            rules.preparation_policy(),
            SpellPreparation::Prepared { capacity: 3 }
        );
        let saved = ron::to_string(&(outcome.character, outcome.aggregate.clone())).unwrap();
        let (_, restored): (storyforge_core::PlayerCharacter, CharacterAggregate) =
            ron::from_str(&saved).unwrap();
        assert_eq!(restored, outcome.aggregate);

        let next = load_ruleset(&ruleset_path("dnd-5e-2024-srd")).unwrap();
        let mut next_character = restored;
        next_character.classes[0].class_id = ContentId::new("srd2024.class.wizard").unwrap();
        for (level, capacity, first_level_slots) in [(1, 4, 2), (5, 9, 4), (20, 25, 4)] {
            next_character.classes[0].level = level;
            let rules = next
                .catalog
                .magic_rules_for_character(&next_character)
                .unwrap()
                .unwrap();
            assert_eq!(
                rules.preparation_policy(),
                SpellPreparation::Prepared { capacity }
            );
            let row = next
                .catalog
                .magic_profiles
                .iter()
                .find(|profile| profile.class_id == next_character.classes[0].class_id)
                .unwrap()
                .class_progression
                .iter()
                .find(|row| row.class_level == level)
                .unwrap();
            assert_eq!(row.slot_maxima[0], first_level_slots);
        }
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "the fixture verifies Fighter creation, grants and serialization together"
    )]
    fn srd_2014_fighter_creation_grants_only_fighter_starting_features() {
        let ruleset = load_ruleset(&ruleset_path("dnd-5e-2014-srd")).unwrap();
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
        state.draft.name = "Rowan".to_owned();
        state.draft.pronouns = "they/them".to_owned();
        state.draft.ability_scores = Some(storyforge_core::AbilityScores {
            strength: 15,
            dexterity: 12,
            constitution: 14,
            intelligence: 10,
            wisdom: 13,
            charisma: 8,
        });
        for (category, options) in [
            ("species", vec!["option.human"]),
            ("background", vec!["option.acolyte"]),
            ("class", vec!["class.fighter"]),
            ("fighter-armor", vec!["option.fighter-chain-mail"]),
            ("fighter-pack", vec!["option.fighter-explorers-pack"]),
            (
                "fighter-skills",
                vec![
                    "option.fighter-skill-athletics",
                    "option.fighter-skill-perception",
                ],
            ),
            (
                "languages",
                vec![
                    "option.language-dwarvish",
                    "option.language-elvish",
                    "option.language-giant",
                ],
            ),
        ] {
            state.draft.selections.insert(
                ContentId::new(format!("srd2014.category.{category}")).unwrap(),
                options
                    .into_iter()
                    .map(|id| ContentId::new(format!("srd2014.{id}")).unwrap())
                    .collect(),
            );
        }
        assert!(!configured_creation_problems(&state, catalog).is_empty());
        let style_category = ContentId::new("srd2014.category.fighting-style").unwrap();
        for style in [
            "defense",
            "dueling",
            "archery",
            "great-weapon-fighting",
            "two-weapon-fighting",
        ] {
            state.draft.selections.insert(
                style_category.clone(),
                vec![ContentId::new(format!("srd2014.option.style-{style}")).unwrap()],
            );
            assert!(configured_creation_problems(&state, catalog).is_empty());
            let mut completed = state.clone();
            completed.stage = CreationStage::Complete;
            let outcome = complete_configured_character(
                &completed,
                ruleset.manifest.id.clone(),
                ruleset.fingerprint.clone(),
                &ruleset.catalog,
                &ruleset.manifest.capabilities,
                ContentId::new("observatory.scene.arrival").unwrap(),
            )
            .unwrap();
            let character = &outcome.aggregate;
            assert!(super::super::character::validate_character(character, &ruleset).is_empty());
            assert_eq!(
                character.classes[0].class_id.as_str(),
                "srd2014.class.fighter"
            );
            assert_eq!(character.proficiencies[&ProficiencyDomain::Armor].len(), 4);
            assert_eq!(character.proficiencies[&ProficiencyDomain::Weapon].len(), 2);
            assert_eq!(
                character.proficiencies[&ProficiencyDomain::SavingThrow].len(),
                2
            );
            assert!(
                character
                    .features
                    .contains(&ContentId::new(format!("srd2014.feature.fighter.{style}")).unwrap())
            );
            assert!(
                character
                    .features
                    .contains(&ContentId::new("srd2014.feature.fighter.second-wind").unwrap())
            );
            assert_eq!(
                character.resources[&ContentId::new("srd2014.resource.second-wind").unwrap()]
                    .current,
                1
            );
            assert!(
                character
                    .inventory
                    .contains(&ContentId::new("srd2014.item.chain-mail").unwrap())
            );
            assert!(character.spellcasting.known_spells.is_empty());
            let restored: CharacterAggregate =
                ron::from_str(&ron::to_string(character).unwrap()).unwrap();
            assert_eq!(&restored, character);
        }
        for (category, option) in [
            ("fighter-armor", "fighter-leather-bow"),
            ("fighter-pack", "fighter-dungeoneers-pack"),
        ] {
            state.draft.selections.insert(
                ContentId::new(format!("srd2014.category.{category}")).unwrap(),
                vec![ContentId::new(format!("srd2014.option.{option}")).unwrap()],
            );
        }
        let mut completed = state.clone();
        completed.stage = CreationStage::Complete;
        let outcome = complete_configured_character(
            &completed,
            ruleset.manifest.id.clone(),
            ruleset.fingerprint.clone(),
            &ruleset.catalog,
            &ruleset.manifest.capabilities,
            ContentId::new("observatory.scene.arrival").unwrap(),
        )
        .unwrap();
        for item in ["leather-armor", "longbow", "arrows", "dungeoneers-pack"] {
            assert!(
                outcome
                    .aggregate
                    .inventory
                    .contains(&ContentId::new(format!("srd2014.item.{item}")).unwrap())
            );
        }
        assert!(
            !outcome
                .aggregate
                .inventory
                .contains(&ContentId::new("srd2014.item.chain-mail").unwrap())
        );
        assert!(
            !outcome
                .aggregate
                .inventory
                .contains(&ContentId::new("srd2014.item.explorers-pack").unwrap())
        );
        state.configured_step = ruleset
            .catalog
            .creation_steps
            .iter()
            .position(|step| step.id.as_str() == "srd2014.step.class")
            .unwrap();
        apply_creation_command(
            &mut state,
            &CreationCommand::ChooseConfiguredOption {
                category: ContentId::new("srd2014.category.class").unwrap(),
                option: ContentId::new("srd2014.class.wizard").unwrap(),
            },
            catalog,
            "switch to Wizard",
        );
        assert!(
            !state.draft.selections.contains_key(&style_category)
                || state.draft.selections[&style_category].is_empty()
        );
        assert!(
            !state
                .draft
                .selections
                .contains_key(&ContentId::new("srd2014.category.fighter-skills").unwrap())
                || state.draft.selections
                    [&ContentId::new("srd2014.category.fighter-skills").unwrap()]
                    .is_empty()
        );
    }

    #[test]
    fn validation_rejects_invalid_creation_minimum() {
        let mut ruleset = load_ruleset(&ruleset_path("dnd-5e-2014-srd")).unwrap();
        let category = ruleset
            .catalog
            .creation_categories
            .iter_mut()
            .find(|category| category.id.as_str() == "srd2014.category.fighting-style")
            .unwrap();
        category.creation_minimum = Some(2);
        assert!(
            validate_ruleset(&ruleset)
                .iter()
                .any(|diagnostic| { diagnostic.code == "ruleset.invalid-creation-minimum" })
        );
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "the fixture verifies the configured creation choices and their derived values together"
    )]
    fn srd_2024_human_wizard_creation_preserves_background_and_feat_choices() {
        let ruleset = load_ruleset(&ruleset_path("dnd-5e-2024-srd")).unwrap();
        let embedded_path =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/srd-2024-wizard/ruleset");
        assert_eq!(
            ruleset.fingerprint,
            load_ruleset(&embedded_path).unwrap().fingerprint
        );
        assert!(validate_ruleset(&ruleset).is_empty());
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
        state.draft.name = "Ada".to_owned();
        state.draft.pronouns = "she/her".to_owned();
        state.draft.ability_scores = Some(storyforge_core::AbilityScores {
            strength: 8,
            dexterity: 14,
            constitution: 13,
            intelligence: 15,
            wisdom: 12,
            charisma: 10,
        });
        for (category, options) in [
            ("species", vec!["srd2024.option.human-small"]),
            ("background", vec!["srd2024.option.criminal"]),
            ("class", vec!["srd2024.class.wizard"]),
            (
                "boosts",
                vec!["srd2024.option.boost-intelligence-constitution"],
            ),
            (
                "wizard-skills",
                vec![
                    "srd2024.option.wizard-skill-arcana",
                    "srd2024.option.wizard-skill-history",
                ],
            ),
            ("human-skill", vec!["srd2024.option.human-skill-insight"]),
            (
                "skilled",
                vec![
                    "srd2024.option.skilled-athletics",
                    "srd2024.option.skilled-perception",
                    "srd2024.option.skilled-religion",
                ],
            ),
            (
                "languages",
                vec![
                    "srd2024.option.language-dwarvish",
                    "srd2024.option.language-elvish",
                ],
            ),
            (
                "cantrips",
                vec![
                    "srd2024.option.spell-fire-bolt",
                    "srd2024.option.spell-acid-splash",
                    "srd2024.option.spell-poison-spray",
                ],
            ),
            (
                "spellbook",
                vec![
                    "srd2024.option.spell-magic-missile",
                    "srd2024.option.spell-mage-armor",
                    "srd2024.option.spell-shield",
                    "srd2024.option.spell-burning-hands",
                    "srd2024.option.spell-thunderwave",
                    "srd2024.option.spell-ray-of-sickness",
                ],
            ),
        ] {
            state.draft.selections.insert(
                ContentId::new(format!("srd2024.category.{category}")).unwrap(),
                options
                    .into_iter()
                    .map(|option| ContentId::new(option).unwrap())
                    .collect(),
            );
        }
        assert!(configured_creation_problems(&state, catalog).is_empty());
        state.stage = CreationStage::Complete;
        let outcome = complete_configured_character(
            &state,
            ruleset.manifest.id.clone(),
            ruleset.fingerprint.clone(),
            &ruleset.catalog,
            &ruleset.manifest.capabilities,
            ContentId::new("glass.scene.arrival").unwrap(),
        )
        .unwrap();
        let character = &outcome.aggregate;
        assert!(super::super::character::validate_character(character, &ruleset).is_empty());
        assert_eq!(
            character.abilities[&ContentId::new("core.ability.intelligence").unwrap()],
            17
        );
        assert_eq!(character.proficiencies[&ProficiencyDomain::Skill].len(), 8);
        assert_eq!(
            character.classes[0].class_id.as_str(),
            "srd2024.class.wizard"
        );
        assert_eq!(outcome.character.spellcasting.known_cantrips.len(), 3);
        assert_eq!(outcome.character.spellcasting.known_spells.len(), 6);
        let rules = ruleset
            .catalog
            .magic_rules_for_character(character)
            .unwrap()
            .unwrap();
        assert_eq!(
            rules.preparation_policy(),
            SpellPreparation::Prepared { capacity: 4 }
        );
        let derived = derive_character(character, &ruleset.catalog).unwrap();
        assert_eq!(derived.size, storyforge_core::CreatureSize::Small);
        assert_eq!(
            derived.values[&ContentId::new("core.derived.initiative").unwrap()],
            4
        );
        let saved = ron::to_string(character).unwrap();
        let restored: CharacterAggregate = ron::from_str(&saved).unwrap();
        assert_eq!(&restored, character);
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
                        if !creation_step_is_available(
                            &state,
                            step,
                            &ruleset.catalog.options,
                            &ruleset.catalog.features,
                        ) {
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
                    let natural_remedies = ruleset
                        .catalog
                        .features
                        .iter()
                        .find(|feature| {
                            feature.id.as_str() == "ww.feature.school.healing.natural-remedies"
                        })
                        .expect("Natural Remedies should be defined");
                    assert_eq!(
                        natural_remedies.effects,
                        [AtomicEffect::LearnRecipe(
                            ContentId::new("ww.recipe.star-grass-salve").unwrap()
                        )],
                        "{case}: Natural Remedies records its source-defined recipe grant"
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
            &ruleset.catalog.options,
            &ruleset.catalog.features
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
                            creation_predicate_matches(
                                &state,
                                predicate,
                                &ruleset.catalog.options,
                                &ruleset.catalog.features,
                            )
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
    fn diffindo_matches_save_damage_and_slot_based_target_size_in_both_wands_packs() {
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
                SpellTargets::VisibleCreatureWithinSizeBySlot {
                    feet: 30,
                    base_slot_level: 1,
                    base_maximum_size: storyforge_core::CreatureSize::Medium,
                    size_increases_per_slot_above: 1,
                }
            );
            assert!(spell.casting.targets.has_valid_size_upcast(spell.level));
            assert!(spell.description.contains("one category"));
            assert!(spell.description.contains("multiple creatures"));
            assert!(
                spell
                    .description
                    .contains("ends the modeled Incarcerous condition")
            );
            let [
                SpellEffect::SavingThrow {
                    ability,
                    on_success,
                    on_failure,
                    half_damage_on_success,
                    ..
                },
                SpellEffect::RemoveCondition { condition },
            ] = spell.effects.as_slice()
            else {
                panic!("Diffindo should use one Dexterity saving throw")
            };
            assert_eq!(ability.as_str(), "core.ability.dexterity");
            assert!(*half_damage_on_success);
            assert_eq!(condition.as_str(), "ww.condition.incarcerous");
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
    fn incarcerous_matches_its_save_condition_and_class_availability_in_both_wands_packs() {
        let roots = [
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../rulesets/wands-wizards"),
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo/ruleset"),
        ];
        for root in roots {
            let ruleset = load_ruleset(&root).expect("W&W pack should load");
            let condition = ruleset
                .catalog
                .conditions
                .iter()
                .find(|condition| condition.id.as_str() == "ww.condition.incarcerous")
                .expect("W&W pack should define the Incarcerous condition");
            assert!(
                condition
                    .description
                    .contains("Anchoring against external movement")
            );
            assert_eq!(
                condition.attack_rolls_against,
                Some(storyforge_core::RollMode::Advantage)
            );
            assert_eq!(
                condition.attack_rolls_by,
                Some(storyforge_core::RollMode::Disadvantage)
            );
            assert_eq!(
                condition.disadvantage_on_saves,
                [ContentId::new("core.ability.dexterity").unwrap()]
            );
            assert_eq!(
                condition.movement_restriction,
                Some(storyforge_core::MovementRestriction::Stopped)
            );

            let spell = ruleset
                .catalog
                .spells
                .iter()
                .find(|spell| spell.id.as_str() == "ww.spell.incarcerous")
                .expect("W&W pack should include Incarcerous");
            assert_eq!(spell.level, 2);
            assert_eq!(spell.school, "Transfiguration");
            assert_eq!(
                spell.casting.targets,
                SpellTargets::VisibleCreatureWithin { feet: 30 }
            );
            assert!(spell.description.contains("24 hours"));
            assert!(spell.ritual);
            assert!(
                spell
                    .description
                    .contains("Anchoring against external movement")
            );
            assert!(matches!(
                spell.effects.as_slice(),
                [SpellEffect::SavingThrow {
                    ability,
                    on_success,
                    on_failure,
                    half_damage_on_success: false,
                    ..
                }] if ability.as_str() == "core.ability.strength"
                    && on_success.is_empty()
                    && matches!(
                        on_failure.as_slice(),
                        [SpellEffect::ApplyCondition {
                            condition,
                            rounds: 14_400,
                            ..
                        }] if condition.as_str() == "ww.condition.incarcerous"
                    )
            ));
            assert!(ruleset.catalog.magic_profiles.iter().all(|profile| {
                profile.spell_grants.iter().any(|grant| {
                    grant
                        .spells
                        .iter()
                        .any(|id| id.as_str() == "ww.spell.incarcerous")
                })
            }));
        }
    }

    #[test]
    fn carpe_retractum_matches_pdf_page_66_pull_and_range_in_both_wands_packs() {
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
                .find(|spell| spell.id.as_str() == "ww.spell.carpe-retractum")
                .expect("W&W pack should include Carpe Retractum");
            assert_eq!(spell.level, 0);
            assert_eq!(spell.school, "Charms");
            assert!(spell.casting.cantrip_slot_upcast);
            assert_eq!(
                spell.casting.targets,
                SpellTargets::VisibleCreatureWithinRangeBySlot {
                    base_feet: 60,
                    base_slot_level: 0,
                    feet_per_slot_above_base: 5,
                }
            );
            assert!(spell.casting.targets.has_valid_range_upcast(spell.level));
            assert!(spell.has_valid_effects());
            assert!(spell.description.contains("one-round tether"));
            assert!(spell.description.contains("non-creature targets"));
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
                panic!("Carpe Retractum should use one Strength save")
            };
            assert_eq!(ability.as_str(), "core.ability.strength");
            assert!(!half_damage_on_success);
            assert!(matches!(
                on_success.as_slice(),
                [SpellEffect::PullTogether {
                    base_feet_per_actor: 10,
                    feet_per_slot_above_base: 5,
                    mode: storyforge_core::PullMode::CasterOnly,
                }]
            ));
            assert!(matches!(
                on_failure.as_slice(),
                [SpellEffect::PullTogether {
                    base_feet_per_actor: 10,
                    feet_per_slot_above_base: 5,
                    mode: storyforge_core::PullMode::BothOrAvailable,
                }]
            ));
        }
    }

    #[test]
    fn flipendo_matches_source_save_damage_knockback_and_prone_in_both_wands_packs() {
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
            assert!(
                spell
                    .description
                    .contains("A failed save also knocks the target prone")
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
                panic!("Flipendo should use one Strength saving throw")
            };
            assert_eq!(ability.as_str(), "core.ability.strength");
            assert!(*half_damage_on_success);
            assert!(matches!(
                on_success.as_slice(),
                [
                    SpellEffect::Damage { dice, damage_type, .. },
                    SpellEffect::Knockback { base_feet: 5, casting_modifier_multiplier: 0, feet_per_spell_level_above_base: 0, allow_held_object_target: false, contest_strength_modifier: None }
                ] if dice == &[DiceGroup { count: 1, sides: 10 }]
                    && damage_type.as_str() == "ww.damage.bludgeoning"
            ));
            assert!(matches!(
                on_failure.as_slice(),
                [
                    SpellEffect::Damage { dice, damage_type, .. },
                    SpellEffect::Knockback { base_feet: 0, casting_modifier_multiplier: 5, feet_per_spell_level_above_base: 0, allow_held_object_target: false, contest_strength_modifier: None },
                    SpellEffect::ApplyCondition { condition, rounds: 1, .. }
                ] if dice == &[DiceGroup { count: 1, sides: 10 }]
                    && damage_type.as_str() == "ww.damage.bludgeoning"
                    && condition.as_str() == "ww.condition.petrificus-prone"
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
    fn depulso_matches_pdf_page_70_creature_push_and_upcast_distance_in_both_wands_packs() {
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
                .find(|spell| spell.id.as_str() == "ww.spell.depulso")
                .expect("W&W pack should include Depulso");
            assert_eq!(spell.level, 3);
            assert_eq!(spell.school, "Charms");
            assert_eq!(
                spell.casting.targets,
                SpellTargets::VisibleCreatureWithin { feet: 60 }
            );
            assert!(spell.description.contains("5 feet plus five times"));
            assert!(spell.description.contains("Strength check with +8"));
            assert!(
                spell
                    .description
                    .contains("10 feet per effective spell level above 3rd")
            );
            assert!(
                spell
                    .description
                    .contains("creature or an object it wears or carries")
            );
            assert!(
                spell
                    .description
                    .contains("worn items and targets outside the duel remain unsupported")
            );
            assert!(matches!(
                spell.effects.as_slice(),
                [SpellEffect::Knockback {
                    base_feet: 5,
                    casting_modifier_multiplier: 5,
                    feet_per_spell_level_above_base: 10,
                    allow_held_object_target: true,
                    contest_strength_modifier: Some(8),
                }]
            ));
            assert!(ruleset.catalog.magic_profiles.iter().all(|profile| {
                profile.spell_grants.iter().any(|grant| {
                    grant
                        .spells
                        .iter()
                        .any(|id| id.as_str() == "ww.spell.depulso")
                })
            }));
        }
    }

    #[test]
    fn depulso_contest_requires_strength_athletics_in_both_wands_packs() {
        let roots = [
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../rulesets/wands-wizards"),
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo/ruleset"),
        ];
        for root in roots {
            let mut ruleset = load_ruleset(&root).expect("W&W pack should load");
            ruleset
                .catalog
                .skills
                .retain(|skill| !skill.title.eq_ignore_ascii_case("Athletics"));
            assert!(validate_ruleset(&ruleset).iter().any(|diagnostic| {
                diagnostic.code == "ruleset.knockback-contest-requires-athletics"
            }));
        }
    }

    #[test]
    fn digitus_wibbly_matches_pdf_page_71_start_turn_save_in_both_wands_packs() {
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
                .find(|spell| spell.id.as_str() == "ww.spell.digitus-wibbly")
                .expect("W&W pack should include Digitus Wibbly");
            assert_eq!(spell.level, 1);
            assert_eq!(spell.school, "Jinxes");
            assert_eq!(
                spell.casting.targets,
                SpellTargets::OpponentWithin { feet: 60 }
            );
            assert!(spell.description.contains("start of each turn"));
            assert!(matches!(
                spell.effects.as_slice(),
                [SpellEffect::RangedSpellAttack { on_hit, .. }]
                    if matches!(on_hit.as_slice(), [SpellEffect::ApplyCondition {
                        condition,
                        rounds: 10,
                        ends_on_save: Some(ability),
                        save_timing: storyforge_core::ConditionSaveTiming::StartOfTurn,
                        ..
                    }] if condition.as_str() == "ww.condition.digitus-wibbly"
                        && ability.as_str() == "core.ability.dexterity")
            ));
            assert!(ruleset.catalog.conditions.iter().any(|condition| {
                condition.id.as_str() == "ww.condition.digitus-wibbly"
                    && condition.attack_rolls_by == Some(storyforge_core::RollMode::Disadvantage)
            }));
            assert!(ruleset.catalog.magic_profiles.iter().all(|profile| {
                profile.spell_grants.iter().any(|grant| {
                    grant
                        .spells
                        .iter()
                        .any(|id| id.as_str() == "ww.spell.digitus-wibbly")
                })
            }));
        }
    }

    #[test]
    fn wands_wizards_ritual_tags_match_the_source_in_both_packs() {
        let roots = [
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../rulesets/wands-wizards"),
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo/ruleset"),
        ];
        let rituals = [
            "deprimo",
            "diffindo",
            "engorgio",
            "exhilaro",
            "expecto-patronum",
            "glacius",
            "inanimatus-conjurus",
            "incarcerous",
            "incendio",
            "intus-sunt",
            "locomotor",
            "lumos-maxima",
            "mobilicorpus",
            "novum-spirare",
            "obscuro",
            "perfusorius",
            "reducio",
            "vigilatus",
        ];
        for root in roots {
            let ruleset = load_ruleset(&root).expect("W&W pack should load");
            for name in rituals {
                let id = format!("ww.spell.{name}");
                let spell = ruleset
                    .catalog
                    .spells
                    .iter()
                    .find(|spell| spell.id.as_str() == id)
                    .expect("source ritual should be in the catalog");
                assert!(spell.ritual, "{id} in {}", root.display());
            }
            for name in ["densaugeo", "crinus-muto", "accio"] {
                let id = format!("ww.spell.{name}");
                let spell = ruleset
                    .catalog
                    .spells
                    .iter()
                    .find(|spell| spell.id.as_str() == id)
                    .expect("control spell should be in the catalog");
                assert!(!spell.ritual, "{id} in {}", root.display());
            }
        }
    }

    #[test]
    fn exhilaro_grants_only_typed_fear_save_advantage_in_both_wands_packs() {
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
                .find(|spell| spell.id.as_str() == "ww.spell.exhilaro")
                .expect("W&W pack should include Exhilaro");
            assert_eq!(spell.level, 1);
            assert_eq!(spell.school, "Charms");
            assert_eq!(
                spell.casting.targets,
                SpellTargets::VisibleCreatureWithin { feet: 30 }
            );
            assert!(spell.ritual);
            assert!(spell.description.contains("concentration-based"));
            assert!(matches!(
                spell.effects.as_slice(),
                [SpellEffect::ApplyCondition {
                    condition,
                    rounds: 100,
                    ..
                }] if condition.as_str() == "ww.condition.exhilaro-ward"
            ));
            assert!(ruleset.catalog.conditions.iter().any(|condition| {
                condition.id.as_str() == "ww.condition.frightened"
                    && condition.tags == [storyforge_core::ConditionTag::Frightened]
            }));
            assert!(ruleset.catalog.conditions.iter().any(|condition| {
                condition.id.as_str() == "ww.condition.exhilaro-ward"
                    && condition.saving_throw_advantage_against
                        == [storyforge_core::ConditionTag::Frightened]
            }));
            assert!(ruleset.catalog.features.iter().any(|feature| {
                feature.id.as_str() == "ww.feature.school.healing.unshakable-nerves"
                    && feature.effects
                        == [storyforge_core::AtomicEffect::GrantSaveAdvantageAgainst(
                            storyforge_core::ConditionTag::Frightened,
                        )]
            }));
            assert!(ruleset.catalog.features.iter().any(|feature| {
                feature.id.as_str() == "ww.feature.gryffindor"
                    && feature.effects
                        == [
                            storyforge_core::AtomicEffect::GrantSaveAdvantageAgainstExcept {
                                condition_tag: storyforge_core::ConditionTag::Frightened,
                                excluded_tag: storyforge_core::ConditionTag::DementorFear,
                            },
                        ]
            }));
        }
    }

    #[test]
    fn locomotor_mortis_models_its_supported_save_and_movement_effect_in_both_packs() {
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
                .find(|spell| spell.id.as_str() == "ww.spell.locomotor-mortis")
                .expect("W&W pack should include Locomotor Mortis");
            assert_eq!(spell.level, 1);
            assert_eq!(spell.school, "Jinxes");
            assert_eq!(
                spell.casting.targets,
                SpellTargets::VisibleCreatureWithin { feet: 90 }
            );
            assert!(spell.description.contains("Each movement triggers"));
            assert!(
                spell
                    .description
                    .contains("without this spell's disadvantage")
            );
            assert!(spell.description.contains("until the target stands"));
            assert!(
                spell
                    .description
                    .contains("Attack types, close-range penalties")
            );
            assert!(matches!(
                spell.effects.as_slice(),
                [SpellEffect::SavingThrow {
                    ability,
                    on_success,
                    on_failure,
                    ..
                }] if ability.as_str() == "core.ability.wisdom"
                    && on_success.is_empty()
                    && matches!(on_failure.as_slice(), [SpellEffect::ApplyCondition {
                        condition,
                        rounds: 10,
                        ..
                    }] if condition.as_str() == "ww.condition.locomotor-mortis")
            ));
            let condition = ruleset
                .catalog
                .conditions
                .iter()
                .find(|condition| condition.id.as_str() == "ww.condition.locomotor-mortis")
                .expect("Locomotor Mortis should configure its active condition");
            assert_eq!(
                condition.disadvantage_on_saves,
                [ContentId::new("core.ability.dexterity").unwrap()]
            );
            assert_eq!(
                condition.movement_restriction,
                Some(storyforge_core::MovementRestriction::Halved)
            );
            let trigger = condition
                .movement_trigger
                .as_ref()
                .expect("movement should trigger a Dexterity save");
            assert_eq!(trigger.ability.as_str(), "core.ability.dexterity");
            assert_eq!(
                trigger.condition_on_failure.as_str(),
                "ww.condition.petrificus-prone"
            );
            assert_eq!(trigger.condition_rounds, 1);
            assert_eq!(
                trigger.damage_on_failure.damage_type.as_str(),
                "ww.damage.bludgeoning"
            );
            assert_eq!(
                trigger.damage_on_failure.dice,
                [DiceGroup { count: 2, sides: 4 }]
            );
        }
    }

    #[test]
    fn locomotor_wibbly_models_its_ranged_prone_effect_in_both_wands_packs() {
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
                .find(|spell| spell.id.as_str() == "ww.spell.locomotor-wibbly")
                .expect("W&W pack should include Locomotor Wibbly");
            assert_eq!(spell.level, 0);
            assert_eq!(spell.school, "Jinxes");
            assert_eq!(
                spell.casting.targets,
                SpellTargets::OpponentWithin { feet: 60 }
            );
            assert!(
                spell
                    .description
                    .contains("until it spends half its speed to stand")
            );
            let prone = ruleset
                .catalog
                .conditions
                .iter()
                .find(|condition| condition.id.as_str() == "ww.condition.petrificus-prone")
                .expect("W&W pack should define Prone");
            assert!(prone.tags.contains(&storyforge_core::ConditionTag::Prone));
            assert!(prone.description.contains("until it stands"));
            assert!(prone.description.contains("does not model attack types"));
            assert!(matches!(
                spell.effects.as_slice(),
                [SpellEffect::RangedSpellAttack { on_hit, .. }]
                    if matches!(on_hit.as_slice(), [SpellEffect::ApplyCondition {
                        condition,
                        rounds: 1,
                        ..
                    }] if condition.as_str() == "ww.condition.petrificus-prone")
            ));
        }
    }

    #[test]
    fn genu_recurvatum_models_its_source_attack_and_half_speed_in_both_packs() {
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
                .find(|spell| spell.id.as_str() == "ww.spell.genu-recurvatum")
                .expect("W&W pack should include Genu Recurvatum");
            assert_eq!(spell.level, 0);
            assert_eq!(spell.school, "Jinxes");
            assert_eq!(
                spell.casting.targets,
                SpellTargets::OpponentWithin { feet: 60 }
            );
            assert!(matches!(
                spell.effects.as_slice(),
                [SpellEffect::RangedSpellAttack { on_hit, .. }]
                    if matches!(on_hit.as_slice(), [SpellEffect::ApplyCondition {
                        condition,
                        rounds: 10,
                        ..
                    }] if condition.as_str() == "ww.condition.genu-recurvatum")
            ));
            assert!(ruleset.catalog.conditions.iter().any(|condition| {
                condition.id.as_str() == "ww.condition.genu-recurvatum"
                    && condition.movement_restriction
                        == Some(storyforge_core::MovementRestriction::Halved)
            }));
        }
    }

    #[test]
    fn sustained_action_validation_rejects_unknown_escape_ability() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../rulesets/wands-wizards");
        let mut ruleset = load_ruleset(&root).expect("W&W ruleset should load");
        let orbis = ruleset
            .catalog
            .conditions
            .iter_mut()
            .find(|condition| condition.id.as_str() == "ww.condition.orbis")
            .unwrap();
        orbis.sustained_action.as_mut().unwrap().escape_ability =
            ContentId::new("test.ability.unknown").unwrap();
        assert!(validate_ruleset(&ruleset).iter().any(|diagnostic| {
            diagnostic.code == "ruleset.invalid-condition"
                && diagnostic.message.contains("ww.condition.orbis")
        }));
    }

    #[test]
    fn concentration_spell_requires_constitution_in_the_ruleset() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../rulesets/wands-wizards");
        let mut ruleset = load_ruleset(&root).expect("W&W ruleset should load");
        ruleset
            .catalog
            .abilities
            .retain(|ability| ability.id.as_str() != "core.ability.constitution");
        let diagnostics = validate_ruleset(&ruleset);
        assert!(diagnostics.iter().any(|diagnostic| {
            diagnostic.code == "ruleset.missing-concentration-ability"
                && diagnostic.message.contains("ww.spell.orbis")
        }));
        assert!(diagnostics.iter().any(|diagnostic| {
            diagnostic.code == "ruleset.missing-concentration-ability"
                && diagnostic.message.contains("ww.spell.protego")
                && diagnostic.message.contains("dedication")
        }));
        assert!(diagnostics.iter().any(|diagnostic| {
            diagnostic.code == "ruleset.missing-concentration-ability"
                && diagnostic.message.contains("ww.spell.petrificus-totalus")
                && diagnostic.message.contains("dedication")
        }));
        assert!(diagnostics.iter().any(|diagnostic| {
            diagnostic.code == "ruleset.missing-concentration-ability"
                && diagnostic.message.contains("ww.spell.protego-maxima")
                && diagnostic.message.contains("dedication")
        }));
    }

    #[test]
    fn condition_save_disadvantage_requires_unique_known_abilities() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../rulesets/wands-wizards");
        for abilities in [
            vec![ContentId::new("test.ability.unknown").unwrap()],
            vec![ContentId::new("core.ability.dexterity").unwrap(); 2],
        ] {
            let mut ruleset = load_ruleset(&root).expect("W&W ruleset should load");
            let orbis = ruleset
                .catalog
                .conditions
                .iter_mut()
                .find(|condition| condition.id.as_str() == "ww.condition.orbis")
                .unwrap();
            orbis.disadvantage_on_saves = abilities;
            assert!(validate_ruleset(&ruleset).iter().any(|diagnostic| {
                diagnostic.code == "ruleset.invalid-condition"
                    && diagnostic.message.contains("ww.condition.orbis")
            }));
        }
    }

    #[test]
    fn condition_save_damage_adjustment_requires_unique_known_abilities() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../rulesets/wands-wizards");
        for abilities in [
            vec![ContentId::new("test.ability.unknown").unwrap()],
            vec![ContentId::new("core.ability.dexterity").unwrap(); 2],
            Vec::new(),
        ] {
            let mut ruleset = load_ruleset(&root).expect("W&W ruleset should load");
            let maxima = ruleset
                .catalog
                .conditions
                .iter_mut()
                .find(|condition| condition.id.as_str() == "ww.condition.protego-maxima")
                .expect("Protego Maxima defense condition should be defined");
            maxima.saving_throw_damage_adjustment =
                Some(storyforge_core::SavingThrowDamageAdjustment {
                    abilities,
                    on_success: storyforge_core::SaveDamageOutcome::Prevented,
                    on_failure: storyforge_core::SaveDamageOutcome::Half,
                });
            assert!(validate_ruleset(&ruleset).iter().any(|diagnostic| {
                diagnostic.code == "ruleset.invalid-condition"
                    && diagnostic.message.contains("ww.condition.protego-maxima")
            }));
        }
    }

    #[test]
    fn save_advantage_effects_require_a_matching_feature_condition_tag() {
        let root =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo/ruleset");
        let mut ruleset = load_ruleset(&root).expect("Academy ruleset should load");
        for condition in &mut ruleset.catalog.conditions {
            condition
                .tags
                .retain(|tag| *tag != storyforge_core::ConditionTag::Frightened);
        }
        ruleset.catalog.options[0].effects.push(
            storyforge_core::AtomicEffect::GrantSaveAdvantageAgainst(
                storyforge_core::ConditionTag::Frightened,
            ),
        );

        let diagnostics = validate_ruleset(&ruleset);
        assert!(
            diagnostics
                .iter()
                .any(|diagnostic| { diagnostic.code == "ruleset.missing-condition-tag" })
        );
        assert!(
            diagnostics
                .iter()
                .any(|diagnostic| { diagnostic.code == "ruleset.invalid-passive-feature-effect" })
        );
    }

    #[test]
    fn save_advantage_exclusion_must_differ_from_its_condition_tag() {
        let root =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo/ruleset");
        let mut ruleset = load_ruleset(&root).expect("Academy ruleset should load");
        let gryffindor = ruleset
            .catalog
            .features
            .iter_mut()
            .find(|feature| feature.id.as_str() == "ww.feature.gryffindor")
            .expect("Gryffindor feature should be present");
        gryffindor.effects.push(
            storyforge_core::AtomicEffect::GrantSaveAdvantageAgainstExcept {
                condition_tag: storyforge_core::ConditionTag::Frightened,
                excluded_tag: storyforge_core::ConditionTag::Frightened,
            },
        );

        assert!(
            validate_ruleset(&ruleset).iter().any(|diagnostic| {
                diagnostic.code == "ruleset.invalid-save-advantage-exclusion"
            })
        );
    }

    #[test]
    fn proficient_check_floor_requires_known_unique_abilities_and_feature_ownership() {
        let root =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo/ruleset");
        let make_effect = |abilities: Vec<ContentId>, minimum| {
            AtomicEffect::FloorProficientAbilityCheckD20 { abilities, minimum }
        };
        let intelligence = ContentId::new("core.ability.intelligence").unwrap();
        let wisdom = ContentId::new("core.ability.wisdom").unwrap();
        let cases = [
            (
                make_effect(vec![ContentId::new("test.ability.unknown").unwrap()], 6),
                "ruleset.missing-reference",
            ),
            (
                make_effect(Vec::new(), 6),
                "ruleset.empty-proficient-check-abilities",
            ),
            (
                make_effect(vec![intelligence.clone(), intelligence.clone()], 6),
                "ruleset.duplicate-proficient-check-ability",
            ),
            (
                make_effect(vec![intelligence.clone()], 0),
                "ruleset.invalid-proficient-check-d20-floor",
            ),
            (
                make_effect(vec![wisdom.clone()], 21),
                "ruleset.invalid-proficient-check-d20-floor",
            ),
        ];
        for (effect, expected_code) in cases {
            let mut ruleset = load_ruleset(&root).expect("Academy ruleset should load");
            let ravenclaw = ruleset
                .catalog
                .features
                .iter_mut()
                .find(|feature| feature.id.as_str() == "ww.feature.ravenclaw")
                .expect("Ravenclaw feature should be defined");
            ravenclaw.effects = vec![effect];
            assert!(
                validate_ruleset(&ruleset)
                    .iter()
                    .any(|diagnostic| diagnostic.code == expected_code)
            );
        }

        let mut ruleset = load_ruleset(&root).expect("Academy ruleset should load");
        ruleset.catalog.options[0]
            .effects
            .push(make_effect(vec![intelligence, wisdom], 6));
        assert!(
            validate_ruleset(&ruleset)
                .iter()
                .any(|diagnostic| { diagnostic.code == "ruleset.invalid-passive-feature-effect" })
        );
    }

    #[test]
    fn spell_healing_bonus_is_feature_only_and_range_checked() {
        let root =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo/ruleset");
        let mut ruleset = load_ruleset(&root).expect("Academy ruleset should load");
        let effect = storyforge_core::AtomicEffect::BonusSpellHealing {
            minimum_spell_level: 0,
            base_bonus: u16::MAX,
            bonus_per_spell_level: u16::MAX,
        };
        let feature = ruleset
            .catalog
            .features
            .iter_mut()
            .find(|feature| feature.id.as_str() == "ww.feature.ravenclaw")
            .expect("Ravenclaw should be present");
        feature.effects = vec![effect];
        assert!(
            validate_ruleset(&ruleset)
                .iter()
                .any(|diagnostic| diagnostic.code == "ruleset.invalid-spell-healing-bonus")
        );

        ruleset.catalog.options[0]
            .effects
            .push(storyforge_core::AtomicEffect::BonusSpellHealing {
                minimum_spell_level: 1,
                base_bonus: 2,
                bonus_per_spell_level: 1,
            });
        assert!(
            validate_ruleset(&ruleset)
                .iter()
                .any(|diagnostic| { diagnostic.code == "ruleset.invalid-passive-feature-effect" })
        );
    }

    #[test]
    fn spell_damage_bonus_dice_requires_positive_dice_and_feature_ownership() {
        let root =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo/ruleset");
        let invalid_dice = [
            Vec::new(),
            vec![storyforge_core::DiceGroup { count: 0, sides: 6 }],
            vec![storyforge_core::DiceGroup { count: 1, sides: 0 }],
        ];
        for dice in invalid_dice {
            let mut ruleset = load_ruleset(&root).expect("Academy ruleset should load");
            let feature = ruleset
                .catalog
                .features
                .iter_mut()
                .find(|feature| feature.id.as_str() == "ww.feature.ravenclaw")
                .expect("Ravenclaw should be present");
            feature.effects = vec![storyforge_core::AtomicEffect::BonusSpellDamageDice { dice }];
            assert!(
                validate_ruleset(&ruleset)
                    .iter()
                    .any(|diagnostic| diagnostic.code == "ruleset.invalid-spell-damage-bonus-dice")
            );
        }

        let mut ruleset = load_ruleset(&root).expect("Academy ruleset should load");
        ruleset.catalog.options[0].effects.push(
            storyforge_core::AtomicEffect::BonusSpellDamageDice {
                dice: vec![storyforge_core::DiceGroup { count: 1, sides: 6 }],
            },
        );
        assert!(
            validate_ruleset(&ruleset)
                .iter()
                .any(|diagnostic| diagnostic.code == "ruleset.invalid-passive-feature-effect")
        );
    }

    #[test]
    fn devicto_and_impedimenta_block_reactions_in_both_wands_packs() {
        let roots = [
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../rulesets/wands-wizards"),
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo/ruleset"),
        ];
        for root in roots {
            let ruleset = load_ruleset(&root).expect("W&W pack should load");
            for id in ["ww.condition.devicto", "ww.condition.impedimenta"] {
                let condition = ruleset
                    .catalog
                    .conditions
                    .iter()
                    .find(|condition| condition.id.as_str() == id)
                    .unwrap();
                assert!(
                    condition
                        .tags
                        .contains(&storyforge_core::ConditionTag::PreventsReactions)
                );
                assert_eq!(
                    condition
                        .tags
                        .contains(&storyforge_core::ConditionTag::ActionOrBonusAction),
                    id == "ww.condition.impedimenta"
                );
                assert_eq!(
                    condition
                        .tags
                        .contains(&storyforge_core::ConditionTag::SingleAttackPerTurn),
                    id == "ww.condition.impedimenta"
                );
            }
            let spell = ruleset
                .catalog
                .spells
                .iter()
                .find(|spell| spell.id.as_str() == "ww.spell.devicto")
                .unwrap();
            assert!(
                matches!(spell.effects.as_slice(), [storyforge_core::SpellEffect::RangedSpellAttack { on_hit, .. }]
                if on_hit.iter().any(|effect| matches!(effect, storyforge_core::SpellEffect::ApplyCondition { condition, rounds: 1, .. } if condition.as_str() == "ww.condition.devicto")))
            );
        }
    }

    #[test]
    fn remarkable_aim_requires_an_atomic_feature_in_both_wands_packs() {
        let roots = [
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../rulesets/wands-wizards"),
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo/ruleset"),
        ];
        for root in roots {
            let mut ruleset = load_ruleset(&root).expect("W&W pack should load");
            let feature = ruleset
                .catalog
                .features
                .iter()
                .find(|feature| feature.id.as_str() == "ww.feature.feat.remarkable-aim")
                .expect("Remarkable Aim feature exists");
            assert_eq!(
                feature.effects.as_slice(),
                [storyforge_core::AtomicEffect::ReduceCoverForRangedSpellAttacks]
            );
            assert_eq!(
                ruleset.catalog.cover.as_ref().unwrap().three_quarters_bonus,
                Some(5)
            );
            ruleset.catalog.options[0]
                .effects
                .push(storyforge_core::AtomicEffect::ReduceCoverForRangedSpellAttacks);
            assert!(
                validate_ruleset(&ruleset)
                    .iter()
                    .any(|diagnostic| diagnostic.code == "ruleset.invalid-passive-feature-effect")
            );
        }
    }

    #[test]
    fn target_practice_is_a_typed_atomic_feature_effect_in_both_wands_packs() {
        let roots = [
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../rulesets/wands-wizards"),
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo/ruleset"),
        ];
        for root in roots {
            let mut ruleset = load_ruleset(&root).expect("W&W pack should load");
            let feature = ruleset
                .catalog
                .features
                .iter()
                .find(|feature| feature.id.as_str() == "ww.feature.school.charms.target-practice")
                .expect("both W&W packs should define Target Practice");
            assert_eq!(
                feature.effects.as_slice(),
                [storyforge_core::AtomicEffect::BonusHalfDexterityToSpellAttack]
            );

            ruleset.catalog.options[0]
                .effects
                .push(storyforge_core::AtomicEffect::BonusHalfDexterityToSpellAttack);
            assert!(
                validate_ruleset(&ruleset)
                    .iter()
                    .any(|diagnostic| diagnostic.code == "ruleset.invalid-passive-feature-effect")
            );
        }
    }

    #[test]
    fn veela_charm_is_a_valid_long_rest_feature_in_both_wands_packs() {
        let roots = [
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../rulesets/wands-wizards"),
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo/ruleset"),
        ];

        for root in roots {
            let mut ruleset = load_ruleset(&root).expect("W&W ruleset should load");
            assert!(
                validate_ruleset(&ruleset)
                    .iter()
                    .all(|diagnostic| diagnostic.severity != Severity::Error),
                "the bundled Veela charm feature should validate"
            );

            let feature_index = ruleset
                .catalog
                .features
                .iter()
                .position(|feature| feature.id.as_str() == "ww.feature.feat.veela-charm")
                .expect("both packs should define Veela Charm");
            assert!(
                ruleset.catalog.features[feature_index]
                    .effects
                    .iter()
                    .any(|effect| matches!(
                        effect,
                        storyforge_core::AtomicEffect::CharmHumanoid { .. }
                    ))
            );

            let condition_index = ruleset
                .catalog
                .conditions
                .iter()
                .position(|condition| condition.id.as_str() == "ww.condition.veela-charmed")
                .expect("both packs should define the charmed condition");
            ruleset.catalog.conditions[condition_index].ends_when_harmed_by_player = false;
            assert!(
                validate_ruleset(&ruleset)
                    .iter()
                    .any(|diagnostic| { diagnostic.code == "ruleset.invalid-charm-condition" })
            );

            ruleset.catalog.conditions[condition_index].ends_when_harmed_by_player = true;
            let feature = &mut ruleset.catalog.features[feature_index];
            feature.effects.retain(|effect| {
                !matches!(effect, storyforge_core::AtomicEffect::GrantResource { .. })
            });
            assert!(
                validate_ruleset(&ruleset)
                    .iter()
                    .any(|diagnostic| { diagnostic.code == "ruleset.invalid-charm-resource" })
            );
        }
    }

    #[test]
    fn martial_artist_damage_die_is_validated_in_both_packs() {
        let roots = [
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../rulesets/wands-wizards"),
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo/ruleset"),
        ];
        for root in roots {
            let mut ruleset = load_ruleset(&root).expect("W&W pack should load");
            let feature = ruleset
                .catalog
                .features
                .iter_mut()
                .find(|feature| feature.id.as_str() == "ww.feature.feat.martial-artist")
                .expect("both packs should define Martial Artist");
            assert_eq!(
                feature.effects,
                vec![
                    storyforge_core::AtomicEffect::UnarmedStrikeDamageDie(6),
                    storyforge_core::AtomicEffect::GrantAttackAdvantageAgainstGrappled,
                    storyforge_core::AtomicEffect::GrantBonusGrappleAfterUnarmedHit,
                    storyforge_core::AtomicEffect::GrantGrapplePin,
                    storyforge_core::AtomicEffect::GrantGrappleTakedown,
                    storyforge_core::AtomicEffect::GrantGrappleDisarm,
                ]
            );
            let prone = ruleset
                .catalog
                .conditions
                .iter_mut()
                .find(|condition| condition.tags.contains(&ConditionTag::Prone))
                .unwrap();
            prone.tags.retain(|tag| *tag != ConditionTag::Prone);
            assert!(validate_ruleset(&ruleset).iter().any(|diagnostic| {
                diagnostic.code == "ruleset.missing-takedown-prone-condition"
            }));
            let pin = ruleset
                .catalog
                .conditions
                .iter_mut()
                .find(|condition| {
                    condition
                        .tags
                        .contains(&storyforge_core::ConditionTag::GrapplePin)
                })
                .expect("both packs should define the Pin condition");
            pin.movement_restriction = None;
            assert!(
                validate_ruleset(&ruleset)
                    .iter()
                    .any(|diagnostic| { diagnostic.code == "ruleset.invalid-condition" })
            );
            let pin = ruleset
                .catalog
                .conditions
                .iter_mut()
                .find(|condition| condition.tags.contains(&ConditionTag::GrapplePin))
                .unwrap();
            pin.tags.retain(|tag| *tag != ConditionTag::GrapplePin);
            assert!(
                validate_ruleset(&ruleset).iter().any(|diagnostic| {
                    diagnostic.code == "ruleset.invalid-grapple-pin-condition"
                })
            );
            let feature = ruleset
                .catalog
                .features
                .iter_mut()
                .find(|feature| feature.id.as_str() == "ww.feature.feat.martial-artist")
                .unwrap();
            feature.effects = vec![storyforge_core::AtomicEffect::UnarmedStrikeDamageDie(1)];
            assert!(
                validate_ruleset(&ruleset)
                    .iter()
                    .any(|diagnostic| diagnostic.code == "ruleset.invalid-unarmed-damage-die")
            );
            ruleset.catalog.options[0]
                .effects
                .push(storyforge_core::AtomicEffect::UnarmedStrikeDamageDie(6));
            assert!(
                validate_ruleset(&ruleset)
                    .iter()
                    .any(|diagnostic| diagnostic.code == "ruleset.invalid-passive-feature-effect")
            );
        }
    }

    #[test]
    fn muggle_dueling_is_typed_and_restricted_to_atomic_features() {
        let roots = [
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../rulesets/wands-wizards"),
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo/ruleset"),
        ];
        for root in roots {
            let mut ruleset = load_ruleset(&root).expect("W&W pack should load");
            let feature = ruleset
                .catalog
                .features
                .iter()
                .find(|feature| feature.id.as_str() == "ww.feature.school.charms.muggle-dueling")
                .expect("both W&W packs should define Muggle Dueling");
            assert_eq!(
                feature.effects.as_slice(),
                [
                    storyforge_core::AtomicEffect::BonusProficiencyToUnarmedStrikeDamage,
                    storyforge_core::AtomicEffect::AddProficiencyBonusToAbilityCheck {
                        ability: storyforge_core::Ability::Strength,
                        tags: vec![
                            storyforge_core::AbilityCheckTag::Grapple,
                            storyforge_core::AbilityCheckTag::Disarm,
                        ],
                    },
                ]
            );

            ruleset.catalog.options[0]
                .effects
                .push(storyforge_core::AtomicEffect::BonusProficiencyToUnarmedStrikeDamage);
            ruleset.catalog.options[0].effects.push(
                storyforge_core::AtomicEffect::AddProficiencyBonusToAbilityCheck {
                    ability: storyforge_core::Ability::Strength,
                    tags: vec![storyforge_core::AbilityCheckTag::Grapple],
                },
            );
            assert!(
                validate_ruleset(&ruleset)
                    .iter()
                    .any(|diagnostic| diagnostic.code == "ruleset.invalid-passive-feature-effect")
            );

            let feature_index = ruleset
                .catalog
                .features
                .iter()
                .position(|feature| {
                    feature.id.as_str() == "ww.feature.school.charms.muggle-dueling"
                })
                .expect("Muggle Dueling feature remains present");
            for (tags, expected_code) in [
                (Vec::new(), "ruleset.empty-proficiency-ability-check-tags"),
                (
                    vec![
                        storyforge_core::AbilityCheckTag::Grapple,
                        storyforge_core::AbilityCheckTag::Grapple,
                    ],
                    "ruleset.duplicate-proficiency-ability-check-tag",
                ),
            ] {
                ruleset.catalog.features[feature_index].effects = vec![
                    storyforge_core::AtomicEffect::AddProficiencyBonusToAbilityCheck {
                        ability: storyforge_core::Ability::Strength,
                        tags,
                    },
                ];
                assert!(
                    validate_ruleset(&ruleset)
                        .iter()
                        .any(|diagnostic| diagnostic.code == expected_code)
                );
            }
        }
    }

    #[test]
    fn attack_action_count_is_valid_only_on_atomic_features_and_in_range() {
        let root =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo/ruleset");
        let mut ruleset = load_ruleset(&root).expect("Academy ruleset should load");
        ruleset
            .catalog
            .features
            .first_mut()
            .expect("Academy ruleset should define an atomic feature")
            .effects
            .push(AtomicEffect::AttackActionAttackCount { attacks: 1 });
        assert!(
            validate_ruleset(&ruleset)
                .iter()
                .any(|diagnostic| { diagnostic.code == "ruleset.invalid-attack-action-count" })
        );

        ruleset
            .catalog
            .features
            .first_mut()
            .expect("Academy ruleset should define an atomic feature")
            .effects
            .pop();
        ruleset
            .catalog
            .options
            .first_mut()
            .expect("Academy ruleset should define a character option")
            .effects
            .push(AtomicEffect::AttackActionAttackCount { attacks: 2 });
        assert!(
            validate_ruleset(&ruleset)
                .iter()
                .any(|diagnostic| { diagnostic.code == "ruleset.invalid-passive-feature-effect" })
        );
    }

    #[test]
    fn phoenix_song_is_typed_and_restricted_to_atomic_features() {
        let roots = [
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../rulesets/wands-wizards"),
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo/ruleset"),
        ];
        for root in roots {
            let mut ruleset = load_ruleset(&root).expect("W&W pack should load");
            let feature_index = ruleset
                .catalog
                .features
                .iter()
                .position(|feature| feature.id.as_str() == "ww.feature.school.healing.phoenix-song")
                .expect("both W&W packs should define Phoenix Song");
            assert_eq!(
                ruleset.catalog.features[feature_index].effects,
                [
                    storyforge_core::AtomicEffect::GrantProficiency {
                        domain: storyforge_core::ProficiencyDomain::Skill,
                        id: storyforge_core::ContentId::new("ww.skill.persuasion")
                            .expect("valid skill ID"),
                    },
                    storyforge_core::AtomicEffect::GrantAbilityCheckAdvantage {
                        ability: storyforge_core::Ability::Charisma,
                        tags: vec![
                            storyforge_core::AbilityCheckTag::EasePain,
                            storyforge_core::AbilityCheckTag::MaintainComposure,
                        ],
                    },
                ]
            );

            ruleset.catalog.features[feature_index].effects[1] =
                storyforge_core::AtomicEffect::GrantAbilityCheckAdvantage {
                    ability: storyforge_core::Ability::Charisma,
                    tags: vec![
                        storyforge_core::AbilityCheckTag::EasePain,
                        storyforge_core::AbilityCheckTag::EasePain,
                    ],
                };
            assert!(validate_ruleset(&ruleset).iter().any(|diagnostic| {
                diagnostic.code == "ruleset.duplicate-ability-check-advantage-tag"
            }));

            ruleset.catalog.features[feature_index].effects[1] =
                storyforge_core::AtomicEffect::GrantAbilityCheckAdvantage {
                    ability: storyforge_core::Ability::Charisma,
                    tags: Vec::new(),
                };
            assert!(validate_ruleset(&ruleset).iter().any(|diagnostic| {
                diagnostic.code == "ruleset.empty-ability-check-advantage-tags"
            }));

            ruleset.catalog.options[0].effects.push(
                storyforge_core::AtomicEffect::GrantAbilityCheckAdvantage {
                    ability: storyforge_core::Ability::Charisma,
                    tags: vec![storyforge_core::AbilityCheckTag::EasePain],
                },
            );
            assert!(
                validate_ruleset(&ruleset)
                    .iter()
                    .any(|diagnostic| diagnostic.code == "ruleset.invalid-passive-feature-effect")
            );
        }
    }

    #[test]
    fn folio_bruti_is_a_typed_proficient_skill_bonus_in_both_wands_packs() {
        let roots = [
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../rulesets/wands-wizards"),
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo/ruleset"),
        ];
        for root in roots {
            let mut ruleset = load_ruleset(&root).expect("W&W pack should load");
            let effect = storyforge_core::AtomicEffect::AddAbilityModifierToProficientSkillCheck {
                skill: storyforge_core::ContentId::new("ww.skill.magical_creatures")
                    .expect("valid skill ID"),
                ability: storyforge_core::Ability::Intelligence,
            };
            let feature = ruleset
                .catalog
                .features
                .iter_mut()
                .find(|feature| feature.id.as_str() == "ww.feature.school.magizoology.folio-bruti")
                .expect("both W&W packs should define Folio Bruti");
            assert_eq!(feature.effects.as_slice(), std::slice::from_ref(&effect));
            feature.effects = vec![
                storyforge_core::AtomicEffect::AddAbilityModifierToProficientSkillCheck {
                    skill: storyforge_core::ContentId::new("ww.skill.missing").expect("valid ID"),
                    ability: storyforge_core::Ability::Intelligence,
                },
            ];
            assert!(
                validate_ruleset(&ruleset)
                    .iter()
                    .any(|diagnostic| diagnostic.code == "ruleset.missing-reference")
            );

            ruleset.catalog.options[0].effects.push(effect);
            assert!(
                validate_ruleset(&ruleset).iter().any(|diagnostic| {
                    diagnostic.code == "ruleset.invalid-passive-feature-effect"
                })
            );
        }
    }

    #[test]
    fn true_alchemist_declares_slow_aging_in_both_packs() {
        let roots = [
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../rulesets/wands-wizards"),
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo/ruleset"),
        ];
        for root in roots {
            let mut ruleset = load_ruleset(&root).unwrap();
            let feature = ruleset
                .catalog
                .features
                .iter()
                .find(|feature| {
                    feature.id.as_str() == "ww.feature.school.transfiguration.true-alchemist"
                })
                .unwrap();
            assert_eq!(
                feature.effects,
                vec![storyforge_core::AtomicEffect::AgeAtOneTenthRate]
            );
            ruleset.catalog.options[0]
                .effects
                .push(storyforge_core::AtomicEffect::AgeAtOneTenthRate);
            assert!(
                validate_ruleset(&ruleset)
                    .iter()
                    .any(|diagnostic| diagnostic.code == "ruleset.invalid-age-rate")
            );
        }
    }

    #[test]
    fn vampirism_declares_persuasion_and_darkvision_in_both_packs() {
        let roots = [
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../rulesets/wands-wizards"),
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo/ruleset"),
        ];
        for root in roots {
            let mut ruleset = load_ruleset(&root).expect("W&W pack should load");
            let feature = ruleset
                .catalog
                .features
                .iter_mut()
                .find(|feature| feature.id.as_str() == "ww.feature.feat.vampirism")
                .expect("Vampirism should be available");
            assert_eq!(
                feature.effects,
                vec![
                    storyforge_core::AtomicEffect::GrantProficiency {
                        domain: storyforge_core::ProficiencyDomain::Skill,
                        id: ContentId::new("ww.skill.persuasion").unwrap(),
                    },
                    storyforge_core::AtomicEffect::Darkvision { range_feet: 120 },
                    storyforge_core::AtomicEffect::ReplaceRestProvisions {
                        tag: ContentId::new("core.inventory-tag.blood").unwrap(),
                    },
                    storyforge_core::AtomicEffect::DisadvantageInDirectSunlight,
                    storyforge_core::AtomicEffect::DamageAtTurnStartInDirectSunlight { amount: 1 },
                    storyforge_core::AtomicEffect::RequireResidenceInvitation,
                    storyforge_core::AtomicEffect::SubstanceAversion {
                        substance: ContentId::new("ww.item.garlic").unwrap(),
                    },
                    storyforge_core::AtomicEffect::FreezeAge,
                ]
            );
            feature
                .effects
                .push(storyforge_core::AtomicEffect::Darkvision { range_feet: 0 });
            feature.effects.push(
                storyforge_core::AtomicEffect::DamageAtTurnStartInDirectSunlight { amount: 0 },
            );
            feature
                .effects
                .push(storyforge_core::AtomicEffect::SubstanceAversion {
                    substance: ContentId::new("test.item.missing").unwrap(),
                });
            assert!(
                validate_ruleset(&ruleset)
                    .iter()
                    .any(|diagnostic| diagnostic.code == "ruleset.invalid-darkvision")
            );
            assert!(
                validate_ruleset(&ruleset)
                    .iter()
                    .any(|diagnostic| diagnostic.code == "ruleset.invalid-sunlight-damage")
            );
            assert!(
                validate_ruleset(&ruleset)
                    .iter()
                    .any(|diagnostic| { diagnostic.code == "ruleset.invalid-substance-aversion" })
            );
        }
    }

    #[test]
    fn monster_hunting_declares_tagged_tracking_and_recall_advantage_in_both_packs() {
        let roots = [
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../rulesets/wands-wizards"),
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo/ruleset"),
        ];
        for root in roots {
            let mut ruleset = load_ruleset(&root).expect("W&W pack should load");
            let feature_index = ruleset
                .catalog
                .features
                .iter()
                .position(|feature| {
                    feature.id.as_str() == "ww.feature.school.magizoology.monster-hunting"
                })
                .expect("both W&W packs should define Monster Hunting");
            assert_eq!(
                ruleset.catalog.features[feature_index].effects,
                [
                    storyforge_core::AtomicEffect::StudyCreatureTracks,
                    storyforge_core::AtomicEffect::SenseHuntedCreature { range_feet: 30 },
                    storyforge_core::AtomicEffect::GrantAbilityCheckAdvantage {
                        ability: storyforge_core::Ability::Wisdom,
                        tags: vec![storyforge_core::AbilityCheckTag::TrackHuntedCreature],
                    },
                    storyforge_core::AtomicEffect::GrantAbilityCheckAdvantage {
                        ability: storyforge_core::Ability::Intelligence,
                        tags: vec![storyforge_core::AbilityCheckTag::RecallHuntedCreature],
                    },
                ]
            );

            ruleset.catalog.options[0].effects.push(
                storyforge_core::AtomicEffect::GrantAbilityCheckAdvantage {
                    ability: storyforge_core::Ability::Wisdom,
                    tags: vec![storyforge_core::AbilityCheckTag::TrackHuntedCreature],
                },
            );
            assert!(
                validate_ruleset(&ruleset).iter().any(|diagnostic| {
                    diagnostic.code == "ruleset.invalid-passive-feature-effect"
                })
            );
        }
    }

    #[test]
    fn dark_traces_uses_tagged_skill_advantage_for_all_listed_skills() {
        let roots = [
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../rulesets/wands-wizards"),
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo/ruleset"),
        ];
        for root in roots {
            let mut ruleset = load_ruleset(&root).expect("W&W pack should load");
            let feature_index = ruleset
                .catalog
                .features
                .iter()
                .position(|feature| feature.id.as_str() == "ww.feature.school.jinxes.dark-traces")
                .expect("both W&W packs should define Dark Traces");
            let effect = storyforge_core::AtomicEffect::GrantSkillCheckAdvantage {
                ability: None,
                skills: vec![
                    storyforge_core::ContentId::new("ww.skill.investigation")
                        .expect("valid skill ID"),
                    storyforge_core::ContentId::new("ww.skill.insight").expect("valid skill ID"),
                    storyforge_core::ContentId::new("ww.skill.perception").expect("valid skill ID"),
                ],
                tags: vec![
                    storyforge_core::AbilityCheckTag::DetectDarkMagic,
                    storyforge_core::AbilityCheckTag::DetectDarkWizard,
                ],
            };
            assert_eq!(
                ruleset.catalog.features[feature_index].effects.as_slice(),
                std::slice::from_ref(&effect)
            );

            ruleset.catalog.features[feature_index].effects =
                vec![storyforge_core::AtomicEffect::GrantSkillCheckAdvantage {
                    ability: None,
                    skills: vec![
                        storyforge_core::ContentId::new("ww.skill.missing").expect("valid ID"),
                    ],
                    tags: Vec::new(),
                }];
            let diagnostics = validate_ruleset(&ruleset);
            assert!(
                diagnostics
                    .iter()
                    .any(|diagnostic| diagnostic.code == "ruleset.missing-reference")
            );
            assert!(diagnostics.iter().any(|diagnostic| {
                diagnostic.code == "ruleset.empty-skill-check-advantage-tags"
            }));

            ruleset.catalog.options[0].effects.push(effect);
            assert!(
                validate_ruleset(&ruleset).iter().any(|diagnostic| {
                    diagnostic.code == "ruleset.invalid-passive-feature-effect"
                })
            );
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
            assert!(spell.ritual);
            assert!(
                spell
                    .description
                    .contains("Flat-surface collapse is not modeled")
            );
            assert!(
                spell
                    .description
                    .contains("success deals half damage and avoids Prone")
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
            assert!(matches!(
                on_success.as_slice(),
                [SpellEffect::Damage { dice, damage_type, .. }]
                    if dice == &[DiceGroup { count: 5, sides: 8 }]
                        && damage_type.as_str() == "ww.damage.bludgeoning"
            ));
            assert!(matches!(
                on_failure.as_slice(),
                [
                    SpellEffect::Damage { dice, damage_type, .. },
                    SpellEffect::ApplyCondition { condition, rounds: 1, .. },
                ]
                    if dice == &[DiceGroup { count: 5, sides: 8 }]
                        && damage_type.as_str() == "ww.damage.bludgeoning"
                        && condition.as_str() == "ww.condition.petrificus-prone"
            ));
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
        let Some(SpellEffect::SavingThrow { ability, .. }) = spell.effects.first_mut() else {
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
                save_timing: storyforge_core::ConditionSaveTiming::EndOfTurn,
                damage_at_target_turn_end: None,
                target_duration_overrides: Vec::new(),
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
    fn validation_rejects_a_spell_condition_tag_without_a_matching_condition() {
        let mut ruleset = load_ruleset(&ruleset_path("wands-wizards")).unwrap();
        for condition in &mut ruleset.catalog.conditions {
            condition
                .tags
                .retain(|tag| *tag != storyforge_core::ConditionTag::DefensiveMagic);
        }

        let diagnostics = validate_ruleset(&ruleset);

        assert!(diagnostics.iter().any(|diagnostic| {
            diagnostic.code == "ruleset.missing-spell-condition-tag"
                && diagnostic.message.contains("ww.spell.omnifracto")
        }));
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

    use storyforge_core::{
        AtomicEffect, ContentId, MetamagicPointCost, MetamagicTransformation, RuleFormula,
        RulePredicate, SpellTargets,
    };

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
                } else if id == "ww.metamagic.heightened-spell" {
                    assert_eq!(
                        rules.transformations,
                        [MetamagicTransformation::DisadvantageOnFirstSavingThrow]
                    );
                } else if id == "ww.metamagic.quickened-spell" {
                    assert_eq!(
                        rules.transformations,
                        [MetamagicTransformation::QuickenedSpell]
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

    #[test]
    fn missing_feature_granted_metamagic_options_fail_validation() {
        let root =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo/ruleset");
        let mut ruleset = load_ruleset(&root).expect("Academy ruleset should load");
        let feature = ruleset
            .catalog
            .features
            .iter_mut()
            .find(|feature| feature.id.as_str() == "ww.feature.school.charms.lightning-fast-wand")
            .expect("Lightning-Fast Wand should exist");
        feature.effects[0] = storyforge_core::AtomicEffect::GrantMetamagicOption(
            ContentId::new("ww.metamagic.missing").expect("test ID should be valid"),
        );

        assert!(validate_ruleset(&ruleset).iter().any(|diagnostic| {
            diagnostic.code == "ruleset.missing-reference"
                && diagnostic.message.contains("feature Metamagic option")
        }));
    }

    #[test]
    #[expect(
        clippy::too_many_lines,
        reason = "the cross-pack fixture checks each casting style and both dependent choices"
    )]
    fn survivalist_skill_choices_are_declared_in_both_wands_packs() {
        let roots = [
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../rulesets/wands-wizards"),
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo/ruleset"),
        ];
        let proficiency_category =
            ContentId::new("ww.category.survivalist_skill_proficiency").unwrap();
        let expertise_category = ContentId::new("ww.category.survivalist_skill_expertise").unwrap();
        let survivalist_feature =
            ContentId::new("ww.feature.school.magizoology.survivalist").unwrap();
        let expected_skills = ["ww.skill.herbology", "ww.skill.survival"];

        for root in roots {
            let ruleset = load_ruleset(&root).expect("W&W ruleset should load");
            let feature = ruleset
                .catalog
                .features
                .iter()
                .find(|feature| feature.id == survivalist_feature)
                .expect("Survivalist should be defined");
            assert!(feature.effects.contains(&AtomicEffect::RerollLowHitDice));
            assert!(
                feature
                    .effects
                    .contains(&AtomicEffect::ProtectRestingGroupWhileWatching)
            );
            assert!(
                feature
                    .effects
                    .contains(&AtomicEffect::IgnoreDifficultTerrainWhileTraveling)
            );
            for class in [
                "ww.casting.willpower",
                "ww.casting.technique",
                "ww.casting.intellect",
            ] {
                let profile = ruleset
                    .catalog
                    .magic_profiles
                    .iter()
                    .find(|profile| profile.class_id.as_str() == class)
                    .expect("each Casting Style should have a progression");
                let grants = &profile
                    .progression_at(10)
                    .expect("level 10 should be configured")
                    .feature_choices;
                assert_eq!(grants[1].category, proficiency_category);
                assert_eq!(grants[2].category, expertise_category);
                assert_eq!(
                    grants[1].required_when,
                    Some(RulePredicate::HasFeature(survivalist_feature.clone()))
                );
                assert_eq!(
                    grants[2].required_when,
                    Some(RulePredicate::HasFeature(survivalist_feature.clone()))
                );
            }

            let proficiency = ruleset
                .catalog
                .creation_categories
                .iter()
                .find(|category| category.id == proficiency_category)
                .expect("proficiency choice category should exist");
            let expertise = ruleset
                .catalog
                .creation_categories
                .iter()
                .find(|category| category.id == expertise_category)
                .expect("expertise choice category should exist");
            for (category, skills, expected_effect) in [
                (
                    proficiency_category.clone(),
                    expected_skills.as_slice(),
                    "proficiency",
                ),
                (
                    expertise_category.clone(),
                    expected_skills.as_slice(),
                    "expertise",
                ),
            ] {
                let definition = if expected_effect == "proficiency" {
                    proficiency
                } else {
                    expertise
                };
                let options = definition
                    .options
                    .iter()
                    .filter_map(|id| {
                        ruleset
                            .catalog
                            .options
                            .iter()
                            .find(|option| option.id == *id && option.category == category)
                    })
                    .collect::<Vec<_>>();
                assert_eq!(options.len(), 2);
                for (option, skill) in options.iter().zip(skills) {
                    assert!(
                        option
                            .prerequisites
                            .contains(&RulePredicate::HasFeature(survivalist_feature.clone()))
                    );
                    if expected_effect == "proficiency" {
                        assert!(option.effects.contains(&AtomicEffect::GrantProficiency {
                            domain: storyforge_core::ProficiencyDomain::Skill,
                            id: ContentId::new(*skill).unwrap(),
                        }));
                    } else {
                        assert!(option.prerequisites.contains(
                            &RulePredicate::HasSkillProficiency(ContentId::new(*skill).unwrap(),)
                        ));
                        assert!(option.effects.contains(&AtomicEffect::AddModifier {
                            target: ContentId::new(*skill).unwrap(),
                            value: RuleFormula::ProficiencyBonus,
                        }));
                    }
                }
            }
        }
    }

    #[test]
    fn short_rest_slot_recovery_requires_a_valid_single_use_resource() {
        let root_2014 =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../rulesets/dnd-5e-2014-srd");
        let ruleset_2014 = load_ruleset(&root_2014).expect("2014 ruleset should load");
        let profile_2014 = ruleset_2014
            .catalog
            .magic_profiles
            .iter()
            .find(|profile| profile.class_id.as_str() == "srd2014.class.wizard")
            .unwrap();
        let recovery_2014 = profile_2014.short_rest_slot_recovery.as_ref().unwrap();
        assert!(ruleset_2014.catalog.resources.iter().any(|resource| {
            resource.id == recovery_2014.resource && resource.recovery.as_deref() == Some("daily")
        }));
        let mut diagnostics_2014 = Vec::new();
        super::validate_short_rest_slot_recovery(
            profile_2014,
            &ruleset_2014.catalog,
            20,
            &mut diagnostics_2014,
        );
        assert!(diagnostics_2014.is_empty());
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../rulesets/dnd-5e-2024-srd");
        let ruleset = load_ruleset(&root).expect("2024 ruleset should load");
        let profile = ruleset
            .catalog
            .magic_profiles
            .iter()
            .find(|profile| profile.class_id.as_str() == "srd2024.class.wizard")
            .unwrap();
        let mut diagnostics = Vec::new();
        super::validate_short_rest_slot_recovery(profile, &ruleset.catalog, 20, &mut diagnostics);
        assert!(diagnostics.is_empty());
        let recovery = profile.short_rest_slot_recovery.as_ref().unwrap();
        assert!(ruleset.catalog.features.iter().any(|feature| {
            feature.effects.iter().any(|effect| {
                matches!(effect,
                AtomicEffect::GrantResource { resource, .. } if resource == &recovery.resource)
            })
        }));

        let mut invalid = profile.clone();
        for case in 0..5 {
            let recovery = invalid.short_rest_slot_recovery.as_mut().unwrap();
            match case {
                0 => recovery.resource = ContentId::new("test.resource.missing").unwrap(),
                1 => recovery.minimum_class_level = 0,
                2 => recovery.maximum_slot_level = 10,
                3 => recovery.budget = storyforge_core::SlotRecoveryBudget::Fixed(0),
                _ => recovery.minimum_class_level = 21,
            }
            let mut errors = Vec::new();
            super::validate_short_rest_slot_recovery(&invalid, &ruleset.catalog, 20, &mut errors);
            assert_eq!(errors.len(), 1);
            assert_eq!(errors[0].code, "ruleset.invalid-short-rest-slot-recovery");
            invalid = profile.clone();
        }
        let mut catalog = ruleset.catalog.clone();
        catalog
            .resources
            .iter_mut()
            .find(|resource| resource.id == recovery.resource)
            .unwrap()
            .recovery = Some("short-rest".to_owned());
        super::validate_short_rest_slot_recovery(profile, &catalog, 20, &mut diagnostics);
        assert_eq!(diagnostics.len(), 1);
    }

    #[test]
    fn short_rest_spell_exchange_requires_a_prepared_class_and_valid_level() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../rulesets/dnd-5e-2024-srd");
        let ruleset = load_ruleset(&root).unwrap();
        let index = ruleset
            .catalog
            .magic_profiles
            .iter()
            .position(|profile| profile.class_id.as_str() == "srd2024.class.wizard")
            .unwrap();
        assert_eq!(
            ruleset.catalog.magic_profiles[index].short_rest_prepared_exchange_minimum_level,
            Some(5)
        );
        for level in [0, 21] {
            let mut invalid = load_ruleset(&root).unwrap();
            invalid.catalog.magic_profiles[index].short_rest_prepared_exchange_minimum_level =
                Some(level);
            assert!(
                super::validate_ruleset(&invalid).iter().any(
                    |diagnostic| diagnostic.code == "ruleset.invalid-short-rest-spell-exchange"
                )
            );
        }
        let mut invalid = load_ruleset(&root).unwrap();
        invalid.catalog.magic_profiles[index].preparation =
            storyforge_core::SpellPreparation::KnownSpells;
        assert!(
            super::validate_ruleset(&invalid)
                .iter()
                .any(|diagnostic| diagnostic.code == "ruleset.invalid-short-rest-spell-exchange")
        );
        let mut invalid = ruleset;
        invalid.catalog.magic_profiles[index]
            .class_progression
            .retain(|row| row.class_level != 5);
        assert!(
            super::validate_ruleset(&invalid)
                .iter()
                .any(|diagnostic| diagnostic.code == "ruleset.invalid-short-rest-spell-exchange")
        );
    }

    #[test]
    fn caretaker_targets_beasts_only_for_known_healing_spells_in_both_packs() {
        let roots = [
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../rulesets/wands-wizards"),
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo/ruleset"),
        ];
        let caretaker = ContentId::new("ww.feature.school.magizoology.caretaker").unwrap();

        for root in roots {
            let ruleset = load_ruleset(&root).expect("W&W ruleset should load");
            let feature = ruleset
                .catalog
                .features
                .iter()
                .find(|feature| feature.id == caretaker)
                .expect("Caretaker feature should exist");
            assert!(
                feature
                    .effects
                    .contains(&AtomicEffect::AllowHealingSpellsOnBeasts)
            );

            let spell = ruleset
                .catalog
                .spells
                .iter()
                .find(|spell| spell.id.as_str() == "ww.spell.rennervate")
                .expect("Rennervate should exist");
            assert_eq!(spell.school, "Healing");
            assert_eq!(
                spell.casting.targets,
                SpellTargets::VisibleBeingWithin { feet: 10 }
            );
        }
    }
}
