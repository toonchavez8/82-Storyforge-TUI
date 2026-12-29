use super::{
    ChaCha8Rng, CombatTarget, GameCommand, GameEvent, GameState, RulesetCatalog, RuntimeRules,
    SpellEffectApplication, can_observe_duel_opponent, condition_prevents_actions,
    foresight_combat, foresight_pool_size, handle_game_targeted_spell_command,
    hostile_spell_interruption_options, player_has_condition_tag, rejected_command,
};
use crate::ConditionTag;

pub(super) fn available(state: &GameState, ruleset: &RulesetCatalog) -> bool {
    available_for_target(state, ruleset, CombatTarget::Enemy)
}

pub(super) fn available_for_target(
    state: &GameState,
    ruleset: &RulesetCatalog,
    target: CombatTarget,
) -> bool {
    foresight_pool_size(state, ruleset).is_some()
        && !state.foresight_rolls.is_empty()
        && (target == CombatTarget::Player || can_observe_target(state, ruleset, target))
        && state.combat.as_ref().is_some_and(|combat| {
            combat.foresight_used_round != Some(combat.round)
                && combat.pending_enemy_attack.is_none()
                && (combat.pending_enemy_spell.is_none()
                    || (target == CombatTarget::Enemy
                        && hostile_spell_interruption_options(state, ruleset).is_some()))
        })
}

fn can_observe_target(state: &GameState, ruleset: &RulesetCatalog, target: CombatTarget) -> bool {
    if target == CombatTarget::Enemy {
        return can_observe_duel_opponent(state, ruleset);
    }
    let Some(combat) = state.combat.as_ref() else {
        return false;
    };
    let target_is_visible = match target {
        CombatTarget::AdditionalOpponent(id) => {
            combat
                .setup
                .additional_opponents
                .iter()
                .find(|opponent| opponent.id == id)
                .is_some_and(|opponent| opponent.targeting.visible)
                && combat
                    .additional_opponents
                    .iter()
                    .any(|opponent| opponent.id == id && opponent.hit_points > 0)
        }
        // Ally definitions do not declare independent visibility. Foresight
        // cannot be planned against them until encounter content can author it.
        CombatTarget::Enemy | CombatTarget::Player | CombatTarget::Ally(_) => false,
    };
    combat.outcome.is_none()
        && target_is_visible
        && state
            .player_character
            .as_ref()
            .is_some_and(|player| player.hp > 0)
        && !player_has_condition_tag(combat, ruleset, ConditionTag::Blinded)
        && !condition_prevents_actions(combat, CombatTarget::Player, ruleset)
        && !combat.area_blocks_sight_between(CombatTarget::Player, target)
}

pub(super) fn plan(
    state: &GameState,
    command: &GameCommand,
    runtime: &RuntimeRules<'_>,
    rng: &mut ChaCha8Rng,
) -> Vec<GameEvent> {
    let (cast, roll_index, chosen) = match command {
        GameCommand::CastSpellAtTargetWithForesight {
            spell,
            slot_level,
            character_level,
            target,
            roll_index,
        } => (
            GameCommand::CastSpellAtTarget {
                spell: spell.clone(),
                slot_level: *slot_level,
                character_level: *character_level,
                target: *target,
            },
            *roll_index,
            GameEvent::ForesightSpellCastChosen {
                spell: spell.clone(),
                slot_level: *slot_level,
                character_level: *character_level,
                target: *target,
                roll_index: *roll_index,
            },
        ),
        GameCommand::CastAdjustedSpellWithForesight { cast, roll_index } => (
            (**cast).clone(),
            *roll_index,
            GameEvent::ForesightAdjustedSpellCastChosen {
                cast: cast.clone(),
                roll_index: *roll_index,
            },
        ),
        _ => return rejected_command("the command is not a Foresight spell cast".into()),
    };
    let Some(target) = cast.foresight_cast_target() else {
        return rejected_command("the spell has no Foresight target".into());
    };
    if !available_for_target(state, runtime.ruleset, target) {
        return rejected_command("Foresight is unavailable for this spell target".into());
    }
    let Some(value) = state
        .foresight_rolls
        .get(roll_index)
        .copied()
        .filter(|value| (1..=20).contains(value))
    else {
        return rejected_command("that Foresight roll is unavailable".into());
    };
    let mut events = handle_game_targeted_spell_command(
        state,
        runtime.ruleset,
        runtime.magic,
        &cast,
        rng,
        Some((roll_index, value)),
    );
    if !events
        .iter()
        .any(|event| matches!(event, GameEvent::ForesightSpellRollUsed { .. }))
    {
        return if matches!(
            events.first(),
            Some(GameEvent::CommandRejected { .. } | GameEvent::Magic(_))
        ) {
            events
        } else {
            rejected_command("the spell did not make an eligible roll".into())
        };
    }
    events.insert(0, chosen);
    events
}

pub(super) fn apply(
    state: &mut GameState,
    events: &[GameEvent],
    event_index: usize,
    ruleset: &RulesetCatalog,
) {
    let Some(GameEvent::ForesightSpellRollUsed { index, roll }) = events.get(event_index) else {
        return;
    };
    let [die] = roll.dice.as_slice() else { return };
    let cast_roll_matches = events[..event_index].iter().any(|event| match event {
        GameEvent::TargetedSpellCast(cast) => {
            cast.applications.iter().any(|application| {
                matches!(application,
                    SpellEffectApplication::RangedSpellAttack { roll: resolved, .. }
                    | SpellEffectApplication::SavingThrow { roll: resolved, .. } if resolved == roll.as_ref())
                    || matches!(application,
                        SpellEffectApplication::HostileSpellInterruption { check_roll: Some(resolved), .. }
                        if resolved == roll)
                    || super::dispel_check_roll(application) == Some(roll.as_ref())
            })
        }
        _ => false,
    });
    if matches!(events.first(), Some(GameEvent::ForesightSpellCastChosen { roll_index, .. } | GameEvent::ForesightAdjustedSpellCastChosen { roll_index, .. }) if roll_index == index)
        && cast_roll_matches
        && foresight_pool_size(state, ruleset).is_some()
        && state.foresight_rolls.get(*index) == Some(&die.value)
        && foresight_combat::matches_roll(roll, &roll.request)
        && state
            .combat
            .as_ref()
            .is_some_and(|combat| combat.foresight_used_round != Some(combat.round))
    {
        state.foresight_rolls.remove(*index);
        if let Some(combat) = state.combat.as_mut() {
            combat.foresight_used_round = Some(combat.round);
        }
    }
}
