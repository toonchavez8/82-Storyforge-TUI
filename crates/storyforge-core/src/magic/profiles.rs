//! Build magic rules from class profiles and feature grants.

use super::validation::validate_resource;
use super::{
    AtomicEffect, BTreeSet, CharacterAggregate, CharacterSpellcasting, ClassMagicProfile,
    ContentId, MagicError, MagicEvent, MagicRules, PreparedSpellCapacity, RulesetCatalog,
    SpellPreparation,
};

impl RulesetCatalog {
    /// Builds the class magic profile for a character with one casting class.
    ///
    /// Other, noncasting classes do not change that class's slot progression
    /// or preparation capacity.
    ///
    /// # Errors
    ///
    /// Returns [`MagicError::MulticlassNotAllowed`] when multiclassing is
    /// disabled or the runtime capabilities have not been supplied.
    /// Returns [`MagicError::MultipleCastingClassesUnsupported`] when more than
    /// one class uses a configured magic profile. Combining their slots and
    /// preparation policies requires a ruleset-defined multiclass policy.
    pub fn magic_rules_for_character(
        &self,
        character: &CharacterAggregate,
    ) -> Result<Option<MagicRules>, MagicError> {
        if character.classes.len() > 1
            && !self
                .runtime_capabilities
                .as_ref()
                .is_some_and(|capabilities| capabilities.multiclass)
        {
            return Err(MagicError::MulticlassNotAllowed);
        }
        let mut profiles = character.classes.iter().filter_map(|class| {
            self.magic_profiles
                .iter()
                .find(|profile| profile.class_id == class.class_id && profile.has_spellcasting())
                .map(|profile| (class, profile))
        });
        let Some((class, profile)) = profiles.next() else {
            return Ok(None);
        };
        if profiles.next().is_some() {
            return Err(MagicError::MultipleCastingClassesUnsupported);
        }
        let mut rules = MagicRules::from_class_profile_base(profile)?;
        rules.always_prepared_spells = always_prepared_spells(self, character);
        rules.class_level = class.level;
        rules.preparation = preparation_for_character(profile, character, self, class.level)?;
        let slot_maxima = profile
            .class_progression
            .iter()
            .find(|row| row.class_level == class.level)
            .map(|row| &row.slot_maxima)
            .or_else(|| {
                profile
                    .slot_progression
                    .iter()
                    .find(|row| row.class_level == class.level)
                    .map(|row| &row.maxima)
            });
        rules.highest_available_spell_slot_level = slot_maxima.map_or(0, |maxima| {
            maxima
                .iter()
                .enumerate()
                .rev()
                .find_map(|(index, maximum)| {
                    (*maximum > 0)
                        .then(|| u8::try_from(index + 1).ok())
                        .flatten()
                })
                .unwrap_or_default()
        });
        apply_tagged_spell_level_features(self, &character.features, &mut rules);
        if let Some(category_id) = &profile.metamagic_category {
            rules.known_metamagic = character
                .selections
                .get(category_id)
                .into_iter()
                .flatten()
                .cloned()
                .collect();
            apply_metamagic_feature_effects(self, &character.features, category_id, &mut rules);
            rules.metamagic_options = self
                .options
                .iter()
                .filter(|option| &option.category == category_id)
                .filter_map(|option| {
                    option
                        .metamagic
                        .clone()
                        .map(|metadata| (option.id.clone(), metadata))
                })
                .collect();
        }
        if profile.metamagic_category.is_some()
            || profile.flexible_casting.is_some()
            || profile.fierce_spell.is_some()
            || profile.resistant_spell.is_some()
        {
            let mut resources = self.resources.iter().filter(|resource| {
                formula_uses_sorcery_points(&resource.maximum, &profile.class_id)
            });
            rules.sorcery_point_resource = resources.next().map(|resource| resource.id.clone());
            if resources.next().is_some() {
                return Err(MagicError::AmbiguousSorceryPointResource);
            }
        }
        if profile
            .fierce_spell
            .as_ref()
            .is_some_and(|fierce| class.level < fierce.minimum_class_level)
        {
            rules.fierce_spell = None;
        }
        if profile
            .resistant_spell
            .as_ref()
            .is_some_and(|resistant| class.level < resistant.minimum_class_level)
        {
            rules.resistant_spell = None;
        }
        Ok(Some(rules))
    }
}

fn always_prepared_spells(
    catalog: &RulesetCatalog,
    character: &CharacterAggregate,
) -> BTreeSet<ContentId> {
    character
        .spellcasting
        .known_spells
        .iter()
        .filter(|spell| catalog.is_always_prepared_spell(character, spell))
        .cloned()
        .collect()
}

fn preparation_for_character(
    profile: &ClassMagicProfile,
    character: &CharacterAggregate,
    catalog: &RulesetCatalog,
    class_level: u8,
) -> Result<SpellPreparation, MagicError> {
    let Some(capacity) = &profile.preparation_capacity else {
        return Ok(profile.preparation);
    };
    if !matches!(profile.preparation, SpellPreparation::Prepared { .. }) {
        return Err(MagicError::InvalidPreparationCapacity);
    }
    let value = match capacity {
        PreparedSpellCapacity::Formula(formula) => {
            crate::character_model::evaluate_rule_formula(formula, character, catalog)
                .map_err(|error| MagicError::PreparationFormula(error.to_string()))?
        }
        PreparedSpellCapacity::ClassLevelTable(table) => {
            let index = usize::from(
                class_level
                    .checked_sub(1)
                    .ok_or(MagicError::MissingPreparationProgression(class_level))?,
            );
            i32::from(
                *table
                    .get(index)
                    .ok_or(MagicError::MissingPreparationProgression(class_level))?,
            )
        }
    };
    let capacity = u8::try_from(value)
        .ok()
        .filter(|value| *value > 0)
        .ok_or(MagicError::InvalidPreparationCapacity)?;
    Ok(SpellPreparation::Prepared { capacity })
}

fn apply_tagged_spell_level_features(
    catalog: &RulesetCatalog,
    feature_ids: &BTreeSet<ContentId>,
    rules: &mut MagicRules,
) {
    for feature in catalog
        .features
        .iter()
        .filter(|feature| feature_ids.contains(&feature.id))
    {
        for effect in &feature.effects {
            if let AtomicEffect::IncreaseTaggedSpellLevel { tag, levels } = effect {
                let increase = rules.tagged_spell_level_increases.entry(*tag).or_default();
                *increase = (*increase).max(*levels);
            }
        }
    }
}

fn apply_metamagic_feature_effects(
    catalog: &RulesetCatalog,
    feature_ids: &BTreeSet<ContentId>,
    category_id: &ContentId,
    rules: &mut MagicRules,
) {
    for feature_id in feature_ids {
        let Some(feature) = catalog
            .features
            .iter()
            .find(|feature| &feature.id == feature_id)
        else {
            continue;
        };
        for effect in &feature.effects {
            match effect {
                AtomicEffect::GrantMetamagicOption(option_id) => {
                    if catalog.options.iter().any(|option| {
                        option.id == *option_id
                            && option.category == *category_id
                            && option.metamagic.is_some()
                    }) {
                        rules.known_metamagic.insert(option_id.clone());
                    }
                }
                AtomicEffect::AllowLeveledActionSpellAfterQuickened => {
                    rules.quickened_spell_allows_leveled_action = true;
                }
                _ => {}
            }
        }
    }
}

fn formula_uses_sorcery_points(formula: &crate::RuleFormula, class_id: &ContentId) -> bool {
    match formula {
        crate::RuleFormula::ClassMagicProgression(class, crate::ClassMagicValue::SorceryPoints) => {
            class == class_id
        }
        crate::RuleFormula::Add(formulas) | crate::RuleFormula::Multiply(formulas) => formulas
            .iter()
            .any(|formula| formula_uses_sorcery_points(formula, class_id)),
        crate::RuleFormula::HalfRoundedDown(child) => formula_uses_sorcery_points(child, class_id),
        crate::RuleFormula::Minimum(left, right) | crate::RuleFormula::Maximum(left, right) => {
            formula_uses_sorcery_points(left, class_id)
                || formula_uses_sorcery_points(right, class_id)
        }
        crate::RuleFormula::Constant(_)
        | crate::RuleFormula::AbilityModifier(_)
        | crate::RuleFormula::ProficiencyBonus
        | crate::RuleFormula::TotalLevel
        | crate::RuleFormula::ClassMagicProgression(_, _)
        | crate::RuleFormula::ClassLevel(_)
        | crate::RuleFormula::ClassLevelTable(_, _)
        | crate::RuleFormula::ClassHitPoints(_)
        | crate::RuleFormula::Derived(_) => false,
    }
}

pub(super) fn spend_spell_slot(
    state: &CharacterSpellcasting,
    slot_level: u8,
    free_cast_resource: Option<&ContentId>,
) -> Result<Option<MagicEvent>, MagicError> {
    if free_cast_resource.is_some() {
        return Ok(None);
    }
    if let Some(temporary) = state.temporary_slots.get(&slot_level)
        && *temporary > 0
    {
        return Ok(Some(MagicEvent::TemporarySpellSlotSpent {
            level: slot_level,
            previous: *temporary,
            current: temporary - 1,
        }));
    }
    let slot = state
        .slots
        .get(&slot_level)
        .ok_or(MagicError::NoSlotAvailable(slot_level))?;
    validate_resource(*slot)?;
    if slot.current == 0 {
        return Err(MagicError::NoSlotAvailable(slot_level));
    }
    Ok(Some(MagicEvent::SpellSlotSpent {
        level: slot_level,
        previous: slot.current,
        current: slot.current - 1,
    }))
}
