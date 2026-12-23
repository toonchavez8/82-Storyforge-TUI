//! Resolve condition dice on skill checks and verify Foresight results.

use super::{
    Ability, ChaCha8Rng, CombatTarget, ContentId, DiceGroup, DiceRoll, DiceRollRequest, GameState,
    RulesetCatalog, active_timeline_conditions, rng_from_state, roll_dice,
};

/// Build the check d20 followed by any active condition dice.
pub(super) fn scene_check_dice(
    state: &GameState,
    catalog: &RulesetCatalog,
    check: &crate::AbilityCheckDefinition,
) -> Vec<DiceGroup> {
    std::iter::once(DiceGroup {
        count: 1,
        sides: 20,
    })
    .chain(scene_check_bonus_dice(
        state,
        catalog,
        check.ability,
        check.skill.as_ref(),
    ))
    .collect()
}

/// Each active condition contributes its configured die once to a matching check.
pub(super) fn scene_check_bonus_dice(
    state: &GameState,
    catalog: &RulesetCatalog,
    ability: Ability,
    skill: Option<&ContentId>,
) -> Vec<DiceGroup> {
    let Some(skill) = skill else {
        return Vec::new();
    };
    catalog
        .condition_skill_check_bonuses
        .iter()
        .filter(|rule| {
            rule.ability == ability
                && rule.skill == *skill
                && active_timeline_conditions(state).iter().any(|active| {
                    active.target == CombatTarget::Player
                        && active.rounds_remaining > 0
                        && active.condition == rule.condition
                })
        })
        .map(|rule| DiceGroup {
            count: 1,
            sides: rule.die_sides,
        })
        .collect()
}

/// Add the ordinary bonus dice after a stored Foresight d20 replaces the roll.
pub(super) fn append_foresight_scene_bonus(
    roll: &mut DiceRoll,
    rng: &mut ChaCha8Rng,
) -> Option<()> {
    let bonus = roll.request.dice.get(1..)?;
    if bonus.is_empty() {
        return Some(());
    }
    let request = DiceRollRequest {
        label: roll.request.label.clone(),
        dice: bonus.to_vec(),
        modifier: 0,
        mode: crate::RollMode::Normal,
        drop_lowest: 0,
        drop_highest: 0,
        d20_floor: None,
    };
    let bonus = roll_dice(rng, &request)?;
    roll.total = roll.total.checked_add(bonus.total)?;
    roll.dice.extend(bonus.dice);
    Some(())
}

/// Verify bonus dice accompanying a stored d20 before advancing the replay stream.
pub(super) fn foresight_scene_bonus_count(
    state: &GameState,
    catalog: &RulesetCatalog,
    ability: Ability,
    roll: &DiceRoll,
    value: u8,
) -> Option<u64> {
    let first = roll.dice.first()?;
    if first.sides != 20 || first.value != value || !first.kept {
        return None;
    }
    if roll.request.mode != crate::RollMode::Normal
        || roll.request.d20_floor.is_some()
        || roll.request.drop_lowest != 0
        || roll.request.drop_highest != 0
        || roll.request.dice.first()
            != Some(&DiceGroup {
                count: 1,
                sides: 20,
            })
    {
        return None;
    }
    let bonus = roll.request.dice.get(1..)?;
    if bonus.is_empty() {
        return (roll.dice.len() == 1
            && roll.total == i16::from(value).checked_add(roll.request.modifier)?)
        .then_some(0);
    }
    let configured = catalog
        .skills
        .iter()
        .any(|skill| scene_check_bonus_dice(state, catalog, ability, Some(&skill.id)) == bonus);
    if !configured {
        return None;
    }
    let mut expected = DiceRoll {
        request: roll.request.clone(),
        dice: vec![first.clone()],
        total: i16::from(value).checked_add(roll.request.modifier)?,
    };
    append_foresight_scene_bonus(&mut expected, &mut rng_from_state(state))?;
    (expected == *roll).then(|| u64::try_from(roll.dice.len() - 1).ok())?
}

#[cfg(test)]
mod tests;
