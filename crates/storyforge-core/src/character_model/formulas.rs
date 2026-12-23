//! Evaluate typed formulas and detect recursive derived values.

use super::{CharacterAggregate, content_id};
use crate::{CharacterError, ContentId, RuleFormula, RuleValue, RulesetCatalog};
use std::collections::BTreeMap;

pub(super) fn evaluate_named(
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

pub(super) fn evaluate_formula(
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

pub(crate) fn evaluate_rule_formula(
    formula: &RuleFormula,
    character: &CharacterAggregate,
    catalog: &RulesetCatalog,
) -> Result<i32, CharacterError> {
    evaluate_formula(formula, character, catalog)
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
        RuleFormula::ClassLevelTable(class_id, values) => {
            let Some(level) = character
                .classes
                .iter()
                .find(|class| &class.class_id == class_id)
                .map(|class| class.level)
            else {
                return Ok(0);
            };
            values
                .get(usize::from(level.saturating_sub(1)))
                .copied()
                .ok_or_else(|| CharacterError::MissingClassTableValue {
                    class_id: class_id.clone(),
                    level,
                })
        }
        RuleFormula::ClassHitPoints(class_id) => class_hit_points(character, catalog, class_id),
        RuleFormula::ClassMagicProgression(class_id, value) => {
            let Some(class_level) = character
                .classes
                .iter()
                .find(|class| &class.class_id == class_id)
                .map(|class| class.level)
            else {
                return Ok(0);
            };
            let profile = catalog
                .magic_profiles
                .iter()
                .find(|profile| &profile.class_id == class_id)
                .ok_or_else(|| CharacterError::MissingRuleReference(class_id.clone()))?;
            let progression = profile.progression_at(class_level).ok_or_else(|| {
                CharacterError::MissingClassMagicProgression {
                    class_id: class_id.clone(),
                    level: class_level,
                }
            })?;
            let value = match value {
                crate::ClassMagicValue::CantripsKnown => progression.cantrips_known,
                crate::ClassMagicValue::SpellsKnown => progression.spells_known,
                crate::ClassMagicValue::SorceryPoints => progression.sorcery_points,
                crate::ClassMagicValue::MetamagicOptions => progression.metamagic_options,
            };
            Ok(i32::from(value))
        }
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
        RuleFormula::HalfRoundedDown(child) => {
            Ok(evaluate_formula_inner(child, character, catalog, cache, active)?.div_euclid(2))
        }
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

pub(super) fn evaluate_modifiers(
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

pub(super) fn class_hit_points(
    character: &CharacterAggregate,
    catalog: &RulesetCatalog,
    class_id: &ContentId,
) -> Result<i32, CharacterError> {
    let Some(class) = character
        .classes
        .iter()
        .find(|level| &level.class_id == class_id)
    else {
        return Ok(0);
    };
    let definition = catalog
        .classes
        .iter()
        .find(|class| &class.id == class_id)
        .ok_or_else(|| CharacterError::MissingRuleReference(class_id.clone()))?;
    let ability = definition
        .hit_point_ability
        .as_ref()
        .ok_or_else(|| CharacterError::MissingHitPointProgression(class_id.clone()))?;
    let modifier = ability_modifier_value(character, ability);
    let fixed = i32::from(definition.hit_die / 2 + 1);
    let rolls = character.hit_point_rolls.get(class_id);
    // Only the character's first class receives the maximum at level one.
    let first_character_class = character
        .classes
        .first()
        .is_some_and(|first| first.class_id == *class_id);
    let first_roll_level = if first_character_class { 2 } else { 1 };
    if rolls.is_some_and(|rolls| {
        rolls.iter().any(|(level, roll)| {
            !(first_roll_level..=class.level).contains(level)
                || *roll == 0
                || u16::from(*roll) > definition.hit_die
        })
    }) {
        return Err(CharacterError::InvalidHitPointRoll(class_id.clone()));
    }
    Ok((1..=class.level)
        .map(|level| {
            let die = if first_character_class && level == 1 {
                i32::from(definition.hit_die)
            } else {
                rolls
                    .and_then(|rolls| rolls.get(&level))
                    .map_or(fixed, |roll| i32::from(*roll))
            };
            (die + modifier).max(1)
        })
        .sum())
}

pub(super) fn ability_modifier_value(character: &CharacterAggregate, ability: &ContentId) -> i32 {
    character
        .abilities
        .get(ability)
        .map_or(0, |score| i32::from(score.saturating_sub(10).div_euclid(2)))
}

pub(super) fn common_derived_ids(character: &CharacterAggregate) -> Vec<ContentId> {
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
