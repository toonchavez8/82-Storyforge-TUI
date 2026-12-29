use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::{
    AtomicEffect, CharacterError, ClassDefinition, ContentId, Money, PlayerCharacter,
    ProficiencyDomain, RuleFormula, RulePredicate, RuleValue, RulesetCapabilities, RulesetCatalog,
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
    /// Automatically granted spells that do not count against known-spell totals.
    ///
    /// Existing saves default this to empty because older saves did not retain
    /// enough source information to distinguish automatic grants from choices.
    #[serde(default)]
    pub bonus_spells: Vec<ContentId>,
    /// Spells prepared for the current rest period.
    pub prepared_spells: Vec<ContentId>,
    /// Spell slots keyed by spell level.
    pub slots: BTreeMap<u8, CharacterResource>,
    /// Available temporary spell slots keyed by spell level.
    ///
    /// This field defaults empty when reading saves written before temporary
    /// slots were introduced. Temporary slots are removed by a long rest.
    #[serde(default)]
    pub temporary_slots: BTreeMap<u8, u8>,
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
    /// Age and temporary magical aging. Older saves have an unknown age.
    #[serde(default, skip_serializing_if = "crate::AgingState::is_empty")]
    pub age: crate::AgingState,
    /// Total experience points.
    pub experience: u32,
    /// Persistent exhaustion levels defined by the active ruleset.
    ///
    /// Older saves omit this field and therefore load without exhaustion.
    #[serde(default)]
    pub exhaustion_levels: u8,
    /// Descriptive appearance chosen through an active transformation feature.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transformed_appearance: Option<String>,
    /// Whether an active transformation grants a swimming speed.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub aquatic_adaptation: bool,
    /// Ability scores by ruleset-defined ID.
    pub abilities: BTreeMap<ContentId, i16>,
    /// Ruleset-defined selections grouped by category ID.
    pub selections: BTreeMap<ContentId, Vec<ContentId>>,
    /// Class levels, in stable selection order.
    pub classes: Vec<ClassLevel>,
    /// Hit die results by class and class level. Missing levels use the fixed gain.
    /// The first character level uses the maximum die and cannot be rolled.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub hit_point_rolls: BTreeMap<ContentId, BTreeMap<u8, u8>>,
    /// Spent Hit Dice by number of sides. Older saves retain only the pooled
    /// resource and assign its spent dice in class order when first used.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub hit_dice_spent_by_size: BTreeMap<u8, u8>,
    /// Proficiencies grouped by domain.
    pub proficiencies: BTreeMap<ProficiencyDomain, BTreeSet<ContentId>>,
    /// Granted atomic feature IDs.
    pub features: BTreeSet<ContentId>,
    /// Current resource values.
    pub resources: BTreeMap<ContentId, CharacterResource>,
    /// Inventory references owned by the character.
    #[serde(default)]
    pub inventory: Vec<ContentId>,
    /// Currency granted by character-creation options, before the campaign's
    /// normal starting balance is applied. Older saves default this to zero.
    #[serde(default)]
    pub starting_money: Money,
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

mod abilities;
mod derivation;
mod formulas;
mod grants;

pub use abilities::ability_adjustment_grants;
use abilities::apply_ability_adjustments;
pub use derivation::{derive_character, derive_character_with_equipment};
pub(crate) use formulas::evaluate_rule_formula;
pub(crate) use grants::{apply_multiclass_grants, apply_trained_feature};
pub use grants::{apply_option, eligible_bonus_spells};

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
            age: crate::AgingState::default(),
            experience: 0,
            exhaustion_levels: 0,
            transformed_appearance: None,
            aquatic_adaptation: false,
            abilities: BTreeMap::new(),
            selections: BTreeMap::new(),
            classes: Vec::new(),
            hit_point_rolls: BTreeMap::new(),
            hit_dice_spent_by_size: BTreeMap::new(),
            proficiencies: BTreeMap::new(),
            features: BTreeSet::new(),
            resources: BTreeMap::new(),
            inventory: Vec::new(),
            starting_money: Money::ZERO,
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
            let step_is_active = catalog
                .creation_steps
                .iter()
                .find(|step| {
                    matches!(
                        &step.kind,
                        crate::CreationStepKind::Category(step_category)
                            if step_category == &category.id
                    )
                })
                .is_none_or(|step| {
                    step.prerequisites
                        .iter()
                        .all(|predicate| aggregate.satisfies(predicate))
                })
                && category
                    .prerequisites
                    .iter()
                    .all(|predicate| aggregate.satisfies(predicate));
            if !step_is_active && actual > 0 {
                return Err(CharacterError::InvalidChoiceCount {
                    category: category.id.clone(),
                    actual,
                    minimum: 0,
                    maximum: 0,
                });
            }
            if !step_is_active {
                continue;
            }
            let minimum = category.creation_minimum.unwrap_or(category.minimum);
            if actual < usize::from(minimum) || actual > usize::from(category.maximum) {
                return Err(CharacterError::InvalidChoiceCount {
                    category: category.id.clone(),
                    actual,
                    minimum,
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
                if let Some(class) = catalog.classes.iter().find(|class| &class.id == option_id) {
                    aggregate.add_class_level(class, capabilities, catalog)?;
                }
                // Class-level formulas in starting grants need the new level.
                apply_option(&mut aggregate, option, catalog)?;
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
            RulePredicate::HasSkillProficiency(skill) => self
                .proficiencies
                .get(&ProficiencyDomain::Skill)
                .is_some_and(|skills| skills.contains(skill)),
            RulePredicate::HasToolProficiency(tool) => self
                .proficiencies
                .get(&ProficiencyDomain::Tool)
                .is_some_and(|tools| tools.contains(tool)),
            RulePredicate::HasArmorProficiency(armor) => self
                .proficiencies
                .get(&ProficiencyDomain::Armor)
                .is_some_and(|proficiencies| proficiencies.contains(armor)),
            RulePredicate::HasLanguageProficiency(language) => self
                .proficiencies
                .get(&ProficiencyDomain::Language)
                .is_some_and(|languages| languages.contains(language)),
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

    /// Checks whether a class level can be added under the active ruleset.
    ///
    /// # Errors
    ///
    /// Returns a character error when the level cap, multiclass capability, or
    /// class prerequisites reject the requested level.
    pub fn validate_class_level(
        &self,
        class: &ClassDefinition,
        capabilities: &RulesetCapabilities,
        catalog: &RulesetCatalog,
    ) -> Result<(), CharacterError> {
        if self.total_level() >= capabilities.maximum_level {
            return Err(CharacterError::MaximumLevel);
        }
        if self.classes.iter().any(|entry| entry.class_id == class.id) {
            if self.classes.len() > 1 && !capabilities.multiclass {
                return Err(CharacterError::MulticlassNotAllowed);
            }
            return Ok(());
        }
        let prerequisites = if self.classes.is_empty() {
            &class.prerequisites
        } else {
            if !capabilities.multiclass {
                return Err(CharacterError::MulticlassNotAllowed);
            }
            // Entering a class requires the prerequisites of every current
            // class as well as those of the new class.
            for existing in &self.classes {
                let definition = catalog
                    .classes
                    .iter()
                    .find(|definition| definition.id == existing.class_id)
                    .ok_or_else(|| {
                        CharacterError::MissingRuleReference(existing.class_id.clone())
                    })?;
                if !definition
                    .multiclass_prerequisites
                    .iter()
                    .all(|predicate| self.satisfies(predicate))
                {
                    return Err(CharacterError::ClassPrerequisites(definition.id.clone()));
                }
            }
            &class.multiclass_prerequisites
        };
        if !prerequisites
            .iter()
            .all(|predicate| self.satisfies(predicate))
        {
            return Err(CharacterError::ClassPrerequisites(class.id.clone()));
        }
        Ok(())
    }

    /// Adds one level after checking the level cap and multiclass prerequisites.
    ///
    /// # Errors
    ///
    /// Returns an error when the ruleset forbids the level or prerequisites fail.
    pub fn add_class_level(
        &mut self,
        class: &ClassDefinition,
        capabilities: &RulesetCapabilities,
        catalog: &RulesetCatalog,
    ) -> Result<(), CharacterError> {
        self.validate_class_level(class, capabilities, catalog)?;
        if let Some(existing) = self
            .classes
            .iter_mut()
            .find(|entry| entry.class_id == class.id)
        {
            existing.level = existing.level.saturating_add(1);
            return Ok(());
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
        if matches!(character.casting_style, crate::CastingStyle::Configured(_)) {
            return Err(CharacterError::MissingField("legacy casting style"));
        }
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
                crate::CastingStyle::Configured(_) => {
                    return Err(CharacterError::MissingField("legacy casting style"));
                }
            })?],
        )?;
        aggregate.classes.push(ClassLevel {
            class_id: content_id(match character.casting_style {
                crate::CastingStyle::Willpower => "legacy.class.willpower",
                crate::CastingStyle::Technique => "legacy.class.technique",
                crate::CastingStyle::Intellect => "legacy.class.intellect",
                crate::CastingStyle::Configured(_) => {
                    return Err(CharacterError::MissingField("legacy casting style"));
                }
            })?,
            level: character.level,
            hit_die: match character.casting_style {
                crate::CastingStyle::Willpower => 10,
                crate::CastingStyle::Technique => 6,
                crate::CastingStyle::Intellect => 8,
                crate::CastingStyle::Configured(_) => {
                    return Err(CharacterError::MissingField("legacy casting style"));
                }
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
            bonus_spells: Vec::new(),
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
            temporary_slots: BTreeMap::new(),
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
            crate::CastingStyle::Configured(_) => {
                return Err(CharacterError::MissingField("legacy casting style"));
            }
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
    /// Direction and daylight information granted by an active feature.
    pub direction_knowledge: Option<crate::DirectionKnowledge>,
    /// Temporary alignment while a lunar transformation is active.
    pub lunar_alignment: Option<String>,
    /// Effective ability scores after temporary world effects.
    pub ability_scores: BTreeMap<ContentId, i16>,
    /// Effective exhaustion, including unremovable world effects.
    pub exhaustion_levels: u8,
    /// Physical size derived from active features, defaulting to Medium.
    pub size: crate::CreatureSize,
    /// Weight limits when the ruleset configures carrying rules.
    pub carrying: Option<crate::CarryingLimits>,
    /// Swimming speed granted by an active transformation, in feet per turn.
    pub swimming_speed: Option<u16>,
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

fn content_id(value: impl Into<String>) -> Result<ContentId, CharacterError> {
    let value = value.into();
    ContentId::new(value.clone()).map_err(|_| CharacterError::InvalidContentId(value))
}

#[cfg(test)]
mod tests {
    use super::formulas::class_hit_points;
    use super::*;
    use crate::{
        AbilityDefinition, AbilityScores, BonusSpellSourceKind, CastingStyle, CharacterChoiceKind,
        CharacterOptionDefinition, CreationCategoryDefinition, DerivedDefinition, Equipment,
        EquipmentSlot, FeatureDefinition, Inventory, InventoryItemRules, InventoryRules,
        ItemDefinition, ItemKind, ItemQuality, SpellSlotState, SpellcastingState,
    };

    fn id(value: &str) -> ContentId {
        ContentId::new(value).expect("test ID should be valid")
    }

    #[test]
    fn multiclass_hit_points_use_the_maximum_only_for_the_first_character_level() {
        let ability = id("test.ability.constitution");
        let first = id("test.class.first");
        let second = id("test.class.second");
        let mut character = CharacterAggregate::new(id("test.ruleset"), "fixture".to_owned());
        character.abilities.insert(ability.clone(), 14);
        character.classes = vec![
            ClassLevel {
                class_id: first.clone(),
                level: 2,
                hit_die: 6,
            },
            ClassLevel {
                class_id: second.clone(),
                level: 2,
                hit_die: 10,
            },
        ];
        let catalog = RulesetCatalog {
            classes: vec![
                ClassDefinition {
                    id: first.clone(),
                    title: "First".to_owned(),
                    hit_die: 6,
                    hit_point_ability: Some(ability.clone()),
                    prerequisites: Vec::new(),
                    multiclass_prerequisites: Vec::new(),
                },
                ClassDefinition {
                    id: second.clone(),
                    title: "Second".to_owned(),
                    hit_die: 10,
                    hit_point_ability: Some(ability),
                    prerequisites: Vec::new(),
                    multiclass_prerequisites: Vec::new(),
                },
            ],
            ..RulesetCatalog::default()
        };
        assert_eq!(class_hit_points(&character, &catalog, &first), Ok(14));
        assert_eq!(class_hit_points(&character, &catalog, &second), Ok(16));
        let saved = ron::to_string(&character).unwrap();
        let restored: CharacterAggregate = ron::from_str(&saved).unwrap();
        assert_eq!(class_hit_points(&restored, &catalog, &second), Ok(16));

        character
            .hit_point_rolls
            .insert(first.clone(), [(2, 5)].into());
        character
            .hit_point_rolls
            .insert(second.clone(), [(1, 2), (2, 8)].into());
        assert_eq!(class_hit_points(&character, &catalog, &first), Ok(15));
        assert_eq!(class_hit_points(&character, &catalog, &second), Ok(14));
        let saved = ron::to_string(&character).unwrap();
        let restored: CharacterAggregate = ron::from_str(&saved).unwrap();
        assert_eq!(class_hit_points(&restored, &catalog, &second), Ok(14));

        character
            .hit_point_rolls
            .get_mut(&first)
            .unwrap()
            .insert(1, 3);
        assert_eq!(
            class_hit_points(&character, &catalog, &first),
            Err(CharacterError::InvalidHitPointRoll(first))
        );
        character
            .hit_point_rolls
            .get_mut(&second)
            .unwrap()
            .insert(1, 11);
        assert_eq!(
            class_hit_points(&character, &catalog, &second),
            Err(CharacterError::InvalidHitPointRoll(second))
        );
    }

    #[test]
    fn pre_temporary_slot_spellcasting_payload_defaults_to_no_temporary_slots() {
        let legacy = r"(casting_ability: None, known_spells: [], prepared_spells: [], slots: {})";
        let spellcasting: CharacterSpellcasting =
            ron::from_str(legacy).expect("legacy spellcasting payload should deserialize");

        assert!(spellcasting.bonus_spells.is_empty());
        assert!(spellcasting.temporary_slots.is_empty());
    }

    #[test]
    fn legacy_character_payload_defaults_exhaustion_to_zero() {
        let character = CharacterAggregate::new(id("ruleset.test"), "fingerprint".to_owned());
        let payload = ron::to_string(&character).expect("character should serialize");
        let legacy_payload = payload.replace("exhaustion_levels:0,", "");
        assert_ne!(
            legacy_payload, payload,
            "serialized field should be present"
        );

        let loaded: CharacterAggregate = ron::from_str(&legacy_payload)
            .expect("legacy character payload should load without the new field");

        assert_eq!(loaded.exhaustion_levels, 0);
    }

    #[test]
    fn legacy_character_payload_defaults_starting_money_to_zero() {
        let character = CharacterAggregate::new(id("ruleset.test"), "fingerprint".to_owned());
        let payload = ron::to_string(&character).expect("character should serialize");
        let legacy_payload = payload.replacen("starting_money:0,", "", 1);
        assert_ne!(legacy_payload, payload);

        let loaded: CharacterAggregate = ron::from_str(&legacy_payload)
            .expect("legacy character payload should default starting money");

        assert_eq!(loaded.starting_money, crate::Money::ZERO);
    }

    #[test]
    fn character_option_grants_creation_currency_to_the_aggregate() {
        let category = id("test.category.equipment");
        let option_id = id("test.option.equipment-c");
        let option = CharacterOptionDefinition {
            id: option_id,
            category,
            title: "Equipment choice C".to_owned(),
            description: String::new(),
            details: Vec::new(),
            prerequisites: Vec::new(),
            effects: vec![AtomicEffect::GrantStartingMoney(
                crate::Money::new(155).unwrap(),
            )],
            features: Vec::new(),
            values: BTreeMap::new(),
            metamagic: None,
        };
        let mut character = CharacterAggregate::new(id("ruleset.test"), "fingerprint".to_owned());

        apply_option(&mut character, &option, &RulesetCatalog::default())
            .expect("creation currency grant should apply");

        assert_eq!(character.starting_money.minor_units(), 155);
    }

    #[test]
    fn feature_bonus_spell_grant_does_not_require_a_matching_slot() {
        let source = id("ww.feature.school.charms.secret-keeper");
        let spell = id("ww.spell.fidelius-mysteria-celare");
        let mut character = CharacterAggregate::new(id("ww.ruleset"), "fingerprint".to_owned());
        character.features.insert(source.clone());
        let catalog = RulesetCatalog {
            bonus_spell_grants: vec![crate::BonusSpellGrant {
                source: source.clone(),
                source_kind: BonusSpellSourceKind::Feature,
                slot_level: None,
                spells: vec![spell.clone()],
            }],
            ..RulesetCatalog::default()
        };

        assert_eq!(
            eligible_bonus_spells(&character, &catalog),
            [(source, spell)]
        );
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
            hit_point_ability: None,
            prerequisites: Vec::new(),
            multiclass_prerequisites: Vec::new(),
        };
        let second = ClassDefinition {
            id: id("class.second"),
            title: "Second".to_owned(),
            hit_die: 6,
            hit_point_ability: None,
            prerequisites: Vec::new(),
            multiclass_prerequisites: Vec::new(),
        };
        let capabilities = RulesetCapabilities {
            multiclass: false,
            maximum_level: 20,
            maximum_spell_level: 9,
            attunement_limit: None,
        };
        let catalog = RulesetCatalog::default();

        aggregate
            .add_class_level(&first, &capabilities, &catalog)
            .expect("first class should be allowed");
        let error = aggregate
            .add_class_level(&second, &capabilities, &catalog)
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
            hit_point_ability: None,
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
            attunement_limit: None,
        };
        let mut catalog = RulesetCatalog::default();
        catalog.classes.push(ClassDefinition {
            id: id("class.first"),
            title: "First".to_owned(),
            hit_die: 8,
            hit_point_ability: None,
            prerequisites: Vec::new(),
            multiclass_prerequisites: Vec::new(),
        });

        let error = aggregate
            .add_class_level(&class, &capabilities, &catalog)
            .expect_err("ability prerequisite should be enforced");

        assert_eq!(
            error,
            CharacterError::ClassPrerequisites(id("class.scholar"))
        );
        aggregate
            .abilities
            .insert(id("core.ability.intelligence"), 15);
        catalog.classes[0].multiclass_prerequisites = vec![RulePredicate::MinimumAbility {
            ability: id("core.ability.strength"),
            score: 13,
        }];
        assert_eq!(
            aggregate.validate_class_level(&class, &capabilities, &catalog),
            Err(CharacterError::ClassPrerequisites(id("class.first")))
        );
        aggregate.abilities.insert(id("core.ability.strength"), 13);
        assert!(
            aggregate
                .add_class_level(&class, &capabilities, &catalog)
                .is_ok()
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
                AtomicEffect::GrantItem(id("item.study-book")),
                AtomicEffect::GrantItem(id("item.study-book")),
            ],
            features: vec![id("feature.training")],
            values: BTreeMap::new(),
            metamagic: None,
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
            items: vec![ItemDefinition {
                id: id("item.study-book"),
                title: "Study Book".to_owned(),
                kind: ItemKind::Equipment,
                description: "A book carried for study.".to_owned(),
                tags: std::collections::BTreeSet::new(),
                modifiers: BTreeMap::new(),
                use_effects: std::collections::BTreeMap::new(),
                inventory: None,
                armor_proficiency: None,
                armor_strength_requirement: None,
                equipped_skill_disadvantage: None,
                weapon_profile: None,
            }],
            ..RulesetCatalog::default()
        };

        apply_option(&mut aggregate, &option, &catalog).expect("option should apply");
        let derived = derive_character(&aggregate, &catalog).expect("derived values should build");

        assert_eq!(aggregate.resources[&id("resource.focus")].maximum, 3);
        assert_eq!(derived.values[&id("core.derived.armor_class")], 14);
        assert_eq!(
            aggregate.inventory,
            vec![id("item.study-book"), id("item.study-book")]
        );
        assert_eq!(
            aggregate.provenance["inventory.item.study-book"],
            vec![id("option.arcane"), id("option.arcane")]
        );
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
    fn equipment_modifiers_should_be_recalculated_from_equipped_items() {
        let item_id = id("item.protective-wand");
        let mut modifiers = BTreeMap::new();
        modifiers.insert(
            id("core.derived.armor_class"),
            vec![RuleFormula::Constant(2)],
        );
        let item_profile = InventoryItemRules {
            slot_cost: 1,
            stack_limit: None,
            quest_item: false,
            equipment_slot: Some(EquipmentSlot::Wand),
            equipment_requirements: Vec::new(),
            requires_attunement: true,
            attunement_requirements: Vec::new(),
            incompatible_equipment_tags: std::collections::BTreeSet::new(),
        };
        let catalog = RulesetCatalog {
            items: vec![ItemDefinition {
                id: item_id.clone(),
                title: "Protective Wand".to_owned(),
                kind: ItemKind::Equipment,
                description: String::new(),
                tags: std::collections::BTreeSet::new(),
                modifiers,
                use_effects: std::collections::BTreeMap::new(),
                inventory: Some(item_profile.clone()),
                armor_proficiency: None,
                armor_strength_requirement: None,
                equipped_skill_disadvantage: None,
                weapon_profile: None,
            }],
            ..RulesetCatalog::default()
        };
        let mut character = CharacterAggregate::new(id("ruleset.test"), "fingerprint".to_owned());
        character.abilities.insert(id("core.ability.dexterity"), 14);
        let base = derive_character(&character, &catalog).expect("base values derive");
        assert_eq!(base.values[&id("core.derived.armor_class")], 12);

        let mut inventory_rules = InventoryRules::with_attunement_limit(Some(1))
            .expect("positive attunement limit is valid");
        inventory_rules
            .insert(item_id.clone(), item_profile)
            .expect("wand rules are valid");
        let mut inventory = Inventory::new(2);
        let instance = inventory
            .add_unique_item(
                item_id.clone(),
                None,
                ItemQuality::Standard,
                None,
                &inventory_rules,
            )
            .expect("wand fits");
        let mut equipment = Equipment::default();
        assert_eq!(
            equipment.equip(&inventory, instance, &inventory_rules),
            Err(crate::InventoryError::ItemRequiresAttunement(instance))
        );
        equipment
            .attune(&inventory, instance, &inventory_rules, None)
            .expect("wand can be attuned");
        equipment
            .equip(&inventory, instance, &inventory_rules)
            .expect("wand equips");

        let equipped =
            derive_character_with_equipment(&character, &catalog, &inventory, &equipment)
                .expect("equipment modifiers derive");
        assert_eq!(equipped.values[&id("core.derived.armor_class")], 14);
        assert_eq!(
            equipped.provenance[&id("core.derived.armor_class")],
            vec![item_id]
        );

        equipment
            .unattune(instance)
            .expect("attunement can end while the item is equipped");
        let inactive =
            derive_character_with_equipment(&character, &catalog, &inventory, &equipment)
                .expect("unattuned item modifiers are inactive");
        assert_eq!(inactive.values[&id("core.derived.armor_class")], 12);

        equipment.unequip(instance).expect("wand unequips");
        let unequipped =
            derive_character_with_equipment(&character, &catalog, &inventory, &equipment)
                .expect("unequipped values derive");
        assert_eq!(unequipped.values[&id("core.derived.armor_class")], 12);
    }

    #[test]
    fn equipped_armor_bonus_tracks_equipment_and_feature() {
        let armor = id("item.armor");
        let tag = id("item-tag.armor");
        let feature = id("feature.defense");
        let profile = InventoryItemRules {
            slot_cost: 1,
            stack_limit: None,
            quest_item: false,
            equipment_slot: Some(EquipmentSlot::Robe),
            equipment_requirements: Vec::new(),
            requires_attunement: false,
            attunement_requirements: Vec::new(),
            incompatible_equipment_tags: BTreeSet::new(),
        };
        let catalog = RulesetCatalog {
            items: vec![ItemDefinition {
                id: armor.clone(),
                title: "Armor".to_owned(),
                kind: ItemKind::Equipment,
                description: String::new(),
                tags: BTreeSet::from([tag.clone()]),
                modifiers: BTreeMap::from([(
                    id("core.derived.armor_class"),
                    vec![RuleFormula::Constant(1)],
                )]),
                use_effects: BTreeMap::new(),
                inventory: Some(profile.clone()),
                armor_proficiency: None,
                armor_strength_requirement: None,
                equipped_skill_disadvantage: None,
                weapon_profile: None,
            }],
            features: vec![FeatureDefinition {
                id: feature.clone(),
                title: "Defense".to_owned(),
                description: String::new(),
                prerequisites: Vec::new(),
                effects: vec![AtomicEffect::ArmorClassBonusWhileEquipped {
                    item_tag: tag,
                    bonus: 1,
                }],
            }],
            ..RulesetCatalog::default()
        };
        let mut character = CharacterAggregate::new(id("ruleset.test"), "fingerprint".to_owned());
        character.abilities.insert(id("core.ability.dexterity"), 14);
        character.features.insert(feature.clone());
        let mut rules = InventoryRules::default();
        rules.insert(armor.clone(), profile).unwrap();
        let mut inventory = Inventory::new(1);
        let instance = inventory
            .add_unique_item(armor, None, ItemQuality::Standard, None, &rules)
            .unwrap();
        let mut equipment = Equipment::default();
        let ac = id("core.derived.armor_class");
        let armor_class = |character: &CharacterAggregate, equipment: &Equipment| {
            derive_character_with_equipment(character, &catalog, &inventory, equipment)
                .unwrap()
                .values[&ac]
        };
        assert_eq!(armor_class(&character, &equipment), 12);
        equipment.equip(&inventory, instance, &rules).unwrap();
        assert_eq!(armor_class(&character, &equipment), 14);
        character.features.remove(&feature);
        assert_eq!(armor_class(&character, &equipment), 13);
        equipment.unequip(instance).unwrap();
        assert_eq!(armor_class(&character, &equipment), 12);
    }

    #[test]
    fn granting_a_missing_item_should_leave_the_aggregate_unchanged() {
        let mut aggregate = CharacterAggregate::new(id("ruleset.test"), "fingerprint".to_owned());
        aggregate.identity.name = "Unaffected Character".to_owned();
        let original = aggregate.clone();
        let missing_item = id("item.missing");
        let option = CharacterOptionDefinition {
            id: id("option.missing-item"),
            category: id("category.equipment"),
            title: "Broken Pack Option".to_owned(),
            description: String::new(),
            details: Vec::new(),
            prerequisites: Vec::new(),
            effects: vec![AtomicEffect::GrantItem(missing_item.clone())],
            features: Vec::new(),
            values: BTreeMap::new(),
            metamagic: None,
        };

        let error = apply_option(&mut aggregate, &option, &RulesetCatalog::default())
            .expect_err("an undefined item should be rejected");

        assert_eq!(error, CharacterError::MissingRuleReference(missing_item));
        assert_eq!(
            aggregate, original,
            "rejection must not mutate the character"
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
    fn restricted_ability_grants_reject_other_abilities_and_cap_the_increase() {
        let strength = id("core.ability.strength");
        let dexterity = id("core.ability.dexterity");
        let wisdom = id("core.ability.wisdom");
        let category = id("test.category.feat");
        let option = id("test.feat.athlete");
        let catalog = RulesetCatalog {
            abilities: [strength.clone(), dexterity.clone(), wisdom.clone()]
                .into_iter()
                .map(|id| AbilityDefinition {
                    id,
                    title: String::new(),
                    abbreviation: String::new(),
                    minimum: 3,
                    maximum: 20,
                })
                .collect(),
            creation_categories: vec![CreationCategoryDefinition {
                deferred_recipe_choice: false,
                creation_minimum: None,
                creation_maximum: None,
                deferred_feature_choice: false,
                prerequisites: Vec::new(),
                id: category.clone(),
                title: "Feat".to_owned(),
                kind: CharacterChoiceKind::Feat,
                minimum: 1,
                maximum: 1,
                options: vec![option.clone()],
            }],
            options: vec![CharacterOptionDefinition {
                id: option.clone(),
                category: category.clone(),
                title: "Athlete".to_owned(),
                description: String::new(),
                details: Vec::new(),
                prerequisites: Vec::new(),
                effects: vec![AtomicEffect::GrantAbilityChoice {
                    amount: 1,
                    count: 1,
                    maximum: Some(20),
                    allowed_abilities: vec![strength, dexterity.clone()],
                }],
                features: Vec::new(),
                values: BTreeMap::new(),
                metamagic: None,
            }],
            ..RulesetCatalog::default()
        };
        let build = |ability: ContentId| {
            CharacterAggregate::from_configured_selections_with_ability_adjustments(
                id("ruleset.test"),
                "fingerprint".to_owned(),
                CharacterIdentity {
                    name: "Ada".to_owned(),
                    pronouns: "they/them".to_owned(),
                },
                BTreeMap::from([(dexterity.clone(), 20), (wisdom.clone(), 12)]),
                BTreeMap::from([(category.clone(), vec![option.clone()])]),
                &BTreeMap::from([(option.clone(), vec![ability])]),
                &catalog,
                &RulesetCapabilities {
                    multiclass: true,
                    maximum_level: 20,
                    maximum_spell_level: 9,
                    attunement_limit: None,
                },
            )
        };
        let character = build(dexterity.clone()).unwrap();
        assert_eq!(character.abilities[&dexterity], 20);
        assert!(matches!(
            build(wisdom.clone()),
            Err(CharacterError::DisallowedAbilityAdjustment { .. })
        ));
    }

    #[test]
    fn configured_creation_builds_a_class_from_pack_categories() {
        let category_id = id("category.class");
        let class_id = id("class.scholar");
        let catalog = RulesetCatalog {
            creation_categories: vec![CreationCategoryDefinition {
                deferred_recipe_choice: false,
                creation_minimum: None,
                creation_maximum: None,
                deferred_feature_choice: false,
                prerequisites: Vec::new(),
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
                metamagic: None,
            }],
            classes: vec![ClassDefinition {
                id: class_id.clone(),
                title: "Scholar".to_owned(),
                hit_die: 6,
                hit_point_ability: None,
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
                attunement_limit: None,
            },
        )
        .expect("configured creation should build");

        assert_eq!(aggregate.classes[0].class_id, class_id);
        assert_eq!(aggregate.total_level(), 1);
    }
}
