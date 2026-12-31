//! Configured abilities, proficiency, advantage, and feature check modifiers.

use super::super::{
    Ability, CombatTarget, DiceGroup, DiceRollRequest, GameState, RulesetCatalog, ability_modifier,
    active_timeline_conditions, apply_exhaustion_d20_penalty, condition_check_advantage,
    derive_current_character, exhaustion_effects_for_target, player_check_disadvantage,
    proficiency_bonus,
};
pub(in crate::engine) fn configured_ability_modifier(
    derived: Option<&crate::DerivedCharacter>,
    ability: Ability,
) -> Result<Option<i16>, String> {
    let id = match ability {
        Ability::Strength => "core.ability.strength",
        Ability::Dexterity => "core.ability.dexterity",
        Ability::Constitution => "core.ability.constitution",
        Ability::Intelligence => "core.ability.intelligence",
        Ability::Wisdom => "core.ability.wisdom",
        Ability::Charisma => "core.ability.charisma",
    };
    let Some(value) = derived.and_then(|derived| {
        derived
            .ability_modifiers
            .iter()
            .find_map(|(ability_id, value)| (ability_id.as_str() == id).then_some(*value))
    }) else {
        return Ok(None);
    };
    i16::try_from(value)
        .map(Some)
        .map_err(|_| format!("derived modifier for `{id}` exceeds the supported range"))
}

pub(in crate::engine) fn configured_derived_value(
    derived: Option<&crate::DerivedCharacter>,
    id: &str,
) -> Option<i32> {
    derived.and_then(|derived| {
        derived
            .values
            .iter()
            .find_map(|(value_id, value)| (value_id.as_str() == id).then_some(*value))
    })
}

pub(in crate::engine) fn has_skill_proficiency(
    state: &GameState,
    skill: &crate::ContentId,
) -> bool {
    if let Some(character) = &state.character {
        character
            .proficiencies
            .get(&crate::ProficiencyDomain::Skill)
            .is_some_and(|skills| skills.contains(skill))
    } else {
        state
            .player_character
            .as_ref()
            .is_some_and(|character| character.skill_proficiencies.contains(skill))
    }
}

pub(in crate::engine) fn scene_check_skill_modifier(
    state: &GameState,
    derived: Option<&crate::DerivedCharacter>,
    ruleset_catalog: &RulesetCatalog,
    skill: Option<&crate::ContentId>,
) -> Result<i16, String> {
    let Some(skill) = skill.filter(|skill| has_skill_proficiency(state, skill)) else {
        return Ok(0);
    };
    if state.character.is_some() {
        let bonus = i32::from(scene_check_proficiency_bonus(state, derived)?);
        let default_skill_ability_modifier = ruleset_catalog
            .skills
            .iter()
            .find(|definition| &definition.id == skill)
            .and_then(|definition| derived?.ability_modifiers.get(&definition.ability).copied())
            .unwrap_or_default();
        let full_skill_modifier = derived
            .and_then(|character| character.skill_modifiers.get(skill).copied())
            .unwrap_or(default_skill_ability_modifier.saturating_add(bonus));
        let supplemental_modifier = full_skill_modifier
            .saturating_sub(default_skill_ability_modifier)
            .saturating_sub(bonus);
        return i16::try_from(bonus.saturating_add(supplemental_modifier)).map_err(|_| {
            format!("proficiency and skill modifiers for `{skill}` are out of range")
        });
    }
    scene_check_proficiency_bonus(state, derived)
}

pub(in crate::engine) fn scene_check_proficiency_bonus(
    state: &GameState,
    derived: Option<&crate::DerivedCharacter>,
) -> Result<i16, String> {
    if state.character.is_some() {
        let bonus = derived
            .and_then(|character| {
                character.values.iter().find_map(|(id, value)| {
                    (id.as_str() == "core.derived.proficiency_bonus").then_some(*value)
                })
            })
            .ok_or_else(|| "proficiency bonus is unavailable for this ability check".to_owned())?;
        return i16::try_from(bonus)
            .map_err(|_| "proficiency bonus for this ability check is out of range".to_owned());
    }

    Ok(state
        .player_character
        .as_ref()
        .map_or(0, |character| i16::from(proficiency_bonus(character.level))))
}

pub(in crate::engine) fn proficient_ability_check_d20_floor(
    state: &GameState,
    ruleset_catalog: &RulesetCatalog,
    ability: Ability,
    skill: Option<&crate::ContentId>,
) -> Option<u8> {
    skill.filter(|skill| has_skill_proficiency(state, skill))?;
    let character = state.character.as_ref()?;
    let ability_id = match ability {
        Ability::Strength => "core.ability.strength",
        Ability::Dexterity => "core.ability.dexterity",
        Ability::Constitution => "core.ability.constitution",
        Ability::Intelligence => "core.ability.intelligence",
        Ability::Wisdom => "core.ability.wisdom",
        Ability::Charisma => "core.ability.charisma",
    };
    ruleset_catalog
        .features
        .iter()
        .filter(|feature| character.features.contains(&feature.id))
        .flat_map(|feature| &feature.effects)
        .filter_map(|effect| match effect {
            crate::AtomicEffect::FloorProficientAbilityCheckD20 { abilities, minimum }
                if abilities
                    .iter()
                    .any(|configured| configured.as_str() == ability_id) =>
            {
                Some(*minimum)
            }
            _ => None,
        })
        .max()
}

pub(in crate::engine) fn scene_check_advantage(
    state: &GameState,
    check: &crate::AbilityCheckDefinition,
    ruleset_catalog: &RulesetCatalog,
) -> bool {
    if condition_check_advantage(state, ruleset_catalog, check.ability) {
        return true;
    }
    let condition_advantage = ruleset_catalog
        .condition_skill_check_advantages
        .iter()
        .any(|rule| {
            rule.ability == check.ability
                && check.skill.as_ref() == Some(&rule.skill)
                && active_timeline_conditions(state).iter().any(|active| {
                    active.target == CombatTarget::Player
                        && active.rounds_remaining > 0
                        && active.condition == rule.condition
                })
        });
    if condition_advantage {
        return true;
    }
    if check.tags.is_empty() {
        return false;
    }
    state.character.as_ref().is_some_and(|character| {
        ruleset_catalog
            .features
            .iter()
            .filter(|feature| character.features.contains(&feature.id))
            .flat_map(|feature| &feature.effects)
            .any(|effect| match effect {
                crate::AtomicEffect::GrantAbilityCheckAdvantage { ability, tags } => {
                    *ability == check.ability && tags.iter().any(|tag| check.tags.contains(tag))
                }
                crate::AtomicEffect::GrantSkillCheckAdvantage {
                    ability,
                    skills,
                    tags,
                } => {
                    ability.is_none_or(|required| required == check.ability)
                        && check
                            .skill
                            .as_ref()
                            .is_some_and(|skill| skills.contains(skill))
                        && tags.iter().any(|tag| check.tags.contains(tag))
                }
                _ => false,
            })
    })
}

pub(in crate::engine) fn scene_check_feature_modifier(
    state: &GameState,
    check: &crate::AbilityCheckDefinition,
    derived: Option<&crate::DerivedCharacter>,
    ruleset_catalog: &RulesetCatalog,
) -> Result<i16, String> {
    let Some(character) = state.character.as_ref() else {
        return Ok(0);
    };
    let proficient_skill = check
        .skill
        .as_ref()
        .filter(|skill| has_skill_proficiency(state, skill));
    let mut modifier = 0_i16;
    for effect in ruleset_catalog
        .features
        .iter()
        .filter(|feature| character.features.contains(&feature.id))
        .flat_map(|feature| &feature.effects)
    {
        match effect {
            crate::AtomicEffect::AddPassiveSkillBonus {
                ability,
                skill,
                bonus,
            } if check.tags.contains(&crate::AbilityCheckTag::Passive)
                && *ability == check.ability
                && check.skill.as_ref() == Some(skill) =>
            {
                modifier = modifier.saturating_add(*bonus);
            }
            crate::AtomicEffect::AddAbilityModifierToProficientSkillCheck {
                skill: configured_skill,
                ability,
            } if proficient_skill.is_some_and(|skill| configured_skill == skill) => {
                modifier = modifier
                    .saturating_add(configured_ability_modifier(derived, *ability)?.unwrap_or(0));
            }
            crate::AtomicEffect::AddProficiencyBonusToAbilityCheck { ability, tags }
                if *ability == check.ability && tags.iter().any(|tag| check.tags.contains(tag)) =>
            {
                modifier = modifier.saturating_add(scene_check_proficiency_bonus(state, derived)?);
            }
            _ => {}
        }
    }
    Ok(modifier)
}

pub(in crate::engine) fn intimidation_check_request(
    state: &GameState,
    ruleset: &RulesetCatalog,
) -> Result<(DiceRollRequest, u8), String> {
    let combat = state
        .combat
        .as_ref()
        .filter(|combat| combat.can_intimidate())
        .ok_or_else(|| "intimidation is unavailable".to_owned())?;
    let rule = combat
        .morale_definition()
        .and_then(|morale| morale.intimidation.as_ref())
        .ok_or_else(|| "the encounter has no intimidation rule".to_owned())?;
    if rule
        .skill
        .as_ref()
        .is_some_and(|skill| !ruleset.skills.iter().any(|entry| entry.id == *skill))
    {
        return Err("the intimidation skill is unavailable".to_owned());
    }
    let check = crate::AbilityCheckDefinition {
        ability: rule.ability,
        skill: rule.skill.clone(),
        tags: vec![crate::AbilityCheckTag::Intimidation],
        dc: rule.dc,
        stealth: None,
        mode: crate::RollMode::Normal,
        modifier: 0,
        success_target: None,
        failure_target: None,
    };
    let derived = derive_current_character(state, ruleset)?;
    let base = configured_ability_modifier(derived.as_ref(), check.ability)?.unwrap_or_else(|| {
        state.player_character.as_ref().map_or(0, |character| {
            i16::from(ability_modifier(character.abilities.get(check.ability)))
        })
    });
    let skill = scene_check_skill_modifier(state, derived.as_ref(), ruleset, check.skill.as_ref())?;
    let feature = scene_check_feature_modifier(state, &check, derived.as_ref(), ruleset)?;
    let exhaustion = exhaustion_effects_for_target(state, ruleset, CombatTarget::Player);
    let modifier = apply_exhaustion_d20_penalty(
        base.saturating_add(skill).saturating_add(feature),
        exhaustion,
    )?;
    let advantage = scene_check_advantage(state, &check, ruleset);
    let disadvantage = player_check_disadvantage(state, ruleset, &check, exhaustion);
    let mode = match (advantage, disadvantage) {
        (true, false) => crate::RollMode::Advantage,
        (false, true) => crate::RollMode::Disadvantage,
        _ => crate::RollMode::Normal,
    };
    Ok((
        DiceRollRequest {
            label: "Combat intimidation".to_owned(),
            dice: vec![DiceGroup {
                count: 1,
                sides: 20,
            }],
            modifier,
            mode,
            drop_lowest: 0,
            drop_highest: 0,
            d20_floor: proficient_ability_check_d20_floor(
                state,
                ruleset,
                check.ability,
                check.skill.as_ref(),
            ),
        },
        rule.dc,
    ))
}
