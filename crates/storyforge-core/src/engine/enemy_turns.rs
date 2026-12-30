//! Resolve enemy turns and their tactical actions.

use super::{
    ChaCha8Rng, CombatActor, CombatOutcome, CombatState, CombatTarget, EnemyAttackRoll, GameEvent,
    GameState, RulesetCatalog, action_surge, append_additional_opponent_responses,
    append_combat_end, append_condition_action_save, append_condition_turn_end,
    append_condition_turn_start, append_enemy_attack_roll, append_enemy_basic_attack_damage_event,
    append_enemy_escape, append_enemy_movement, append_enemy_spell_reaction_offer,
    append_movement_condition_saves, append_round_advance, append_tactical_objectives,
    apply_enemy_movement, available_reaction_spells, clear_harm_bound_conditions, combat_ai,
    condition_action_removal_event, condition_has_tag, condition_prevents_actions, cover_bonus,
    delayed_action_spell_minimum, duel_attack_cover, enemy_zone_move, event_batch_downed_target,
    has_living_additional_opponents, hostile_spell_cast_resolution,
    hostile_spell_was_used_in_current_duel, prepare_tactical_turn, rejected_command,
    resolve_hostile_spell_cast, resolve_hostile_spellcasting_save, roll_attack_with_mode,
    roll_dice, spell_target_armor_class, within_basic_duel_range,
};

/// Resolves the opponent's response and advances the duel round when alive.
pub(super) fn append_enemy_turn(
    events: Vec<GameEvent>,
    state: &GameState,
    combat: &CombatState,
    player_hp: i32,
    player_ac: i16,
    ruleset_catalog: &RulesetCatalog,
    rng: &mut ChaCha8Rng,
) -> Vec<GameEvent> {
    if let Some(response) = action_surge::finish_turn_action(&events, combat) {
        if response.defer_enemy_turn {
            return response.events;
        }
        let mut projected_state = state.clone();
        projected_state.combat = Some(response.combat);
        let projected_combat = projected_state
            .combat
            .as_ref()
            .expect("Action Surge preserves the active combat projection");
        return append_enemy_turn(
            response.events,
            &projected_state,
            projected_combat,
            player_hp,
            player_ac,
            ruleset_catalog,
            rng,
        );
    }
    let harmed = events.iter().any(|event| matches!(event,
        GameEvent::CombatDamageApplied { target: CombatTarget::Enemy, amount, .. } if *amount > 0
    ));
    if harmed
        && combat.conditions.iter().any(|active| {
            active.target == CombatTarget::Enemy
                && condition_has_tag(
                    ruleset_catalog,
                    &active.condition,
                    crate::ConditionTag::UntilHarmed,
                )
        })
    {
        let mut projected_combat = combat.clone();
        clear_harm_bound_conditions(
            &mut projected_combat.conditions,
            ruleset_catalog,
            CombatTarget::Enemy,
            None,
        );
        let mut projected_state = state.clone();
        projected_state.combat = Some(projected_combat.clone());
        return append_enemy_turn_inner(
            events,
            &projected_state,
            &projected_combat,
            player_hp,
            player_ac,
            ruleset_catalog,
            rng,
            false,
        );
    }
    append_enemy_turn_inner(
        events,
        state,
        combat,
        player_hp,
        player_ac,
        ruleset_catalog,
        rng,
        false,
    )
}

#[expect(
    clippy::too_many_arguments,
    reason = "resuming a hazard preserves the enemy turn context"
)]
#[expect(
    clippy::too_many_lines,
    reason = "the enemy turn resolves its phases in order"
)]
pub(super) fn append_enemy_turn_inner(
    mut events: Vec<GameEvent>,
    state: &GameState,
    combat: &CombatState,
    player_hp: i32,
    player_ac: i16,
    ruleset_catalog: &RulesetCatalog,
    rng: &mut ChaCha8Rng,
    tactics_resolved: bool,
) -> Vec<GameEvent> {
    let tactical_state;
    let (state, combat, player_hp, player_ac) = if !tactics_resolved
        && combat
            .setup
            .battlefield
            .as_ref()
            .and_then(|field| field.tactics.as_ref())
            .is_some()
    {
        let mut projected = combat.clone();
        if let Some(outcome) = append_tactical_objectives(&mut events, &mut projected) {
            return append_combat_end(events, &projected, outcome, state);
        }
        if crate::combat::advance_morale(&mut events, &mut projected) {
            return events;
        }
        tactical_state = match prepare_tactical_turn(
            &mut events,
            state,
            &projected,
            player_hp,
            ruleset_catalog,
            rng,
        ) {
            Ok(state) => state,
            Err(reason) => return rejected_command(reason),
        };
        let hp = tactical_state
            .player_character
            .as_ref()
            .map_or(0, |player| player.hp);
        if hp <= 0 {
            return append_combat_end(events, &projected, CombatOutcome::Defeat, &tactical_state);
        }
        if tactical_state
            .combat
            .as_ref()
            .is_some_and(|combat| !combat.pending_hazard_resistances.is_empty())
        {
            return events;
        }
        let ac = if hp == player_hp {
            player_ac
        } else {
            match spell_target_armor_class(&tactical_state, ruleset_catalog, CombatTarget::Player) {
                Ok(ac) => i16::from(ac),
                Err(reason) => return rejected_command(reason),
            }
        };
        let Some(combat) = tactical_state.combat.as_ref() else {
            return rejected_command("there is no active duel".to_owned());
        };
        (&tactical_state, combat, hp, ac)
    } else {
        (state, combat, player_hp, player_ac)
    };
    if state.player_character.is_none() {
        return events;
    }
    if combat.enemy_hp <= 0 {
        return append_downed_enemy_turn(events, state, combat, ruleset_catalog, rng)
            .unwrap_or_else(rejected_command);
    }
    let (next_events, mut turn_combat) = match append_condition_turn_start(
        events,
        state,
        combat,
        CombatTarget::Enemy,
        ruleset_catalog,
        rng,
    ) {
        Ok(result) => result,
        Err(reason) => return rejected_command(reason),
    };
    events = next_events;
    match append_enemy_movement(&mut events, state, &mut turn_combat, ruleset_catalog, rng) {
        Ok(true) => return append_combat_end(events, combat, CombatOutcome::Victory, state),
        Ok(false) => {}
        Err(reason) => return rejected_command(reason),
    }
    let (next_events, pending_attack, pending_spell_reaction) = match append_enemy_action(
        events,
        state,
        combat,
        &mut turn_combat,
        player_ac,
        ruleset_catalog,
        rng,
    ) {
        Ok(result) => result,
        Err(reason) => return rejected_command(reason),
    };
    events = next_events;
    if events
        .iter()
        .any(|event| matches!(event, GameEvent::CombatPlayerSurrenderDemanded))
    {
        return events;
    }
    if events.iter().any(|event| {
        matches!(event,
            GameEvent::CombatOpponentDisabledTarget { target }
                if combat_ai::disable_target_required(&turn_combat, target)
        )
    }) {
        return append_combat_end(events, &turn_combat, CombatOutcome::Defeat, state);
    }
    if events.iter().any(|event| match event {
        GameEvent::CombatAiDecision { decision } => decision
            .scores
            .get(decision.winning_index)
            .is_some_and(|score| matches!(score.action, crate::AiAction::Escape(_))),
        _ => false,
    }) {
        return append_combat_end(events, &turn_combat, CombatOutcome::OpponentEscaped, state);
    }
    if turn_combat.enemy_hp <= 0 && !has_living_additional_opponents(&events, &turn_combat) {
        return append_combat_end(events, &turn_combat, CombatOutcome::Victory, state);
    }
    if event_batch_downed_target(&events, CombatTarget::Player) {
        return append_combat_end(events, combat, CombatOutcome::Defeat, state);
    }
    if pending_spell_reaction {
        return events;
    }
    if let Some(attack) = pending_attack {
        let available_spells = available_reaction_spells(state, ruleset_catalog);
        if attack.target == CombatTarget::Player && !available_spells.is_empty() {
            events.push(GameEvent::CombatReactionOffered {
                pending: Box::new(crate::PendingEnemyAttack {
                    roll: attack.roll,
                    target_ac: attack.target_ac,
                    available_spells,
                    attacker_opponent: None,
                }),
            });
            return events;
        }
        events.push(GameEvent::CombatAttackResolved {
            attacker: CombatActor::Enemy,
            target: Some(attack.target),
            total: attack.roll.total,
            target_ac: attack.target_ac,
            hit: true,
        });
        let Some(damage) = roll_dice(rng, &combat.setup.enemy_damage) else {
            return vec![GameEvent::CommandRejected {
                reason: "the enemy damage dice could not be rolled".to_owned(),
            }];
        };
        let rolled_damage = i32::from(damage.total.max(0));
        events.push(GameEvent::DiceRolled {
            roll: Box::new(damage),
        });
        let mut after_start_saves;
        let damage_state = if turn_combat.conditions == combat.conditions {
            state
        } else {
            // The damage event will replay after the opponent's start-of-turn saves.
            after_start_saves = state.clone();
            after_start_saves.combat = Some(turn_combat.clone());
            &after_start_saves
        };
        let current_hit_points = match attack.target {
            CombatTarget::Player => player_hp,
            CombatTarget::Ally(id) => turn_combat
                .allies
                .iter()
                .find(|ally| ally.id == id)
                .map_or(0, |ally| ally.hit_points),
            CombatTarget::Enemy | CombatTarget::AdditionalOpponent(_) => 0,
        };
        let remaining_hp = match append_enemy_basic_attack_damage_event(
            &mut events,
            damage_state,
            ruleset_catalog,
            rolled_damage,
            attack.target,
            current_hit_points,
            rng,
        ) {
            Ok(remaining_hp) => remaining_hp,
            Err(reason) => return rejected_command(reason),
        };
        if remaining_hp <= 0 && attack.target == CombatTarget::Player {
            return append_combat_end(events, combat, CombatOutcome::Defeat, state);
        }
    }
    let (next_events, ended) = match append_condition_turn_end(
        events,
        state,
        &turn_combat,
        CombatTarget::Enemy,
        ruleset_catalog,
        rng,
    ) {
        Ok(result) => result,
        Err(reason) => return rejected_command(reason),
    };
    events = next_events;
    if ended {
        return events;
    }
    if turn_combat.setup.additional_opponents.is_empty() {
        append_round_advance(events, &turn_combat, state)
    } else {
        append_additional_opponent_responses(
            events,
            state,
            &turn_combat,
            ruleset_catalog,
            rng,
            None,
        )
        .unwrap_or_else(rejected_command)
    }
}

pub(super) fn append_downed_enemy_turn(
    events: Vec<GameEvent>,
    state: &GameState,
    combat: &CombatState,
    ruleset_catalog: &RulesetCatalog,
    rng: &mut ChaCha8Rng,
) -> Result<Vec<GameEvent>, String> {
    let (events, turn_combat) = append_condition_turn_start(
        events,
        state,
        combat,
        CombatTarget::Enemy,
        ruleset_catalog,
        rng,
    )?;
    let (events, ended) = append_condition_turn_end(
        events,
        state,
        &turn_combat,
        CombatTarget::Enemy,
        ruleset_catalog,
        rng,
    )?;
    if ended {
        return Ok(events);
    }
    if combat.setup.additional_opponents.is_empty() {
        return Ok(append_round_advance(events, combat, state));
    }
    append_additional_opponent_responses(events, state, &turn_combat, ruleset_catalog, rng, None)
}

#[expect(
    clippy::too_many_lines,
    reason = "enemy actions resolve conditions, spells, and basic attacks in order"
)]
pub(super) fn append_enemy_action(
    events: Vec<GameEvent>,
    state: &GameState,
    combat: &CombatState,
    turn_combat: &mut CombatState,
    player_ac: i16,
    ruleset_catalog: &RulesetCatalog,
    rng: &mut ChaCha8Rng,
) -> Result<(Vec<GameEvent>, Option<EnemyAttackRoll>, bool), String> {
    let (mut events, action_save_spent) =
        if condition_prevents_actions(turn_combat, CombatTarget::Enemy, ruleset_catalog) {
            (events, false)
        } else {
            append_condition_action_save(
                events,
                state,
                turn_combat,
                CombatTarget::Enemy,
                ruleset_catalog,
                rng,
            )?
        };
    let completing_spell = turn_combat
        .pending_hostile_delayed_spell
        .as_ref()
        .is_some_and(|pending| pending.ready_on_round == turn_combat.round);
    let attempted_escape = if action_save_spent || completing_spell {
        false
    } else {
        append_enemy_escape(&mut events, state, turn_combat, ruleset_catalog, rng)?
    };
    if action_save_spent
        || attempted_escape
        || condition_prevents_actions(turn_combat, CombatTarget::Enemy, ruleset_catalog)
    {
        return Ok((events, None, false));
    }
    let player_cover = duel_attack_cover(turn_combat, CombatTarget::Enemy, CombatTarget::Player);
    let player_has_full_cover = player_cover == crate::Cover::Full;
    let player_ac = {
        let bonus = cover_bonus(player_cover, ruleset_catalog)?;
        player_ac
            .checked_add(i16::from(bonus))
            .ok_or_else(|| "cover-adjusted armor class exceeds the supported range".to_owned())?
    };
    if let Some(event) =
        condition_action_removal_event(turn_combat, ruleset_catalog, CombatTarget::Enemy, None)
    {
        events.push(event);
        return Ok((events, None, false));
    }
    let ai_action = if completing_spell {
        Some(crate::AiAction::CastSpell)
    } else if let Some(profile) = combat
        .setup
        .battlefield
        .as_ref()
        .and_then(|field| field.tactics.as_ref())
        .and_then(|tactics| tactics.ai)
    {
        Some(combat_ai::select(
            profile,
            &mut events,
            state,
            turn_combat,
            ruleset_catalog,
            rng,
        )?)
    } else {
        None
    };
    if let Some(crate::AiAction::MoveToZone(zone)) = ai_action.as_ref() {
        let change = enemy_zone_move(state, turn_combat, ruleset_catalog, zone)
            .ok_or_else(|| "the selected tactical zone cannot be reached".to_owned())?;
        apply_enemy_movement(&mut events, turn_combat, change);
        append_movement_condition_saves(
            &mut events,
            state,
            turn_combat,
            CombatTarget::Enemy,
            ruleset_catalog,
            rng,
        )?;
        return Ok((events, None, false));
    }
    if matches!(ai_action, Some(crate::AiAction::Escape(_))) {
        return Ok((events, None, false));
    }
    if ai_action == Some(crate::AiAction::DemandSurrender) {
        events.push(GameEvent::CombatPlayerSurrenderDemanded);
        return Ok((events, None, false));
    }
    if let Some(crate::AiAction::DisableTarget(target)) = ai_action.as_ref() {
        events.push(GameEvent::CombatOpponentDisabledTarget {
            target: target.clone(),
        });
        if let Some(field) = turn_combat.battlefield.as_mut() {
            field.opponent_disabled_targets.insert(target.clone());
        }
        return Ok((events, None, false));
    }
    if let Some(action) = combat.setup.enemy_spell_action.as_deref()
        && ai_action
            .as_ref()
            .is_none_or(|choice| *choice == crate::AiAction::CastSpell)
        && (completing_spell || !hostile_spell_was_used_in_current_duel(state))
        && (!player_has_full_cover || action.area_targets.contains(&CombatTarget::Player))
    {
        let mut cast_state = state.clone();
        cast_state.combat = Some(turn_combat.clone());
        if completing_spell
            && hostile_spell_cast_resolution(&cast_state, action, ruleset_catalog).is_err()
        {
            return Ok((events, None, false));
        }
        let (casting_save, mut rolls) = if completing_spell {
            (None, Vec::new())
        } else {
            resolve_hostile_spellcasting_save(&cast_state, action, ruleset_catalog, rng)?
        };
        if casting_save.as_ref().is_some_and(|save| !save.success) {
            let (cast, mut cast_rolls) = resolve_hostile_spell_cast(
                &cast_state,
                action,
                casting_save.as_ref(),
                ruleset_catalog,
                rng,
            )?;
            rolls.append(&mut cast_rolls);
            events.push(cast);
            events.extend(rolls.into_iter().map(|roll| GameEvent::DiceRolled {
                roll: Box::new(roll),
            }));
            return Ok((events, None, false));
        }
        if !completing_spell
            && ruleset_catalog.spells.iter().any(|spell| {
                spell.id == action.spell && spell.casting.time == crate::SpellCastingTime::Action
            })
            && let Some(minimum) =
                delayed_action_spell_minimum(turn_combat, ruleset_catalog, CombatTarget::Enemy)
        {
            let roll =
                roll_attack_with_mode(rng, "Spell casting delay", 0, crate::RollMode::Normal)
                    .ok_or_else(|| {
                        "the hostile spell casting delay could not be rolled".to_owned()
                    })?;
            let delayed = roll.total >= i16::from(minimum);
            events.extend(rolls.drain(..).map(|roll| GameEvent::DiceRolled {
                roll: Box::new(roll),
            }));
            events.push(GameEvent::CombatHostileSpellCastingChecked {
                action: action.clone(),
                roll: Box::new(roll),
                casting_save: casting_save.clone(),
                delayed,
            });
            if delayed {
                return Ok((events, None, false));
            }
        }
        if append_enemy_spell_reaction_offer(
            &mut events,
            state,
            turn_combat,
            action,
            casting_save.as_ref(),
            ruleset_catalog,
        ) {
            events.extend(rolls.into_iter().map(|roll| GameEvent::DiceRolled {
                roll: Box::new(roll),
            }));
            return Ok((events, None, true));
        }
        let (cast, mut cast_rolls) = resolve_hostile_spell_cast(
            &cast_state,
            action,
            casting_save.as_ref(),
            ruleset_catalog,
            rng,
        )?;
        let pending_condition_resistance = matches!(
            &cast,
            GameEvent::CombatHostileSpellCast(cast)
                if cast.condition_resistance.is_some()
        );
        rolls.append(&mut cast_rolls);
        events.push(cast);
        events.extend(rolls.into_iter().map(|roll| GameEvent::DiceRolled {
            roll: Box::new(roll),
        }));
        return Ok((events, None, pending_condition_resistance));
    }
    if matches!(
        ai_action,
        Some(crate::AiAction::Wait | crate::AiAction::AdvanceObjective)
    ) || player_has_full_cover
        || !within_basic_duel_range(turn_combat, CombatActor::Enemy)
    {
        return Ok((events, None, false));
    }
    let (events, attack) = append_enemy_attack_roll(
        events,
        state,
        combat,
        turn_combat,
        player_ac,
        ruleset_catalog,
        rng,
    )?;
    if events
        .iter()
        .any(|event| matches!(event, GameEvent::CombatProtectionReactionOffered { .. }))
    {
        return Ok((events, None, false));
    }
    Ok((events, attack, false))
}
