//! Record character recipes and harm-ended conditions.

use super::{
    AtomicEffect, BTreeSet, CombatTarget, GameEvent, GameState, RulesetCatalog,
    conditions_after_companion_harm, conditions_after_player_harm,
};

/// Appends replayable currency and recipe events for grants made active by
/// character installation or level-up.
pub(super) fn append_character_grant_events(
    state: &GameState,
    ruleset: &RulesetCatalog,
    events: &mut Vec<GameEvent>,
) {
    let (character, grants_starting_money) = match events.as_slice() {
        [GameEvent::CharacterAggregateInstalled { character }] => {
            (Some((**character).clone()), true)
        }
        [event @ GameEvent::CharacterLeveledUp { .. }] => {
            let mut projected = state.clone();
            let character = if crate::level_up::apply_level_up_event(&mut projected, event, ruleset)
            {
                projected.character
            } else {
                None
            };
            (character, false)
        }
        _ => (None, false),
    };
    let Some(character) = character else {
        return;
    };

    if grants_starting_money
        && character.starting_money != crate::Money::ZERO
        && let Ok(current) = state.money.checked_add(character.starting_money)
    {
        events.push(GameEvent::CharacterStartingMoneyGranted {
            amount: character.starting_money,
            previous: state.money,
            current,
        });
    }

    let mut learned_recipes = BTreeSet::new();
    for option in ruleset.options.iter().filter(|option| {
        character
            .selections
            .values()
            .flatten()
            .any(|selected| selected == &option.id)
    }) {
        learned_recipes.extend(option.effects.iter().filter_map(|effect| match effect {
            AtomicEffect::LearnRecipe(recipe) => Some(recipe.clone()),
            _ => None,
        }));
    }
    for feature in ruleset
        .features
        .iter()
        .filter(|feature| character.features.contains(&feature.id))
    {
        learned_recipes.extend(feature.effects.iter().filter_map(|effect| match effect {
            AtomicEffect::LearnRecipe(recipe) => Some(recipe.clone()),
            _ => None,
        }));
    }

    events.extend(
        learned_recipes
            .into_iter()
            .filter(|recipe| !state.known_recipes.contains(recipe))
            .map(|recipe| GameEvent::RecipeLearned { recipe }),
    );
}

pub(super) fn append_harm_ended_condition_events(
    state: &GameState,
    ruleset: &RulesetCatalog,
    events: &mut Vec<GameEvent>,
) {
    let Some(combat) = state.combat.as_ref() else {
        return;
    };
    if let Some(damage_index) = events.iter().rposition(|event| {
        matches!(
            event,
            GameEvent::CombatDamageApplied { target, amount, .. }
                if *amount > 0 && matches!(target, CombatTarget::Enemy | CombatTarget::AdditionalOpponent(_))
        )
    }) {
        let previous_conditions = combat.conditions.clone();
        let mut current_conditions = previous_conditions.clone();
        for target in events.iter().filter_map(|event| match event {
            GameEvent::CombatDamageApplied { target, amount, .. }
                if *amount > 0
                    && matches!(
                        target,
                        CombatTarget::Enemy | CombatTarget::AdditionalOpponent(_)
                    ) =>
            {
                Some(*target)
            }
            _ => None,
        }) {
            current_conditions =
                conditions_after_player_harm(&current_conditions, ruleset, &combat.setup, target);
        }
        if current_conditions != previous_conditions {
            events.insert(
                damage_index + 1,
                GameEvent::CombatConditionsEndedByDamage {
                    previous_conditions,
                    current_conditions,
                },
            );
        }
    }

    // Companion strikes carry their HP snapshots instead of a separate damage
    // event, so derive this transition from the validated turn event.
    if let Some((turn_index, companion, damage)) =
        events.iter().enumerate().find_map(|(index, event)| {
            let GameEvent::Companion(companion_event) = event else {
                return None;
            };
            let crate::CompanionEvent::TurnResolved(turn) = companion_event.as_ref() else {
                return None;
            };
            (turn.action == crate::CompanionAction::Strike && turn.current_hp < turn.previous_hp)
                .then(|| {
                    (
                        index,
                        turn.actor.clone(),
                        turn.previous_hp.saturating_sub(turn.current_hp),
                    )
                })
        })
    {
        let target = CombatTarget::Enemy;
        let previous_conditions = combat.conditions.clone();
        let current_conditions =
            conditions_after_companion_harm(&previous_conditions, ruleset, &combat.setup, target);
        if current_conditions != previous_conditions {
            events.insert(
                turn_index + 1,
                GameEvent::CombatConditionsEndedByCompanionDamage {
                    companion,
                    target,
                    damage,
                    previous_conditions,
                    current_conditions,
                },
            );
        }
    }
}
