//! Resolve condition saves and action restrictions.

use super::{
    ChaCha8Rng, CombatCondition, CombatState, CombatTarget, ConditionSaveSchedule, GameEvent,
    GameState, RulesetCatalog, active_condition_definitions, append_condition_saves_with_limit,
    condition_has_tag,
};

pub(super) fn append_condition_saves(
    events: Vec<GameEvent>,
    state: &GameState,
    conditions: Vec<CombatCondition>,
    target: CombatTarget,
    timing: crate::ConditionSaveTiming,
    ruleset_catalog: &RulesetCatalog,
    rng: &mut ChaCha8Rng,
) -> Result<Vec<GameEvent>, String> {
    append_condition_saves_with_limit(
        events,
        state,
        conditions,
        ConditionSaveSchedule {
            target,
            timing,
            max_saves: None,
        },
        ruleset_catalog,
        rng,
    )
}

pub(crate) fn condition_prevents_actions(
    combat: &CombatState,
    target: CombatTarget,
    ruleset_catalog: &RulesetCatalog,
) -> bool {
    combat.conditions.iter().any(|active| {
        active.target == target
            && active.rounds_remaining > 0
            && ruleset_catalog.conditions.iter().any(|definition| {
                definition.id == active.condition
                    && (definition.prevents_actions
                        || (matches!(
                            target,
                            CombatTarget::Enemy | CombatTarget::AdditionalOpponent(_)
                        ) && definition.prevents_hostile_actions))
            })
    })
}

pub(super) fn player_can_react(combat: &CombatState, ruleset: &RulesetCatalog) -> bool {
    !combat.player_reaction_used
        && !condition_prevents_actions(combat, CombatTarget::Player, ruleset)
        && !combat.conditions.iter().any(|active| {
            active.target == CombatTarget::Player
                && active.rounds_remaining > 0
                && condition_has_tag(
                    ruleset,
                    &active.condition,
                    crate::ConditionTag::PreventsReactions,
                )
        })
}

pub(super) fn bonus_action_excludes_action(combat: &CombatState, ruleset: &RulesetCatalog) -> bool {
    combat.bonus_action_used
        && active_condition_definitions(&combat.conditions, ruleset, CombatTarget::Player).any(
            |condition| {
                condition
                    .tags
                    .contains(&crate::ConditionTag::ActionOrBonusAction)
            },
        )
}

pub(super) fn player_has_condition_tag(
    combat: &CombatState,
    ruleset: &RulesetCatalog,
    tag: crate::ConditionTag,
) -> bool {
    active_condition_definitions(&combat.conditions, ruleset, CombatTarget::Player)
        .any(|condition| condition.tags.contains(&tag))
}
