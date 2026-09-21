use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::{
    AbilityAdjustmentGrant, AtomicEffect, CharacterError, CharacterOptionDefinition,
    ClassDefinition, ContentId, PlayerCharacter, ProficiencyDomain, RuleFormula, RulePredicate,
    RuleValue, RulesetCapabilities, RulesetCatalog,
};

/// The source of a generic character aggregate.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CharacterOrigin {
    /// Created through a ruleset-driven creation flow.
    Created,
    /// Migrated from the pre-ruleset character aggregate.
    MigratedLegacy,
}

/// Identity fields shared by every ruleset.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CharacterIdentity {
    /// Character name.
    pub name: String,
    /// Character pronouns.
    pub pronouns: String,
}

/// One class and the number of levels held in it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClassLevel {
    /// Stable class identifier.
    pub class_id: ContentId,
    /// Levels held in this class.
    pub level: u8,
    /// Hit die sides for this class.
    pub hit_die: u16,
}

/// Current and maximum values for a named character resource.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct CharacterResource {
    /// Current available value.
    pub current: i32,
    /// Maximum available value.
    pub maximum: i32,
}

/// Ruleset-neutral spellcasting source state.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct CharacterSpellcasting {
    /// Ability used by spell attack and save formulas.
    pub casting_ability: Option<ContentId>,
    /// Spells known by the character.
    pub known_spells: Vec<ContentId>,
    /// Spells prepared for the current rest period.
    pub prepared_spells: Vec<ContentId>,
    /// Spell slots keyed by spell level.
    pub slots: BTreeMap<u8, CharacterResource>,
}

/// Ruleset-aware character source state.
///
/// This aggregate stores source selections and grants. Derived values remain
/// rebuildable by the later effect/derivation milestone instead of becoming a
/// second mutable source of truth.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CharacterAggregate {
    /// Ruleset that defines the character's vocabulary and mechanics.
    pub ruleset_id: ContentId,
    /// Ruleset content fingerprint used for compatibility checks.
    pub ruleset_fingerprint: String,
    /// Whether this aggregate was created or migrated.
    pub origin: CharacterOrigin,
    /// Name and pronouns.
    pub identity: CharacterIdentity,
    /// Total experience points.
    pub experience: u32,
    /// Ability scores by ruleset-defined ID.
    pub abilities: BTreeMap<ContentId, i16>,
    /// Ruleset-defined selections grouped by category ID.
    pub selections: BTreeMap<ContentId, Vec<ContentId>>,
    /// Class levels, in stable selection order.
    pub classes: Vec<ClassLevel>,
    /// Proficiencies grouped by domain.
    pub proficiencies: BTreeMap<ProficiencyDomain, BTreeSet<ContentId>>,
    /// Granted atomic feature IDs.
    pub features: BTreeSet<ContentId>,
    /// Current resource values.
    pub resources: BTreeMap<ContentId, CharacterResource>,
    /// Inventory references owned by the character.
    #[serde(default)]
    pub inventory: Vec<ContentId>,
    /// Ruleset-neutral spellcasting state.
    #[serde(default)]
    pub spellcasting: CharacterSpellcasting,
    /// Formula modifiers applied by features to derived statistic IDs.
    #[serde(default)]
    pub modifiers: BTreeMap<ContentId, Vec<RuleFormula>>,
    /// Typed ruleset-specific values such as wand components or alignment.
    pub extensions: BTreeMap<String, RuleValue>,
    /// Source IDs explaining where selections and features came from.
    pub provenance: BTreeMap<String, Vec<ContentId>>,
}

impl CharacterAggregate {
    /// Creates an empty aggregate for a selected ruleset.
    #[must_use]
    pub fn new(ruleset_id: ContentId, ruleset_fingerprint: String) -> Self {
        Self {
            ruleset_id,
            ruleset_fingerprint,
            origin: CharacterOrigin::Created,
            identity: CharacterIdentity {
                name: String::new(),
                pronouns: String::new(),
            },
            experience: 0,
            abilities: BTreeMap::new(),
            selections: BTreeMap::new(),
            classes: Vec::new(),
            proficiencies: BTreeMap::new(),
            features: BTreeSet::new(),
            resources: BTreeMap::new(),
            inventory: Vec::new(),
            spellcasting: CharacterSpellcasting::default(),
            modifiers: BTreeMap::new(),
            extensions: BTreeMap::new(),
            provenance: BTreeMap::new(),
        }
    }

    /// Builds a generic character directly from configured category selections.
    ///
    /// This is the data-driven creation boundary used by ruleset adapters. It
    /// validates category counts and option ownership before applying options,
    /// so callers never receive a partially constructed aggregate.
    ///
    /// # Errors
    ///
    /// Returns a [`CharacterError`] for invalid selection counts, unknown
    /// options, unmet prerequisites, or invalid class progression.
    pub fn from_configured_selections(
        ruleset_id: ContentId,
        ruleset_fingerprint: String,
        identity: CharacterIdentity,
        abilities: BTreeMap<ContentId, i16>,
        selections: BTreeMap<ContentId, Vec<ContentId>>,
        catalog: &RulesetCatalog,
        capabilities: &RulesetCapabilities,
    ) -> Result<Self, CharacterError> {
        Self::from_configured_selections_with_ability_adjustments(
            ruleset_id,
            ruleset_fingerprint,
            identity,
            abilities,
            selections,
            &BTreeMap::new(),
            catalog,
            capabilities,
        )
    }

    /// Builds a generic character and applies pack-granted ability choices.
    ///
    /// The separate method keeps callers that do not expose a creation UI
    /// compatible while allowing configured creation to resolve flexible
    /// House, species, background, and feature bonuses.
    ///
    /// # Errors
    ///
    /// Returns a [`CharacterError`] when a grant is incomplete or targets an
    /// ability that the active ruleset does not define.
    #[expect(
        clippy::too_many_arguments,
        reason = "The constructor mirrors the serialized aggregate inputs and ruleset context."
    )]
    pub fn from_configured_selections_with_ability_adjustments(
        ruleset_id: ContentId,
        ruleset_fingerprint: String,
        identity: CharacterIdentity,
        abilities: BTreeMap<ContentId, i16>,
        selections: BTreeMap<ContentId, Vec<ContentId>>,
        ability_adjustments: &BTreeMap<ContentId, Vec<ContentId>>,
        catalog: &RulesetCatalog,
        capabilities: &RulesetCapabilities,
    ) -> Result<Self, CharacterError> {
        let mut aggregate = Self::new(ruleset_id, ruleset_fingerprint);
        aggregate.identity = identity;
        aggregate.abilities = abilities;
        aggregate.selections = selections;
        for category_id in aggregate.selections.keys() {
            if !catalog
                .creation_categories
                .iter()
                .any(|category| &category.id == category_id)
            {
                return Err(CharacterError::MissingRuleReference(category_id.clone()));
            }
        }
        for category in &catalog.creation_categories {
            let selected = aggregate
                .selections
                .get(&category.id)
                .cloned()
                .unwrap_or_default();
            let actual = selected.len();
            if actual < usize::from(category.minimum) || actual > usize::from(category.maximum) {
                return Err(CharacterError::InvalidChoiceCount {
                    category: category.id.clone(),
                    actual,
                    minimum: category.minimum,
                    maximum: category.maximum,
                });
            }
            for option_id in &selected {
                let option = catalog
                    .options
                    .iter()
                    .find(|candidate| &candidate.id == option_id)
                    .ok_or_else(|| CharacterError::UnknownOption(option_id.clone()))?;
                if option.category != category.id {
                    return Err(CharacterError::OptionCategory {
                        category: category.id.clone(),
                        option: option_id.clone(),
                    });
                }
                apply_option(&mut aggregate, option, catalog)?;
                if let Some(class) = catalog.classes.iter().find(|class| &class.id == option_id) {
                    aggregate.add_class_level(class, capabilities)?;
                }
            }
        }
        apply_ability_adjustments(&mut aggregate, ability_adjustments, catalog)?;
        Ok(aggregate)
    }

    /// Returns the sum of levels held across all classes.
    #[must_use]
    pub fn total_level(&self) -> u8 {
        u8::try_from(
            self.classes
                .iter()
                .map(|class| u16::from(class.level))
                .sum::<u16>()
                .min(u16::from(u8::MAX)),
        )
        .unwrap_or(u8::MAX)
    }

    /// Returns whether a source choice is present in any selection category.
    #[must_use]
    pub fn has_option(&self, option: &ContentId) -> bool {
        self.selections
            .values()
            .any(|options| options.iter().any(|candidate| candidate == option))
    }

    /// Returns whether an atomic feature has already been granted.
    #[must_use]
    pub fn has_feature(&self, feature: &ContentId) -> bool {
        self.features.contains(feature)
    }

    /// Evaluates a class or feature prerequisite against source state.
    #[must_use]
    pub fn satisfies(&self, predicate: &RulePredicate) -> bool {
        match predicate {
            RulePredicate::HasOption(option) => self.has_option(option),
            RulePredicate::HasFeature(feature) => self.has_feature(feature),
            RulePredicate::MinimumAbility { ability, score } => self
                .abilities
                .get(ability)
                .is_some_and(|value| *value >= *score),
            RulePredicate::MinimumLevel(level) => self.total_level() >= *level,
            RulePredicate::All(predicates) => predicates.iter().all(|item| self.satisfies(item)),
            RulePredicate::Any(predicates) => predicates.iter().any(|item| self.satisfies(item)),
            RulePredicate::Not(predicate) => !self.satisfies(predicate),
        }
    }

    /// Adds one level after checking ruleset multiclass and prerequisites.
    ///
    /// # Errors
    ///
    /// Returns a character error when the level cap, multiclass capability, or
    /// class prerequisites reject the requested level.
    pub fn add_class_level(
        &mut self,
        class: &ClassDefinition,
        capabilities: &RulesetCapabilities,
    ) -> Result<(), CharacterError> {
        if self.total_level() >= capabilities.maximum_level {
            return Err(CharacterError::MaximumLevel);
        }
        if let Some(existing) = self
            .classes
            .iter_mut()
            .find(|entry| entry.class_id == class.id)
        {
            existing.level = existing.level.saturating_add(1);
            return Ok(());
        }
        let prerequisites = if self.classes.is_empty() {
            &class.prerequisites
        } else {
            if !capabilities.multiclass {
                return Err(CharacterError::MulticlassNotAllowed);
            }
            &class.multiclass_prerequisites
        };
        if !prerequisites
            .iter()
            .all(|predicate| self.satisfies(predicate))
        {
            return Err(CharacterError::ClassPrerequisites(class.id.clone()));
        }
        self.classes.push(ClassLevel {
            class_id: class.id.clone(),
            level: 1,
            hit_die: class.hit_die,
        });
        Ok(())
    }

    /// Converts a pre-ruleset character without discarding any existing choice.
    ///
    /// Legacy values are placed under stable `legacy.*` categories and source
    /// keys so the later ruleset-specific migration can refine them explicitly.
    /// No old field is inferred into a new mechanical feature here.
    ///
    /// # Errors
    ///
    /// Returns [`CharacterError::InvalidContentId`] only if an internal
    /// migration identifier fails the content ID contract.
    #[expect(
        clippy::too_many_lines,
        reason = "legacy migration keeps every source field explicit and auditable"
    )]
    pub fn from_legacy(
        character: &PlayerCharacter,
        ruleset_id: ContentId,
        ruleset_fingerprint: String,
    ) -> Result<Self, CharacterError> {
        let mut aggregate = Self::new(ruleset_id, ruleset_fingerprint);
        aggregate.origin = CharacterOrigin::MigratedLegacy;
        aggregate.identity = CharacterIdentity {
            name: character.name.clone(),
            pronouns: character.pronouns.clone(),
        };
        aggregate.experience = character.experience;
        for (id, score) in [
            ("core.ability.strength", character.abilities.strength),
            ("core.ability.dexterity", character.abilities.dexterity),
            (
                "core.ability.constitution",
                character.abilities.constitution,
            ),
            (
                "core.ability.intelligence",
                character.abilities.intelligence,
            ),
            ("core.ability.wisdom", character.abilities.wisdom),
            ("core.ability.charisma", character.abilities.charisma),
        ] {
            aggregate
                .abilities
                .insert(content_id(id)?, i16::from(score));
        }
        aggregate.insert_legacy_choice("background", vec![character.background.clone()])?;
        aggregate.insert_legacy_choice("study_interest", vec![character.study_interest.clone()])?;
        aggregate.insert_legacy_choice("affiliation", vec![character.affiliation.clone()])?;
        aggregate.insert_legacy_choice(
            "equipment_package",
            vec![character.equipment_package.clone()],
        )?;
        aggregate.insert_legacy_choice("wand", vec![character.wand.clone()])?;
        aggregate.insert_legacy_choice("companion", vec![character.companion.clone()])?;
        aggregate.insert_legacy_choice("traits", character.traits.clone())?;
        aggregate.insert_legacy_choice(
            "casting_style",
            vec![content_id(match character.casting_style {
                crate::CastingStyle::Willpower => "legacy.casting_style.willpower",
                crate::CastingStyle::Technique => "legacy.casting_style.technique",
                crate::CastingStyle::Intellect => "legacy.casting_style.intellect",
            })?],
        )?;
        aggregate.classes.push(ClassLevel {
            class_id: content_id(match character.casting_style {
                crate::CastingStyle::Willpower => "legacy.class.willpower",
                crate::CastingStyle::Technique => "legacy.class.technique",
                crate::CastingStyle::Intellect => "legacy.class.intellect",
            })?,
            level: character.level,
            hit_die: match character.casting_style {
                crate::CastingStyle::Willpower => 10,
                crate::CastingStyle::Technique => 6,
                crate::CastingStyle::Intellect => 8,
            },
        });
        aggregate.proficiencies.insert(
            ProficiencyDomain::Skill,
            character.skill_proficiencies.iter().cloned().collect(),
        );
        aggregate.resources.insert(
            content_id("legacy.resource.hit_points")?,
            CharacterResource {
                current: character.hp,
                maximum: character.hp,
            },
        );
        aggregate
            .inventory
            .push(character.equipment_package.clone());
        aggregate.spellcasting = CharacterSpellcasting {
            casting_ability: Some(content_id(match character.spellcasting.casting_ability {
                crate::Ability::Strength => "core.ability.strength",
                crate::Ability::Dexterity => "core.ability.dexterity",
                crate::Ability::Constitution => "core.ability.constitution",
                crate::Ability::Intelligence => "core.ability.intelligence",
                crate::Ability::Wisdom => "core.ability.wisdom",
                crate::Ability::Charisma => "core.ability.charisma",
            })?),
            known_spells: character.spellcasting.known_spells.clone(),
            prepared_spells: character.spellcasting.prepared_spells.clone(),
            slots: character
                .spellcasting
                .slots
                .iter()
                .enumerate()
                .filter(|(_, slot)| slot.maximum > 0)
                .map(|(level, slot)| {
                    (
                        u8::try_from(level + 1).unwrap_or(u8::MAX),
                        CharacterResource {
                            current: i32::from(slot.remaining),
                            maximum: i32::from(slot.maximum),
                        },
                    )
                })
                .collect(),
        };
        aggregate.provenance.insert(
            "legacy.player_character".to_owned(),
            vec![content_id("legacy.migration")?],
        );
        Ok(aggregate)
    }

    /// Migrates legacy source choices and applies matching ruleset options when
    /// their stable IDs are present in the selected catalog.
    ///
    /// A campaign-specific legacy choice that has no matching pack option is
    /// retained under its `legacy.*` category by [`Self::from_legacy`]. This
    /// keeps migration lossless while allowing compatible packs to activate
    /// their declarative effects immediately.
    ///
    /// # Errors
    ///
    /// Returns the same migration or effect error as the underlying aggregate
    /// conversion.
    pub fn from_legacy_with_catalog(
        character: &PlayerCharacter,
        ruleset_id: ContentId,
        ruleset_fingerprint: String,
        catalog: &RulesetCatalog,
    ) -> Result<Self, CharacterError> {
        let mut aggregate = Self::from_legacy(character, ruleset_id, ruleset_fingerprint)?;
        let selected = aggregate
            .selections
            .values()
            .flat_map(|values| values.iter())
            .cloned()
            .collect::<BTreeSet<_>>();
        let legacy_option_ids = character
            .traits
            .iter()
            .cloned()
            .chain(
                [
                    &character.background,
                    &character.study_interest,
                    &character.affiliation,
                    &character.wand,
                    &character.companion,
                ]
                .into_iter()
                .cloned(),
            )
            .collect::<BTreeSet<_>>();
        for option in &catalog.options {
            if selected.contains(&option.id) || legacy_option_ids.contains(&option.id) {
                apply_option(&mut aggregate, option, catalog)?;
                if legacy_option_ids.contains(&option.id) {
                    aggregate
                        .selections
                        .entry(option.category.clone())
                        .or_default()
                        .push(option.id.clone());
                }
            }
        }
        let casting_title = match character.casting_style {
            crate::CastingStyle::Willpower => "Willpower",
            crate::CastingStyle::Technique => "Technique",
            crate::CastingStyle::Intellect => "Intellect",
        };
        for category in &catalog.creation_categories {
            if category.kind != crate::CharacterChoiceKind::Class {
                continue;
            }
            if let Some(option) = category.options.iter().find_map(|option_id| {
                catalog.options.iter().find(|option| {
                    &option.id == option_id && option.title.eq_ignore_ascii_case(casting_title)
                })
            }) {
                apply_option(&mut aggregate, option, catalog)?;
                if let Some(class) = catalog.classes.iter().find(|class| class.id == option.id)
                    && let Some(existing) = aggregate.classes.first_mut()
                {
                    existing.class_id = class.id.clone();
                    existing.hit_die = class.hit_die;
                }
            }
        }
        Ok(aggregate)
    }

    fn insert_legacy_choice(
        &mut self,
        field: &str,
        values: Vec<ContentId>,
    ) -> Result<(), CharacterError> {
        let category = content_id(format!("legacy.choice.{field}"))?;
        self.selections.insert(category, values);
        Ok(())
    }

    /// Grants an effect's source feature and records its provenance.
    pub fn record_effect(&mut self, source: &ContentId, effect: &AtomicEffect) {
        if let AtomicEffect::GrantFeature(feature) = effect {
            self.features.insert(feature.clone());
            self.provenance
                .entry(feature.as_str().to_owned())
                .or_default()
                .push(source.clone());
        }
    }
}

/// The rebuildable mechanical projection of a character aggregate.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DerivedCharacter {
    /// Named derived values from the active ruleset.
    pub values: BTreeMap<ContentId, i32>,
    /// Ability modifiers keyed by ability ID.
    pub ability_modifiers: BTreeMap<ContentId, i32>,
    /// Skill modifiers keyed by skill ID.
    pub skill_modifiers: BTreeMap<ContentId, i32>,
    /// Saving throw modifiers keyed by ability ID.
    pub saving_throw_modifiers: BTreeMap<ContentId, i32>,
    /// Current and maximum resource values after effect application.
    pub resources: BTreeMap<ContentId, CharacterResource>,
    /// Spell slots after applying source state and ruleset effects.
    pub spell_slots: BTreeMap<u8, CharacterResource>,
    /// Source IDs explaining derived values.
    pub provenance: BTreeMap<ContentId, Vec<ContentId>>,
}

/// Resolves every flexible ability-increase grant produced by selected pack
/// options and their features.
#[must_use]
pub fn ability_adjustment_grants(
    selections: &BTreeMap<ContentId, Vec<ContentId>>,
    catalog: &RulesetCatalog,
) -> Vec<AbilityAdjustmentGrant> {
    let mut grants = Vec::new();
    let mut visited_features = BTreeSet::new();
    for option_id in selections.values().flatten() {
        let Some(option) = catalog
            .options
            .iter()
            .find(|option| &option.id == option_id)
        else {
            continue;
        };
        collect_ability_adjustment_effects(
            option_id,
            &option.effects,
            catalog,
            &mut visited_features,
            &mut grants,
        );
        for feature in &option.features {
            collect_ability_adjustment_feature(
                option_id,
                feature,
                catalog,
                &mut visited_features,
                &mut grants,
            );
        }
    }
    grants
}

fn collect_ability_adjustment_feature(
    source: &ContentId,
    feature_id: &ContentId,
    catalog: &RulesetCatalog,
    visited_features: &mut BTreeSet<ContentId>,
    grants: &mut Vec<AbilityAdjustmentGrant>,
) {
    if !visited_features.insert(feature_id.clone()) {
        return;
    }
    let Some(feature) = catalog
        .features
        .iter()
        .find(|feature| &feature.id == feature_id)
    else {
        return;
    };
    collect_ability_adjustment_effects(source, &feature.effects, catalog, visited_features, grants);
}

fn collect_ability_adjustment_effects(
    source: &ContentId,
    effects: &[AtomicEffect],
    catalog: &RulesetCatalog,
    visited_features: &mut BTreeSet<ContentId>,
    grants: &mut Vec<AbilityAdjustmentGrant>,
) {
    for effect in effects {
        match effect {
            AtomicEffect::GrantAbilityChoice {
                amount,
                count,
                maximum,
            } => grants.push(AbilityAdjustmentGrant {
                source: source.clone(),
                amount: *amount,
                count: *count,
                maximum: *maximum,
            }),
            AtomicEffect::GrantFeature(feature) => collect_ability_adjustment_feature(
                source,
                feature,
                catalog,
                visited_features,
                grants,
            ),
            _ => {}
        }
    }
}

fn apply_ability_adjustments(
    aggregate: &mut CharacterAggregate,
    selections: &BTreeMap<ContentId, Vec<ContentId>>,
    catalog: &RulesetCatalog,
) -> Result<(), CharacterError> {
    let grants = ability_adjustment_grants(&aggregate.selections, catalog);
    let known_sources = grants
        .iter()
        .map(|grant| grant.source.clone())
        .collect::<BTreeSet<_>>();
    if let Some(source) = selections
        .keys()
        .find(|source| !known_sources.contains(*source))
    {
        return Err(CharacterError::MissingRuleReference(source.clone()));
    }
    for grant in grants {
        let selected = selections.get(&grant.source).cloned().unwrap_or_default();
        if selected.len() != usize::from(grant.count) {
            return Err(CharacterError::InvalidAbilityAdjustmentCount {
                grant_source: grant.source,
                actual: selected.len(),
                expected: grant.count,
            });
        }
        for ability_id in selected {
            let ability = catalog
                .abilities
                .iter()
                .find(|ability| ability.id == ability_id)
                .ok_or_else(|| CharacterError::UnknownAbilityAdjustment(ability_id.clone()))?;
            let score = aggregate.abilities.entry(ability_id.clone()).or_default();
            *score = score
                .checked_add(grant.amount)
                .ok_or(CharacterError::FormulaOverflow)?;
            let maximum = grant.maximum.unwrap_or(ability.maximum);
            *score = (*score).min(maximum);
            aggregate
                .provenance
                .entry(ability_id.as_str().to_owned())
                .or_default()
                .push(grant.source.clone());
        }
    }
    Ok(())
}

/// Applies one selectable option and all transitively granted features.
///
/// The operation is transactional: the aggregate is only changed after all
/// prerequisites, references, effects, and feature cycles have succeeded.
///
/// # Errors
///
/// Returns a [`CharacterError`] when content is missing, a prerequisite fails,
/// or a declarative feature graph contains a cycle.
pub fn apply_option(
    character: &mut CharacterAggregate,
    option: &CharacterOptionDefinition,
    catalog: &RulesetCatalog,
) -> Result<(), CharacterError> {
    if !option
        .prerequisites
        .iter()
        .all(|predicate| character.satisfies(predicate))
    {
        return Err(CharacterError::EffectPrerequisites(option.id.clone()));
    }

    let mut candidate = character.clone();
    let selected = candidate
        .selections
        .entry(option.category.clone())
        .or_default();
    if !selected.contains(&option.id) {
        selected.push(option.id.clone());
    }
    for (key, value) in &option.values {
        candidate
            .extensions
            .insert(format!("option.{}.{}", option.id, key), value.clone());
    }

    let mut active_features = Vec::new();
    apply_effects(
        &mut candidate,
        &option.id,
        &option.effects,
        catalog,
        &mut active_features,
    )?;
    for feature in &option.features {
        apply_feature(&mut candidate, feature, catalog, &mut active_features)?;
    }
    candidate
        .provenance
        .entry(option.id.as_str().to_owned())
        .or_default()
        .push(option.id.clone());
    *character = candidate;
    Ok(())
}

fn apply_feature(
    character: &mut CharacterAggregate,
    feature_id: &ContentId,
    catalog: &RulesetCatalog,
    active_features: &mut Vec<ContentId>,
) -> Result<(), CharacterError> {
    if active_features.contains(feature_id) {
        let start = active_features
            .iter()
            .position(|id| id == feature_id)
            .unwrap_or(0);
        let mut cycle = active_features[start..].to_vec();
        cycle.push(feature_id.clone());
        return Err(CharacterError::FeatureCycle(cycle));
    }
    let feature = catalog
        .features
        .iter()
        .find(|candidate| &candidate.id == feature_id)
        .ok_or_else(|| CharacterError::MissingRuleReference(feature_id.clone()))?;
    if !feature
        .prerequisites
        .iter()
        .all(|predicate| character.satisfies(predicate))
    {
        return Err(CharacterError::EffectPrerequisites(feature_id.clone()));
    }
    if character.features.contains(feature_id) {
        return Ok(());
    }
    active_features.push(feature_id.clone());
    apply_effects(
        character,
        feature_id,
        &feature.effects,
        catalog,
        active_features,
    )?;
    character.features.insert(feature_id.clone());
    character
        .provenance
        .entry(feature_id.as_str().to_owned())
        .or_default()
        .push(feature_id.clone());
    active_features.pop();
    Ok(())
}

fn apply_effects(
    character: &mut CharacterAggregate,
    source: &ContentId,
    effects: &[AtomicEffect],
    catalog: &RulesetCatalog,
    active_features: &mut Vec<ContentId>,
) -> Result<(), CharacterError> {
    for effect in effects {
        match effect {
            AtomicEffect::AdjustAbility {
                ability,
                amount,
                maximum,
            } => {
                let score = character.abilities.entry(ability.clone()).or_default();
                *score = score
                    .checked_add(*amount)
                    .ok_or(CharacterError::FormulaOverflow)?;
                if let Some(maximum) = maximum {
                    *score = (*score).min(*maximum);
                }
            }
            AtomicEffect::GrantProficiency { domain, id } => {
                character
                    .proficiencies
                    .entry(*domain)
                    .or_default()
                    .insert(id.clone());
            }
            AtomicEffect::GrantFeature(feature) => {
                apply_feature(character, feature, catalog, active_features)?;
            }
            AtomicEffect::GrantResource { resource, maximum } => {
                let value = evaluate_formula(maximum, character, catalog)?;
                character.resources.insert(
                    resource.clone(),
                    CharacterResource {
                        current: value,
                        maximum: value,
                    },
                );
            }
            AtomicEffect::GrantSpellSlots { level, maximum } => {
                let value = evaluate_formula(maximum, character, catalog)?;
                character.spellcasting.slots.insert(
                    *level,
                    CharacterResource {
                        current: value,
                        maximum: value,
                    },
                );
            }
            AtomicEffect::GrantAbilityChoice { .. } => {}
            AtomicEffect::SetHitDie { sides } => {
                character.extensions.insert(
                    "core.hit_die".to_owned(),
                    RuleValue::Integer(i32::from(*sides)),
                );
            }
            AtomicEffect::SetCastingAbility(ability) => {
                character.extensions.insert(
                    "core.casting_ability".to_owned(),
                    RuleValue::Id(ability.clone()),
                );
            }
            AtomicEffect::AddModifier { target, value } => {
                character
                    .modifiers
                    .entry(target.clone())
                    .or_default()
                    .push(value.clone());
                character
                    .provenance
                    .entry(format!("modifier.{target}"))
                    .or_default()
                    .push(source.clone());
            }
            AtomicEffect::GrantChoice {
                category,
                minimum,
                maximum,
            } => {
                character.extensions.insert(
                    format!("choice.{category}.count"),
                    RuleValue::List(vec![
                        RuleValue::Integer(i32::from(*minimum)),
                        RuleValue::Integer(i32::from(*maximum)),
                    ]),
                );
            }
            AtomicEffect::LearnSpell(spell) => {
                if !character.spellcasting.known_spells.contains(spell) {
                    character.spellcasting.known_spells.push(spell.clone());
                }
            }
        }
    }
    Ok(())
}

/// Evaluates every configured derived value and the standard shared values.
///
/// # Errors
///
/// Returns an error for missing references, numeric overflow, or recursive
/// derived formulas.
pub fn derive_character(
    character: &CharacterAggregate,
    catalog: &RulesetCatalog,
) -> Result<DerivedCharacter, CharacterError> {
    let mut derived = DerivedCharacter::default();
    let mut cache = BTreeMap::new();
    let mut active = Vec::new();
    let mut ids: BTreeSet<ContentId> = catalog
        .derived
        .iter()
        .map(|definition| definition.id.clone())
        .collect();
    ids.extend(common_derived_ids(character));
    for id in ids {
        let value = evaluate_named(&id, character, catalog, &mut cache, &mut active)?;
        derived.values.insert(id.clone(), value);
        let mut sources = character
            .provenance
            .get(&format!("modifier.{id}"))
            .cloned()
            .unwrap_or_default();
        if catalog.derived.iter().any(|definition| definition.id == id) {
            sources.push(id.clone());
        }
        derived.provenance.insert(id, sources);
    }

    for ability in &catalog.abilities {
        let value = ability_modifier_value(character, &ability.id);
        derived.ability_modifiers.insert(ability.id.clone(), value);
    }
    for skill in &catalog.skills {
        let mut value = *derived.ability_modifiers.get(&skill.ability).unwrap_or(&0);
        if character
            .proficiencies
            .get(&ProficiencyDomain::Skill)
            .is_some_and(|ids| ids.contains(&skill.id))
        {
            value += derived.values[&content_id("core.derived.proficiency_bonus")?];
        }
        value += evaluate_modifiers(&skill.id, character, catalog, &mut cache, &mut active)?;
        derived.skill_modifiers.insert(skill.id.clone(), value);
    }
    for ability in &catalog.abilities {
        let mut value = *derived.ability_modifiers.get(&ability.id).unwrap_or(&0);
        if character
            .proficiencies
            .get(&ProficiencyDomain::SavingThrow)
            .is_some_and(|ids| ids.contains(&ability.id))
        {
            value += derived.values[&content_id("core.derived.proficiency_bonus")?];
        }
        value += evaluate_modifiers(&ability.id, character, catalog, &mut cache, &mut active)?;
        derived
            .saving_throw_modifiers
            .insert(ability.id.clone(), value);
    }
    for resource in &catalog.resources {
        let maximum = evaluate_formula(&resource.maximum, character, catalog)?;
        let current = character
            .resources
            .get(&resource.id)
            .map_or(maximum, |value| value.current.min(maximum).max(0));
        derived
            .resources
            .insert(resource.id.clone(), CharacterResource { current, maximum });
    }
    for (resource_id, resource) in &character.resources {
        derived
            .resources
            .entry(resource_id.clone())
            .or_insert(*resource);
    }
    derived.spell_slots = character.spellcasting.slots.clone();
    Ok(derived)
}

fn evaluate_named(
    id: &ContentId,
    character: &CharacterAggregate,
    catalog: &RulesetCatalog,
    cache: &mut BTreeMap<ContentId, i32>,
    active: &mut Vec<ContentId>,
) -> Result<i32, CharacterError> {
    if let Some(value) = cache.get(id) {
        return Ok(*value);
    }
    if active.contains(id) {
        let start = active
            .iter()
            .position(|candidate| candidate == id)
            .unwrap_or(0);
        let mut cycle = active[start..].to_vec();
        cycle.push(id.clone());
        return Err(CharacterError::DerivedCycle(cycle));
    }
    active.push(id.clone());
    let formula = catalog
        .derived
        .iter()
        .find(|definition| &definition.id == id)
        .map(|definition| definition.formula.clone())
        .or_else(|| common_formula(id, character))
        .ok_or_else(|| CharacterError::MissingRuleReference(id.clone()))?;
    let mut value = evaluate_formula_inner(&formula, character, catalog, cache, active)?;
    value = value
        .checked_add(evaluate_modifiers(id, character, catalog, cache, active)?)
        .ok_or(CharacterError::FormulaOverflow)?;
    active.pop();
    cache.insert(id.clone(), value);
    Ok(value)
}

fn evaluate_formula(
    formula: &RuleFormula,
    character: &CharacterAggregate,
    catalog: &RulesetCatalog,
) -> Result<i32, CharacterError> {
    evaluate_formula_inner(
        formula,
        character,
        catalog,
        &mut BTreeMap::new(),
        &mut Vec::new(),
    )
}

fn evaluate_formula_inner(
    formula: &RuleFormula,
    character: &CharacterAggregate,
    catalog: &RulesetCatalog,
    cache: &mut BTreeMap<ContentId, i32>,
    active: &mut Vec<ContentId>,
) -> Result<i32, CharacterError> {
    match formula {
        RuleFormula::Constant(value) => Ok(*value),
        RuleFormula::AbilityModifier(ability) => Ok(ability_modifier_value(character, ability)),
        RuleFormula::ProficiencyBonus => {
            Ok(i32::from(crate::proficiency_bonus(character.total_level())))
        }
        RuleFormula::TotalLevel => Ok(i32::from(character.total_level())),
        RuleFormula::ClassLevel(class_id) => Ok(i32::from(
            character
                .classes
                .iter()
                .find(|class| &class.class_id == class_id)
                .map_or(0, |class| class.level),
        )),
        RuleFormula::Derived(id) => evaluate_named(id, character, catalog, cache, active),
        RuleFormula::Add(children) => children.iter().try_fold(0_i32, |total, child| {
            total
                .checked_add(evaluate_formula_inner(
                    child, character, catalog, cache, active,
                )?)
                .ok_or(CharacterError::FormulaOverflow)
        }),
        RuleFormula::Multiply(children) => children.iter().try_fold(1_i32, |total, child| {
            total
                .checked_mul(evaluate_formula_inner(
                    child, character, catalog, cache, active,
                )?)
                .ok_or(CharacterError::FormulaOverflow)
        }),
        RuleFormula::Minimum(left, right) => Ok(evaluate_formula_inner(
            left, character, catalog, cache, active,
        )?
        .min(evaluate_formula_inner(
            right, character, catalog, cache, active,
        )?)),
        RuleFormula::Maximum(left, right) => Ok(evaluate_formula_inner(
            left, character, catalog, cache, active,
        )?
        .max(evaluate_formula_inner(
            right, character, catalog, cache, active,
        )?)),
    }
}

fn evaluate_modifiers(
    target: &ContentId,
    character: &CharacterAggregate,
    catalog: &RulesetCatalog,
    cache: &mut BTreeMap<ContentId, i32>,
    active: &mut Vec<ContentId>,
) -> Result<i32, CharacterError> {
    let formulas = character
        .modifiers
        .get(target)
        .map_or(&[][..], Vec::as_slice);
    formulas.iter().try_fold(0_i32, |total, formula| {
        total
            .checked_add(evaluate_formula_inner(
                formula, character, catalog, cache, active,
            )?)
            .ok_or(CharacterError::FormulaOverflow)
    })
}

fn ability_modifier_value(character: &CharacterAggregate, ability: &ContentId) -> i32 {
    character
        .abilities
        .get(ability)
        .map_or(0, |score| i32::from(score.saturating_sub(10).div_euclid(2)))
}

fn common_derived_ids(character: &CharacterAggregate) -> Vec<ContentId> {
    [
        "core.derived.proficiency_bonus",
        "core.derived.armor_class",
        "core.derived.initiative",
        "core.derived.speed",
        "core.derived.max_hit_points",
        "core.derived.spell_attack_bonus",
        "core.derived.spell_save_dc",
    ]
    .into_iter()
    .filter_map(|value| content_id(value).ok())
    .filter(|id| common_formula(id, character).is_some())
    .collect()
}

fn common_formula(id: &ContentId, character: &CharacterAggregate) -> Option<RuleFormula> {
    let ability = |value: &str| content_id(value).ok().map(RuleFormula::AbilityModifier);
    match id.as_str() {
        "core.derived.proficiency_bonus" => Some(RuleFormula::ProficiencyBonus),
        "core.derived.armor_class" => ability("core.ability.dexterity")
            .map(|modifier| RuleFormula::Add(vec![RuleFormula::Constant(10), modifier])),
        "core.derived.initiative" => ability("core.ability.dexterity"),
        "core.derived.speed" => Some(RuleFormula::Constant(30)),
        "core.derived.max_hit_points" => {
            let hit_die = match character.extensions.get("core.hit_die") {
                Some(RuleValue::Integer(value)) => RuleFormula::Constant(*value),
                _ => RuleFormula::Constant(
                    character
                        .classes
                        .first()
                        .map_or(0, |class| i32::from(class.hit_die)),
                ),
            };
            ability("core.ability.constitution")
                .map(|modifier| RuleFormula::Add(vec![hit_die, modifier]))
        }
        "core.derived.spell_attack_bonus" => casting_ability_formula(character).map(|ability| {
            RuleFormula::Add(vec![
                RuleFormula::AbilityModifier(ability),
                RuleFormula::ProficiencyBonus,
            ])
        }),
        "core.derived.spell_save_dc" => casting_ability_formula(character).map(|ability| {
            RuleFormula::Add(vec![
                RuleFormula::Constant(8),
                RuleFormula::AbilityModifier(ability),
                RuleFormula::ProficiencyBonus,
            ])
        }),
        _ => None,
    }
}

fn casting_ability_formula(character: &CharacterAggregate) -> Option<ContentId> {
    match character.extensions.get("core.casting_ability") {
        Some(RuleValue::Id(id)) => Some(id.clone()),
        _ => character.spellcasting.casting_ability.clone(),
    }
}

fn content_id(value: impl Into<String>) -> Result<ContentId, CharacterError> {
    let value = value.into();
    ContentId::new(value.clone()).map_err(|_| CharacterError::InvalidContentId(value))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        AbilityDefinition, AbilityScores, CastingStyle, CharacterChoiceKind,
        CreationCategoryDefinition, DerivedDefinition, FeatureDefinition, SpellSlotState,
        SpellcastingState,
    };

    fn id(value: &str) -> ContentId {
        ContentId::new(value).expect("test ID should be valid")
    }

    fn legacy_character() -> PlayerCharacter {
        PlayerCharacter {
            name: "Ada Example".to_owned(),
            pronouns: "they/them".to_owned(),
            level: 1,
            experience: 0,
            abilities: AbilityScores {
                strength: 8,
                dexterity: 12,
                constitution: 10,
                intelligence: 15,
                wisdom: 13,
                charisma: 11,
            },
            background: id("legacy.background"),
            casting_style: CastingStyle::Intellect,
            study_interest: id("legacy.study"),
            affiliation: id("legacy.affiliation"),
            equipment_package: id("legacy.equipment"),
            wand: id("legacy.wand"),
            companion: id("legacy.companion"),
            traits: vec![id("legacy.trait.curious"), id("legacy.trait.steadfast")],
            skill_proficiencies: vec![id("ww.skill.herbology")],
            hp: 8,
            spellcasting: SpellcastingState {
                casting_ability: crate::Ability::Intelligence,
                known_cantrips: Vec::new(),
                known_spells: Vec::new(),
                prepared_spells: Vec::new(),
                slots: [SpellSlotState {
                    remaining: 0,
                    maximum: 0,
                }; 9],
            },
        }
    }

    #[test]
    fn legacy_migration_preserves_choices_and_source_provenance() {
        let aggregate = CharacterAggregate::from_legacy(
            &legacy_character(),
            id("storyforge.wands-wizards"),
            "fingerprint".to_owned(),
        )
        .expect("legacy character should migrate");

        assert_eq!(aggregate.origin, CharacterOrigin::MigratedLegacy);
        assert_eq!(aggregate.identity.name, "Ada Example");
        assert_eq!(aggregate.total_level(), 1);
        assert!(aggregate.has_option(&id("legacy.background")));
        assert!(
            aggregate
                .proficiencies
                .get(&ProficiencyDomain::Skill)
                .unwrap()
                .contains(&id("ww.skill.herbology"))
        );
        assert!(aggregate.provenance.contains_key("legacy.player_character"));
    }

    #[test]
    fn multiclass_capability_rejects_second_class_when_disabled() {
        let mut aggregate = CharacterAggregate::new(id("ruleset.test"), "fingerprint".to_owned());
        let first = ClassDefinition {
            id: id("class.first"),
            title: "First".to_owned(),
            hit_die: 8,
            prerequisites: Vec::new(),
            multiclass_prerequisites: Vec::new(),
        };
        let second = ClassDefinition {
            id: id("class.second"),
            title: "Second".to_owned(),
            hit_die: 6,
            prerequisites: Vec::new(),
            multiclass_prerequisites: Vec::new(),
        };
        let capabilities = RulesetCapabilities {
            multiclass: false,
            maximum_level: 20,
            maximum_spell_level: 9,
        };

        aggregate
            .add_class_level(&first, &capabilities)
            .expect("first class should be allowed");
        let error = aggregate
            .add_class_level(&second, &capabilities)
            .expect_err("second class should be rejected");

        assert_eq!(error, CharacterError::MulticlassNotAllowed);
    }

    #[test]
    fn multiclass_prerequisite_uses_ability_source_values() {
        let mut aggregate = CharacterAggregate::new(id("ruleset.test"), "fingerprint".to_owned());
        aggregate
            .abilities
            .insert(id("core.ability.intelligence"), 14);
        let class = ClassDefinition {
            id: id("class.scholar"),
            title: "Scholar".to_owned(),
            hit_die: 6,
            prerequisites: Vec::new(),
            multiclass_prerequisites: vec![RulePredicate::MinimumAbility {
                ability: id("core.ability.intelligence"),
                score: 15,
            }],
        };
        aggregate.classes.push(ClassLevel {
            class_id: id("class.first"),
            level: 1,
            hit_die: 8,
        });
        let capabilities = RulesetCapabilities {
            multiclass: true,
            maximum_level: 20,
            maximum_spell_level: 9,
        };

        let error = aggregate
            .add_class_level(&class, &capabilities)
            .expect_err("ability prerequisite should be enforced");

        assert_eq!(
            error,
            CharacterError::ClassPrerequisites(id("class.scholar"))
        );
    }

    #[test]
    fn effects_apply_source_changes_and_derive_provenance() {
        let mut aggregate = CharacterAggregate::new(id("ruleset.test"), "fingerprint".to_owned());
        aggregate.abilities.insert(id("core.ability.dexterity"), 14);
        aggregate
            .abilities
            .insert(id("core.ability.constitution"), 12);
        aggregate.classes.push(ClassLevel {
            class_id: id("class.apprentice"),
            level: 1,
            hit_die: 8,
        });
        let option = CharacterOptionDefinition {
            id: id("option.arcane"),
            category: id("category.class"),
            title: "Arcane".to_owned(),
            description: String::new(),
            details: Vec::new(),
            prerequisites: Vec::new(),
            effects: vec![
                AtomicEffect::SetCastingAbility(id("core.ability.dexterity")),
                AtomicEffect::GrantResource {
                    resource: id("resource.focus"),
                    maximum: RuleFormula::Add(vec![
                        RuleFormula::Constant(1),
                        RuleFormula::ProficiencyBonus,
                    ]),
                },
                AtomicEffect::AddModifier {
                    target: id("core.derived.armor_class"),
                    value: RuleFormula::Constant(2),
                },
            ],
            features: vec![id("feature.training")],
            values: BTreeMap::new(),
        };
        let catalog = RulesetCatalog {
            abilities: vec![
                AbilityDefinition {
                    id: id("core.ability.dexterity"),
                    title: "Dexterity".to_owned(),
                    abbreviation: "DEX".to_owned(),
                    minimum: 3,
                    maximum: 20,
                },
                AbilityDefinition {
                    id: id("core.ability.constitution"),
                    title: "Constitution".to_owned(),
                    abbreviation: "CON".to_owned(),
                    minimum: 3,
                    maximum: 20,
                },
            ],
            features: vec![FeatureDefinition {
                id: id("feature.training"),
                title: "Training".to_owned(),
                description: String::new(),
                prerequisites: Vec::new(),
                effects: vec![AtomicEffect::GrantProficiency {
                    domain: ProficiencyDomain::Skill,
                    id: id("skill.arcana"),
                }],
            }],
            ..RulesetCatalog::default()
        };

        apply_option(&mut aggregate, &option, &catalog).expect("option should apply");
        let derived = derive_character(&aggregate, &catalog).expect("derived values should build");

        assert_eq!(aggregate.resources[&id("resource.focus")].maximum, 3);
        assert_eq!(derived.values[&id("core.derived.armor_class")], 14);
        assert!(aggregate.has_feature(&id("feature.training")));
        assert_eq!(
            aggregate.provenance["modifier.core.derived.armor_class"],
            vec![id("option.arcane")]
        );
        assert_eq!(
            derived.provenance[&id("core.derived.armor_class")],
            vec![id("option.arcane")]
        );
    }

    #[test]
    fn derived_formula_cycles_are_rejected() {
        let aggregate = CharacterAggregate::new(id("ruleset.test"), "fingerprint".to_owned());
        let catalog = RulesetCatalog {
            derived: vec![
                DerivedDefinition {
                    id: id("derived.first"),
                    title: "First".to_owned(),
                    formula: RuleFormula::Derived(id("derived.second")),
                },
                DerivedDefinition {
                    id: id("derived.second"),
                    title: "Second".to_owned(),
                    formula: RuleFormula::Derived(id("derived.first")),
                },
            ],
            ..RulesetCatalog::default()
        };

        let error = derive_character(&aggregate, &catalog).expect_err("cycle should be rejected");
        assert!(matches!(error, CharacterError::DerivedCycle(_)));
    }

    #[test]
    fn configured_creation_builds_a_class_from_pack_categories() {
        let category_id = id("category.class");
        let class_id = id("class.scholar");
        let catalog = RulesetCatalog {
            creation_categories: vec![CreationCategoryDefinition {
                id: category_id.clone(),
                title: "Class".to_owned(),
                kind: CharacterChoiceKind::Class,
                minimum: 1,
                maximum: 1,
                options: vec![class_id.clone()],
            }],
            options: vec![CharacterOptionDefinition {
                id: class_id.clone(),
                category: category_id.clone(),
                title: "Scholar".to_owned(),
                description: String::new(),
                details: Vec::new(),
                prerequisites: Vec::new(),
                effects: Vec::new(),
                features: Vec::new(),
                values: BTreeMap::new(),
            }],
            classes: vec![ClassDefinition {
                id: class_id.clone(),
                title: "Scholar".to_owned(),
                hit_die: 6,
                prerequisites: Vec::new(),
                multiclass_prerequisites: Vec::new(),
            }],
            ..RulesetCatalog::default()
        };
        let selections = BTreeMap::from([(category_id, vec![class_id.clone()])]);
        let aggregate = CharacterAggregate::from_configured_selections(
            id("ruleset.test"),
            "fingerprint".to_owned(),
            CharacterIdentity {
                name: "Ada".to_owned(),
                pronouns: "they/them".to_owned(),
            },
            BTreeMap::new(),
            selections,
            &catalog,
            &RulesetCapabilities {
                multiclass: true,
                maximum_level: 20,
                maximum_spell_level: 9,
            },
        )
        .expect("configured creation should build");

        assert_eq!(aggregate.classes[0].class_id, class_id);
        assert_eq!(aggregate.total_level(), 1);
    }
}
