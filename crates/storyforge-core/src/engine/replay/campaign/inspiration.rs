//! Replay for Heroic Inspiration and Foresight event batches.

use super::super::super::{
    GameCommand, GameEvent, GameState, RuntimeRules, foresight_combat, heroic_inspiration,
    potion_deconstruction,
};
use super::super::{apply_foresight_event, replay_command_batch, replay_craft_inspiration};
use crate::RulesetCatalog;

pub(super) enum Step {
    /// No event in this module owns the current batch entry.
    Unhandled,
    /// This module validated and applied a batch beginning at the current index.
    Applied(usize),
    /// The event matched this module, but its recorded batch was invalid.
    Invalid,
}

/// Replays the two event families handled by this focused module.
pub(super) fn replay(
    state: &mut GameState,
    events: &[GameEvent],
    index: usize,
    runtime_rules: &RuntimeRules<'_>,
    ruleset_catalog: &RulesetCatalog,
) -> Step {
    match replay_heroic_inspiration(state, events, index, runtime_rules) {
        Step::Unhandled => replay_foresight(state, events, index, runtime_rules, ruleset_catalog),
        result => result,
    }
}

/// Replays checks and activities that spend Heroic Inspiration.
fn replay_heroic_inspiration(
    state: &mut GameState,
    events: &[GameEvent],
    index: usize,
    runtime_rules: &RuntimeRules<'_>,
) -> Step {
    if matches!(
        events.get(index),
        Some(GameEvent::PotionHeroicInspirationChosen { .. })
    ) {
        let Some(count) =
            potion_deconstruction::replay_inspiration(state, events, index, runtime_rules)
        else {
            return Step::Invalid;
        };
        return Step::Applied(count);
    }
    if matches!(
        events.get(index),
        Some(GameEvent::CraftHeroicInspirationChosen { .. })
    ) {
        let Some(count) = replay_craft_inspiration(state, events, index, runtime_rules) else {
            return Step::Invalid;
        };
        return Step::Applied(count);
    }
    if matches!(
        events.get(index),
        Some(GameEvent::ExamHeroicInspirationChosen { .. })
    ) {
        let Some(count) = heroic_inspiration::replay_exam(state, events, index, runtime_rules)
        else {
            return Step::Invalid;
        };
        return Step::Applied(count);
    }
    if matches!(
        events.get(index),
        Some(GameEvent::CipherHeroicInspirationChosen { .. })
    ) {
        let Some(count) = heroic_inspiration::replay_cipher(state, events, index, runtime_rules)
        else {
            return Step::Invalid;
        };
        return Step::Applied(count);
    }
    if matches!(
        events.get(index),
        Some(GameEvent::InvestigationHeroicInspirationChosen { .. })
    ) {
        let Some(count) =
            heroic_inspiration::replay_investigation(state, events, index, runtime_rules)
        else {
            return Step::Invalid;
        };
        return Step::Applied(count);
    }
    if matches!(
        events.get(index),
        Some(GameEvent::SceneHeroicInspirationChosen { .. })
    ) {
        let Some(count) = heroic_inspiration::replay(state, events, index, runtime_rules) else {
            return Step::Invalid;
        };
        return Step::Applied(count);
    }
    Step::Unhandled
}

/// Replays stored Foresight selections and roll replacement events.
fn replay_foresight(
    state: &mut GameState,
    events: &[GameEvent],
    index: usize,
    runtime_rules: &RuntimeRules<'_>,
    ruleset_catalog: &RulesetCatalog,
) -> Step {
    if let Some(GameEvent::ForesightAdjustedSpellCastChosen { cast, roll_index }) =
        events.get(index)
    {
        let command = GameCommand::CastAdjustedSpellWithForesight {
            cast: cast.clone(),
            roll_index: *roll_index,
        };
        let Some(count) = replay_command_batch(state, events, index, runtime_rules, &command)
        else {
            return Step::Invalid;
        };
        return Step::Applied(count);
    }
    if let Some(GameEvent::ForesightSpellCastChosen {
        spell,
        slot_level,
        character_level,
        target,
        roll_index,
    }) = events.get(index)
    {
        let command = GameCommand::CastSpellAtTargetWithForesight {
            spell: spell.clone(),
            slot_level: *slot_level,
            character_level: *character_level,
            target: *target,
            roll_index: *roll_index,
        };
        let Some(count) = replay_command_batch(state, events, index, runtime_rules, &command)
        else {
            return Step::Invalid;
        };
        return Step::Applied(count);
    }
    if matches!(
        events.get(index),
        Some(GameEvent::ForesightSpellRollUsed { .. })
    ) {
        return Step::Invalid;
    }
    if let Some(
        GameEvent::ForesightCombatActionChosen { action, roll_index }
        | GameEvent::ForesightOpponentCheckChosen { action, roll_index },
    ) = events.get(index)
    {
        let Some(count) = foresight_combat::replay(
            state,
            events,
            index,
            runtime_rules,
            *action,
            *roll_index,
            matches!(
                events.get(index),
                Some(GameEvent::ForesightOpponentCheckChosen { .. })
            ),
        ) else {
            return Step::Invalid;
        };
        return Step::Applied(count);
    }
    if let Some(GameEvent::ForesightAdditionalOpponentAttackChosen { roll_index, .. }) =
        events.get(index)
    {
        let command = GameCommand::UseAdditionalOpponentAttackForesight {
            roll_index: *roll_index,
        };
        let Some(count) = replay_command_batch(state, events, index, runtime_rules, &command)
        else {
            return Step::Invalid;
        };
        return Step::Applied(count);
    }
    if let Some(GameEvent::ForesightAdditionalOpponentConditionSaveChosen { roll_index, .. }) =
        events.get(index)
    {
        let command = GameCommand::UseAdditionalOpponentConditionSaveForesight {
            roll_index: *roll_index,
        };
        let Some(count) = replay_command_batch(state, events, index, runtime_rules, &command)
        else {
            return Step::Invalid;
        };
        return Step::Applied(count);
    }
    if matches!(
        events.get(index),
        Some(GameEvent::ForesightCombatRollUsed { .. })
    ) {
        return Step::Invalid;
    }
    if matches!(
        events.get(index),
        Some(GameEvent::ForesightRefreshed { .. } | GameEvent::ForesightRollUsed { .. })
    ) {
        apply_foresight_event(state, events, index, ruleset_catalog);
        return Step::Applied(1);
    }
    Step::Unhandled
}
