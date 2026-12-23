//! Build the read-only character projection, including equipped items.

use super::formulas::{
    ability_modifier_value, common_derived_ids, evaluate_formula, evaluate_modifiers,
    evaluate_named,
};
use super::{CharacterAggregate, CharacterResource, DerivedCharacter, content_id};
use crate::{
    AtomicEffect, CharacterError, ContentId, Equipment, Inventory, ProficiencyDomain, RuleFormula,
    RulesetCatalog,
};
use std::collections::BTreeMap;
use std::collections::BTreeSet;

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
    let size = crate::physical::character_size(character, catalog)?;
    let mut derived = DerivedCharacter {
        ability_scores: character.abilities.clone(),
        exhaustion_levels: character.exhaustion_levels,
        size,
        carrying: crate::physical::carrying_limits(character, catalog, size)?,
        ..DerivedCharacter::default()
    };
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
        let value = ability_modifier_value(character, &ability.id)
            + evaluate_modifiers(&ability.id, character, catalog, &mut cache, &mut active)?;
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
    if character.aquatic_adaptation && crate::metamorph::has_feature(character, catalog) {
        let walking_speed = derived
            .values
            .iter()
            .find(|(id, _)| id.as_str() == "core.derived.speed")
            .map_or(30, |(_, value)| *value);
        derived.swimming_speed =
            Some(u16::try_from(walking_speed.max(0)).map_err(|_| CharacterError::FormulaOverflow)?);
    }
    Ok(derived)
}

/// Derives character values with modifiers from currently equipped instances.
///
/// Equipment modifiers are applied to a temporary source aggregate and never
/// persisted on the character. Every equipped instance must still exist in
/// inventory and have a matching item definition.
///
/// # Errors
///
/// Returns a character derivation error for invalid formulas, missing item
/// definitions, or equipment references that no longer exist in inventory.
pub fn derive_character_with_equipment(
    character: &CharacterAggregate,
    catalog: &RulesetCatalog,
    inventory: &Inventory,
    equipment: &Equipment,
) -> Result<DerivedCharacter, CharacterError> {
    let mut equipped_character = character.clone();
    let mut equipped_tags = BTreeSet::new();
    let mut armor_penalty = None;
    for instance_id in equipment.equipped_instances() {
        let Some(instance) = inventory.unique_items().get(&instance_id) else {
            return Err(CharacterError::EquipmentInstanceMissing(instance_id));
        };
        let item = catalog
            .items
            .iter()
            .find(|item| item.id == instance.definition_id)
            .ok_or_else(|| CharacterError::MissingRuleReference(instance.definition_id.clone()))?;
        let profile = item.inventory.as_ref();
        if !profile.is_some_and(|profile| {
            profile.stack_limit.is_none() && profile.equipment_slot.is_some()
        }) {
            return Err(CharacterError::EquipmentDefinitionNotEquippable(
                instance.definition_id.clone(),
            ));
        }
        if profile.is_some_and(|profile| profile.requires_attunement)
            && !equipment.attuned_items().contains(&instance_id)
        {
            continue;
        }
        equipped_tags.extend(item.tags.iter().cloned());
        if let Some(requirement) = &item.armor_strength_requirement
            && armor_strength_penalty_applies(character, catalog, requirement)
        {
            armor_penalty = Some((item.id.clone(), requirement.speed_penalty_feet));
        }
        for (target, modifiers) in &item.modifiers {
            equipped_character
                .modifiers
                .entry(target.clone())
                .or_default()
                .extend(modifiers.iter().cloned());
            let sources = equipped_character
                .provenance
                .entry(format!("modifier.{target}"))
                .or_default();
            if !sources.contains(&instance.definition_id) {
                sources.push(instance.definition_id.clone());
            }
        }
    }
    for feature in catalog
        .features
        .iter()
        .filter(|feature| character.features.contains(&feature.id))
    {
        for effect in &feature.effects {
            if let AtomicEffect::ArmorClassBonusWhileEquipped { item_tag, bonus } = effect
                && equipped_tags.contains(item_tag)
            {
                let target = content_id("core.derived.armor_class")?;
                equipped_character
                    .modifiers
                    .entry(target.clone())
                    .or_default()
                    .push(RuleFormula::Constant(i32::from(*bonus)));
                equipped_character
                    .provenance
                    .entry(format!("modifier.{target}"))
                    .or_default()
                    .push(feature.id.clone());
            }
        }
    }
    if let Some((item, penalty)) = armor_penalty {
        let speed = content_id("core.derived.speed")?;
        let current = derive_character(&equipped_character, catalog)?
            .values
            .get(&speed)
            .copied()
            .unwrap_or_default();
        let penalty = i32::from(penalty).min(current.max(0));
        equipped_character
            .modifiers
            .entry(speed.clone())
            .or_default()
            .push(RuleFormula::Constant(-penalty));
        equipped_character
            .provenance
            .entry(format!("modifier.{speed}"))
            .or_default()
            .push(item);
    }
    derive_character(&equipped_character, catalog)
}

fn armor_strength_penalty_applies(
    character: &CharacterAggregate,
    catalog: &RulesetCatalog,
    requirement: &crate::ArmorStrengthRequirement,
) -> bool {
    character
        .abilities
        .get(&requirement.ability)
        .copied()
        .unwrap_or(10)
        < requirement.minimum_score
        && !catalog.features.iter().any(|feature| {
            character.features.contains(&feature.id)
                && feature
                    .effects
                    .iter()
                    .any(|effect| matches!(effect, AtomicEffect::IgnoreArmorStrengthSpeedPenalty))
        })
}
