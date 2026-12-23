//! Track and validate pending saving-throw penalties.

use super::{
    ChaCha8Rng, CombatCondition, CombatTarget, DiceGroup, DiceRoll, DiceRollRequest, GameState,
    RulesetCatalog, combat_conditions, roll_dice,
};

pub(super) fn pending_saving_throw_penalty(
    conditions: &[CombatCondition],
    ruleset: &RulesetCatalog,
    target: CombatTarget,
) -> Option<(crate::ContentId, u8)> {
    conditions.iter().find_map(|active| {
        if active.target != target || active.rounds_remaining == 0 {
            return None;
        }
        let definition = ruleset
            .conditions
            .iter()
            .find(|definition| definition.id == active.condition)?;
        definition.tags.iter().find_map(|tag| match tag {
            crate::ConditionTag::SavingThrowPenaltyDie { sides } => {
                Some((active.condition.clone(), *sides))
            }
            _ => None,
        })
    })
}

pub(super) fn roll_saving_throw_penalty(
    rng: &mut ChaCha8Rng,
    label: &str,
    sides: u8,
) -> Result<DiceRoll, String> {
    roll_dice(
        rng,
        &DiceRollRequest {
            label: label.to_owned(),
            dice: vec![DiceGroup { count: 1, sides }],
            modifier: 0,
            mode: crate::RollMode::Normal,
            drop_lowest: 0,
            drop_highest: 0,
            d20_floor: None,
        },
    )
    .ok_or_else(|| "the saving throw penalty die could not be rolled".to_owned())
}

pub(super) fn validate_saving_throw_penalty_roll(
    conditions: &[CombatCondition],
    ruleset: &RulesetCatalog,
    target: CombatTarget,
    penalty_roll: Option<&DiceRoll>,
) -> Result<(Option<crate::ContentId>, i16), String> {
    match (
        pending_saving_throw_penalty(conditions, ruleset, target),
        penalty_roll,
    ) {
        (None, None) => Ok((None, 0)),
        (Some((condition, sides)), Some(roll)) => {
            let valid_roll = roll.request.dice == [DiceGroup { count: 1, sides }]
                && roll.request.modifier == 0
                && roll.request.mode == crate::RollMode::Normal
                && roll.request.drop_lowest == 0
                && roll.request.drop_highest == 0
                && roll.request.d20_floor.is_none()
                && matches!(
                    roll.dice.as_slice(),
                    [die] if die.sides == sides
                        && (1..=sides).contains(&die.value)
                        && die.kept
                        && roll.total == i16::from(die.value)
                );
            if !valid_roll {
                return Err(
                    "saving throw penalty roll does not match the active condition".to_owned(),
                );
            }
            Ok((Some(condition), roll.total))
        }
        (Some(_), None) => Err("saving throw is missing its active condition penalty".to_owned()),
        (None, Some(_)) => Err("saving throw has a penalty without an active condition".to_owned()),
    }
}

pub(super) fn consume_saving_throw_penalty(
    state: &mut GameState,
    target: CombatTarget,
    condition: &crate::ContentId,
) {
    if let Some(combat) = state.combat.as_mut() {
        combat
            .conditions
            .retain(|active| active.target != target || active.condition != *condition);
    }
}

pub(super) fn mark_saving_throw_penalty_spent(
    conditions: &mut [CombatCondition],
    target: CombatTarget,
    condition: &crate::ContentId,
) {
    if let Some(active) = conditions
        .iter_mut()
        .find(|active| active.target == target && active.condition == *condition)
    {
        active.rounds_remaining = 0;
    }
}

pub(super) fn active_condition_definitions<'a>(
    conditions: &'a [CombatCondition],
    ruleset: &'a RulesetCatalog,
    target: CombatTarget,
) -> impl Iterator<Item = &'a crate::ConditionDefinition> {
    conditions
        .iter()
        .filter(move |active| active.target == target && active.rounds_remaining > 0)
        .filter_map(|active| {
            ruleset
                .conditions
                .iter()
                .find(|def| def.id == active.condition)
        })
}

pub(super) fn saving_throw_damage_outcome(
    state: &GameState,
    ruleset: &RulesetCatalog,
    target: CombatTarget,
    ability: &crate::ContentId,
    success: bool,
    half_damage_on_success: bool,
) -> crate::SaveDamageOutcome {
    let ordinary_outcome = if success && half_damage_on_success {
        crate::SaveDamageOutcome::Half
    } else {
        crate::SaveDamageOutcome::Full
    };
    active_condition_definitions(combat_conditions(state), ruleset, target)
        .filter_map(|condition| condition.saving_throw_damage_adjustment.as_ref())
        .filter(|adjustment| adjustment.abilities.contains(ability))
        .map(|adjustment| {
            if success {
                adjustment.on_success
            } else {
                adjustment.on_failure
            }
        })
        .fold(ordinary_outcome, |current, candidate| {
            if save_damage_outcome_rank(candidate) > save_damage_outcome_rank(current) {
                candidate
            } else {
                current
            }
        })
}

pub(super) const fn save_damage_outcome_rank(outcome: crate::SaveDamageOutcome) -> u8 {
    match outcome {
        crate::SaveDamageOutcome::Full => 0,
        crate::SaveDamageOutcome::Half => 1,
        crate::SaveDamageOutcome::Prevented => 2,
    }
}
