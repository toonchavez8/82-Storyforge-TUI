//! Resolve a basic attack from one added opponent.

use super::super::{
    ChaCha8Rng, CombatState, CombatTarget, GameEvent, GameState, RulesetCatalog,
    append_combat_damage_event, available_reaction_spells, combat_attack_roll_mode,
    duel_armor_class_with_cover, foresight_pool_size, player_base_armor_class,
    player_has_condition_tag, roll_attack_with_mode, roll_dice,
};
use super::player_hit_points;
use crate::{BattlefieldActor, DuelOpponentDefinition, OpponentId};

/// Returns true when a reaction prompt pauses this opponent's response.
pub(super) fn append_opponent_attack(
    events: &mut Vec<GameEvent>,
    state: &GameState,
    combat: &CombatState,
    definition: &DuelOpponentDefinition,
    ruleset: &RulesetCatalog,
    rng: &mut ChaCha8Rng,
) -> Result<bool, String> {
    let attacker = CombatTarget::AdditionalOpponent(definition.id);
    let target_ac = additional_attack_target_ac(state, combat, definition.id, ruleset)?;
    let mode =
        combat_attack_roll_mode(state, Some(combat), attacker, CombatTarget::Player, ruleset);
    if can_offer_additional_opponent_foresight(state, combat, definition, ruleset) {
        events.push(GameEvent::CombatAdditionalOpponentForesightOffered {
            pending: Box::new(crate::PendingAdditionalOpponentForesight {
                attacker: definition.id,
                attack_modifier: i16::from(definition.attack.attack_bonus),
                attack_mode: mode,
                target_ac,
            }),
        });
        return Ok(true);
    }
    let attack = roll_attack_with_mode(
        rng,
        &format!("{} attack", definition.name),
        i16::from(definition.attack.attack_bonus),
        mode,
    )
    .ok_or_else(|| "the additional opponent attack could not be rolled".to_owned())?;
    let hit = attack.total >= i16::from(target_ac);
    events.push(GameEvent::DiceRolled {
        roll: Box::new(attack.clone()),
    });
    if hit {
        let available_spells = available_reaction_spells(state, ruleset);
        if !available_spells.is_empty() {
            events.push(GameEvent::CombatReactionOffered {
                pending: Box::new(crate::PendingEnemyAttack {
                    roll: attack,
                    target_ac,
                    available_spells,
                    attacker_opponent: Some(definition.id),
                }),
            });
            return Ok(true);
        }
    }
    events.push(GameEvent::CombatOpponentAttackResolved {
        attacker: definition.id,
        total: attack.total,
        target_ac,
        hit,
    });
    if hit {
        let damage = roll_dice(rng, &definition.attack.damage)
            .ok_or_else(|| "the additional opponent damage could not be rolled".to_owned())?;
        let rolled_damage = i32::from(damage.total.max(0));
        events.push(GameEvent::DiceRolled {
            roll: Box::new(damage),
        });
        let current_hp = player_hit_points(events, state);
        let remaining_hp = current_hp.saturating_sub(rolled_damage).max(0);
        append_combat_damage_event(
            events,
            state,
            ruleset,
            CombatTarget::Player,
            current_hp.saturating_sub(remaining_hp),
            remaining_hp,
            rng,
        )?;
    }
    Ok(false)
}

fn can_offer_additional_opponent_foresight(
    state: &GameState,
    combat: &CombatState,
    definition: &DuelOpponentDefinition,
    ruleset: &RulesetCatalog,
) -> bool {
    foresight_pool_size(state, ruleset).is_some()
        && !state.foresight_rolls.is_empty()
        && combat.foresight_used_round != Some(combat.round)
        && definition.targeting.visible
        && !player_has_condition_tag(combat, ruleset, crate::ConditionTag::Blinded)
        && !combat.area_blocks_sight_between(
            CombatTarget::Player,
            CombatTarget::AdditionalOpponent(definition.id),
        )
}

fn additional_attack_target_ac(
    state: &GameState,
    combat: &CombatState,
    id: OpponentId,
    ruleset: &RulesetCatalog,
) -> Result<u8, String> {
    let base = player_base_armor_class(state, ruleset)?;
    duel_armor_class_with_cover(
        base,
        combat,
        ruleset,
        CombatTarget::Player,
        combat.cover_between_actors(
            &BattlefieldActor::AdditionalOpponent(id),
            &BattlefieldActor::Player,
        ),
    )
}
