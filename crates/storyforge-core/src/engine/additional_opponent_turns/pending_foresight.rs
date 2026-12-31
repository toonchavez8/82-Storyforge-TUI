//! Resolve an added opponent's attack after the player makes a Foresight choice.

use super::super::{
    ChaCha8Rng, CombatTarget, GameEvent, GameState, RulesetCatalog,
    append_pending_additional_opponent_attack_resolution, attack_hits, available_reaction_spells,
    foresight_combat, foresight_pool_size, player_has_condition_tag, rejected_command,
    roll_attack_with_mode,
};
use crate::PendingEnemyAttack;

/// Resolves the saved attack prompt with either a chosen pool result or a normal roll.
pub(crate) fn resolve_pending_additional_opponent_attack_foresight(
    state: &GameState,
    roll_index: Option<usize>,
    ruleset: &RulesetCatalog,
    rng: &mut ChaCha8Rng,
) -> Vec<GameEvent> {
    let Some(pending) = state
        .combat
        .as_ref()
        .and_then(|combat| combat.pending_additional_opponent_foresight.as_ref())
    else {
        return rejected_command("there is no pending added-opponent Foresight choice".into());
    };
    let Some(combat) = state.combat.as_ref() else {
        return rejected_command("the pending attack has no active duel".into());
    };
    let Some(definition) = combat
        .setup
        .additional_opponents
        .iter()
        .find(|definition| definition.id == pending.attacker)
    else {
        return rejected_command("the pending attacker is not in the encounter roster".into());
    };
    if !definition.targeting.visible
        || player_has_condition_tag(combat, ruleset, crate::ConditionTag::Blinded)
        || combat.area_blocks_sight_between(
            CombatTarget::Player,
            CombatTarget::AdditionalOpponent(pending.attacker),
        )
    {
        return rejected_command("the added opponent is no longer visible for Foresight".into());
    }

    let label = format!("{} attack", definition.name);
    let (attack, roll_event) = if let Some(index) = roll_index {
        if foresight_pool_size(state, ruleset).is_none()
            || combat.foresight_used_round == Some(combat.round)
        {
            return rejected_command("Foresight is unavailable for this attack".into());
        }
        let Some(value) = state.foresight_rolls.get(index).copied() else {
            return rejected_command("that Foresight roll is unavailable".into());
        };
        let Some((roll, event)) = foresight_combat::roll(
            rng,
            &label,
            pending.attack_modifier,
            pending.attack_mode,
            Some((index, value)),
        ) else {
            return rejected_command(
                "the selected Foresight roll could not replace this attack".into(),
            );
        };
        (roll, event)
    } else {
        let Some(roll) =
            roll_attack_with_mode(rng, &label, pending.attack_modifier, pending.attack_mode)
        else {
            return rejected_command("the added opponent attack could not be rolled".into());
        };
        let event = GameEvent::DiceRolled {
            roll: Box::new(roll.clone()),
        };
        (roll, event)
    };

    let mut events = Vec::with_capacity(5);
    if let Some(roll_index) = roll_index {
        events.push(GameEvent::ForesightAdditionalOpponentAttackChosen {
            attacker: pending.attacker,
            roll_index,
        });
    } else {
        // Declining the optional choice is recorded so replay consumes the same
        // random stream and clears the serialized pre-roll prompt.
        events.push(GameEvent::CombatReactionDeclined);
    }
    events.push(roll_event);

    let available_spells = available_reaction_spells(state, ruleset);
    if attack_hits(&attack, pending.target_ac) && !available_spells.is_empty() {
        events.push(GameEvent::CombatReactionOffered {
            pending: Box::new(PendingEnemyAttack {
                roll: attack,
                target_ac: pending.target_ac,
                available_spells,
                attacker_opponent: Some(pending.attacker),
            }),
        });
        return events;
    }

    let resolved_attack = PendingEnemyAttack {
        roll: attack,
        target_ac: pending.target_ac,
        available_spells: Vec::new(),
        attacker_opponent: Some(pending.attacker),
    };
    append_pending_additional_opponent_attack_resolution(
        events,
        state,
        &resolved_attack,
        ruleset,
        rng,
    )
    .unwrap_or_else(rejected_command)
}
