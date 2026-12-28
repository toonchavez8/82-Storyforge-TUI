//! Resume a paused attack owned by an added opponent.

use super::super::{
    ChaCha8Rng, CombatOutcome, CombatTarget, GameEvent, GameState, RulesetCatalog,
    append_combat_damage_event, append_combat_end, append_condition_turn_end, attack_hits,
    event_batch_downed_target, roll_dice,
};
use crate::PendingEnemyAttack;

pub(crate) fn append_pending_additional_opponent_attack_resolution(
    mut events: Vec<GameEvent>,
    state: &GameState,
    pending: &PendingEnemyAttack,
    ruleset: &RulesetCatalog,
    rng: &mut ChaCha8Rng,
) -> Result<Vec<GameEvent>, String> {
    let combat = state
        .combat
        .as_ref()
        .ok_or_else(|| "the pending enemy attack has no active duel".to_owned())?;
    let attacker = pending
        .attacker_opponent
        .ok_or_else(|| "the pending attack has no stable opponent identity".to_owned())?;
    let definition = combat
        .setup
        .additional_opponents
        .iter()
        .find(|definition| definition.id == attacker)
        .ok_or_else(|| "the pending attacker is not in the encounter roster".to_owned())?;
    let player = state
        .player_character
        .as_ref()
        .ok_or_else(|| "the pending enemy attack has no player character".to_owned())?;
    let hit = attack_hits(&pending.roll, pending.target_ac);
    events.push(GameEvent::CombatOpponentAttackResolved {
        attacker,
        total: pending.roll.total,
        target_ac: pending.target_ac,
        hit,
    });
    if hit {
        let damage = roll_dice(rng, &definition.attack.damage)
            .ok_or_else(|| "the additional opponent damage could not be rolled".to_owned())?;
        let rolled_damage = i32::from(damage.total.max(0));
        events.push(GameEvent::DiceRolled {
            roll: Box::new(damage),
        });
        let remaining_hp = player.hp.saturating_sub(rolled_damage).max(0);
        append_combat_damage_event(
            &mut events,
            state,
            ruleset,
            CombatTarget::Player,
            player.hp.saturating_sub(remaining_hp),
            remaining_hp,
            rng,
        )?;
        if remaining_hp == 0 {
            return Ok(append_combat_end(
                events,
                combat,
                CombatOutcome::Defeat,
                state,
            ));
        }
    }
    if event_batch_downed_target(&events, CombatTarget::Player) {
        return Ok(append_combat_end(
            events,
            combat,
            CombatOutcome::Defeat,
            state,
        ));
    }
    let (events, ended) = append_condition_turn_end(
        events,
        state,
        combat,
        CombatTarget::AdditionalOpponent(attacker),
        ruleset,
        rng,
    )?;
    if ended {
        return Ok(events);
    }
    super::append_additional_opponent_responses(events, state, combat, ruleset, rng, Some(attacker))
}
