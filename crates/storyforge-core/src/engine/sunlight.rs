//! Resolve sunlight damage at the start of turns.

use super::{
    AtomicEffect, ChaCha8Rng, CombatOutcome, CombatTarget, GameEvent, GameState, RulesetCatalog,
    RuntimeRules, append_combat_end, apply_combat_damage,
    apply_events_with_magic_rules_and_shop_locations, rng_from_state, roll_concentration_save,
};

pub(super) fn sunlight_damage_amount(state: &GameState, ruleset: &RulesetCatalog) -> i32 {
    let Some(character) = &state.character else {
        return 0;
    };
    ruleset
        .features
        .iter()
        .filter(|feature| character.features.contains(&feature.id))
        .flat_map(|feature| &feature.effects)
        .filter_map(|effect| match effect {
            AtomicEffect::DamageAtTurnStartInDirectSunlight { amount } => Some(i32::from(*amount)),
            _ => None,
        })
        .fold(0, i32::saturating_add)
}

pub(super) fn sunlight_turn_started(events: &[GameEvent]) -> Option<u32> {
    events
        .iter()
        .rev()
        .find_map(|event| match event {
            GameEvent::CombatRoundAdvanced { round } => Some(*round),
            GameEvent::CombatActionDeclared { .. }
            | GameEvent::CombatSunlightDamageApplied { .. }
            | GameEvent::CombatEnded { .. } => Some(0),
            GameEvent::CombatStarted { combat } => {
                let surprise_prevented = events.iter().any(|event| {
                    matches!(
                        event,
                        GameEvent::CombatOpeningSurpriseResolved { prevented: true }
                    )
                });
                Some(if !combat.setup.player_surprised || surprise_prevented {
                    combat.round
                } else {
                    0
                })
            }
            _ => None,
        })
        .filter(|round| *round > 0)
}

pub(super) fn apply_sunlight_damage_event(
    state: &mut GameState,
    events: &[GameEvent],
    index: usize,
    ruleset: &RulesetCatalog,
) {
    let Some(GameEvent::CombatSunlightDamageApplied {
        round,
        amount,
        remaining_hp,
        concentration_save,
    }) = events.get(index)
    else {
        return;
    };
    let valid_turn = sunlight_turn_started(&events[..index]) == Some(*round)
        && state.combat.as_ref().is_some_and(|combat| {
            combat.round == *round
                && combat.outcome.is_none()
                && combat.last_sunlight_damage_round != Some(*round)
                && combat.in_direct_sunlight(&crate::BattlefieldActor::Player)
        });
    let valid_hp = state.player_character.as_ref().is_some_and(|player| {
        player.hp > 0
            && *amount > 0
            && *amount == sunlight_damage_amount(state, ruleset).min(player.hp)
            && *remaining_hp == player.hp - *amount
    });
    if valid_turn && valid_hp {
        let expected_save = roll_concentration_save(
            state,
            ruleset,
            CombatTarget::Player,
            *amount,
            *remaining_hp,
            &mut rng_from_state(state),
        );
        if expected_save.is_ok_and(|expected| expected == *concentration_save)
            && apply_combat_damage(
                state,
                ruleset,
                CombatTarget::Player,
                *amount,
                *remaining_hp,
                concentration_save.as_deref(),
            )
            .is_ok()
            && let Some(combat) = state.combat.as_mut()
        {
            combat.last_sunlight_damage_round = Some(*round);
        }
    }
}

pub(super) fn append_sunlight_turn_start(
    events: &mut Vec<GameEvent>,
    state: &GameState,
    rules: &RuntimeRules<'_>,
    rng: &mut ChaCha8Rng,
) -> Result<(), String> {
    let Some(round) = sunlight_turn_started(events) else {
        return Ok(());
    };
    let damage = sunlight_damage_amount(state, rules.ruleset);
    if damage == 0
        || events.iter().any(|event| {
            matches!(
                event,
                GameEvent::CombatSunlightDamageApplied { .. } | GameEvent::CombatEnded { .. }
            )
        })
    {
        return Ok(());
    }
    // Earlier events may change positions, hit points, or concentration in this turn.
    let mut projected = state.clone();
    apply_events_with_magic_rules_and_shop_locations(
        &mut projected,
        events,
        rules.inventory,
        rules.loot,
        rules.ruleset,
        rules.magic,
        rules.shop_locations,
        rules.quests,
        &rules.social.regions,
    );
    let Some(combat) = projected.combat.as_ref() else {
        return Ok(());
    };
    let Some(hp) = projected.player_character.as_ref().map(|player| player.hp) else {
        return Ok(());
    };
    if combat.round != round
        || combat.last_sunlight_damage_round == Some(round)
        || !combat.in_direct_sunlight(&crate::BattlefieldActor::Player)
        || hp <= 0
    {
        return Ok(());
    }
    let amount = damage.min(hp);
    let remaining_hp = hp - amount;
    let concentration_save = roll_concentration_save(
        &projected,
        rules.ruleset,
        CombatTarget::Player,
        amount,
        remaining_hp,
        rng,
    )?;
    let roll = concentration_save
        .as_ref()
        .map(|save| Box::new(save.roll.clone()));
    events.push(GameEvent::CombatSunlightDamageApplied {
        round,
        amount,
        remaining_hp,
        concentration_save,
    });
    if let Some(roll) = roll {
        events.push(GameEvent::DiceRolled { roll });
    }
    if remaining_hp == 0 {
        let ended = append_combat_end(Vec::new(), combat, CombatOutcome::Defeat, &projected);
        events.extend(ended);
    }
    Ok(())
}
