//! Prepare tactical turns, hazards, and objective events.

use super::{
    ChaCha8Rng, CombatCondition, CombatOutcome, CombatState, CombatTarget, ContentId, GameEvent,
    GameState, RulesetCatalog, append_combat_damage_event, append_combat_end,
    append_enemy_turn_inner, apply_combat_damage, available_condition_resistance_resource,
    combat_conditions, combat_save_roll_mode, consume_saving_throw_penalty,
    derive_current_character, pending_saving_throw_penalty, roll_attack_with_mode,
    roll_saving_throw_penalty, set_player_hit_points, spell_target_armor_class,
    target_saving_throw_state,
};

pub(super) fn append_tactical_objectives(
    events: &mut Vec<GameEvent>,
    combat: &mut CombatState,
) -> Option<CombatOutcome> {
    loop {
        let satisfied = combat.satisfied_objectives();
        if satisfied.is_empty() {
            break;
        }
        let Some(field) = combat.battlefield.as_mut() else {
            break;
        };
        for objective in satisfied {
            field.completed_objectives.insert(objective.clone());
            events.push(GameEvent::CombatObjectiveCompleted { objective });
        }
    }
    crate::combat::advance_boss(events, combat);
    combat.objective_outcome()
}

pub(super) fn append_round_advance(
    mut events: Vec<GameEvent>,
    combat: &CombatState,
    state: &GameState,
) -> Vec<GameEvent> {
    let round = combat.round.saturating_add(1);
    events.push(GameEvent::CombatRoundAdvanced { round });
    if combat.battlefield.is_none() {
        return events;
    }
    let mut projected = combat.clone();
    projected.round = round;
    for summon in projected.summons_expiring_at(round) {
        if projected.expire_summon(&summon) {
            events.push(GameEvent::CombatSummonExpired { summon });
        }
    }
    if let Some(outcome) = append_tactical_objectives(&mut events, &mut projected) {
        append_combat_end(events, &projected, outcome, state)
    } else {
        let ai_controls_threat = projected
            .setup
            .battlefield
            .as_ref()
            .and_then(|field| field.tactics.as_ref())
            .and_then(|tactics| tactics.ai)
            .is_some();
        let advanced_by_ai = events.iter().any(|event| match event {
            GameEvent::CombatAiDecision { decision } => decision
                .scores
                .get(decision.winning_index)
                .is_some_and(|score| score.action == crate::AiAction::AdvanceObjective),
            _ => false,
        });
        if (!ai_controls_threat || advanced_by_ai)
            && let Some((threat, step)) = projected.next_threat_step()
        {
            let complete = step == threat.rounds;
            events.push(GameEvent::CombatThreatAdvanced {
                threat: threat.id.clone(),
                step,
            });
            if complete {
                return append_combat_end(events, &projected, CombatOutcome::Defeat, state);
            }
        }
        events
    }
}

pub(super) fn character_has_effect(
    state: &GameState,
    ruleset: &RulesetCatalog,
    matches_effect: impl Fn(&crate::AtomicEffect) -> bool,
) -> bool {
    state.character.as_ref().is_some_and(|character| {
        ruleset
            .features
            .iter()
            .filter(|feature| character.features.contains(&feature.id))
            .flat_map(|feature| &feature.effects)
            .any(matches_effect)
    })
}

pub(super) fn trap_save_mode(mode: crate::RollMode) -> crate::RollMode {
    match mode {
        crate::RollMode::Normal | crate::RollMode::Advantage => crate::RollMode::Advantage,
        crate::RollMode::Disadvantage => crate::RollMode::Normal,
    }
}

#[expect(
    clippy::too_many_lines,
    reason = "hazard saves and their effects resolve in authored order"
)]
pub(super) fn prepare_tactical_turn(
    events: &mut Vec<GameEvent>,
    state: &GameState,
    combat: &CombatState,
    player_hp: i32,
    ruleset: &RulesetCatalog,
    rng: &mut ChaCha8Rng,
) -> Result<GameState, String> {
    let mut projected = state.clone();
    projected.combat = Some(combat.clone());
    set_player_hit_points(&mut projected, player_hp);
    let hazards = combat
        .setup
        .battlefield
        .as_ref()
        .and_then(|field| field.tactics.as_ref())
        .map_or(&[][..], |tactics| tactics.hazards.as_slice());
    for hazard in hazards {
        let Some(field) = projected
            .combat
            .as_ref()
            .and_then(|combat| combat.battlefield.as_ref())
        else {
            break;
        };
        let Some(position) = field.positions.get(&crate::BattlefieldActor::Player) else {
            break;
        };
        if field.disabled_interactables.contains(&hazard.disabled_by)
            || !hazard.affects(*position, combat.round)
        {
            continue;
        }
        let (modifier, auto_failed) = target_saving_throw_state(
            &projected,
            ruleset,
            CombatTarget::Player,
            &hazard.save_ability,
        )?;
        let mut mode = combat_save_roll_mode(
            &projected,
            combat_conditions(&projected),
            ruleset,
            CombatTarget::Player,
            &hazard.save_ability,
        );
        if hazard.is_trap
            && character_has_effect(&projected, ruleset, |effect| {
                matches!(effect, crate::AtomicEffect::GrantTrapSavingThrowAdvantage)
            })
        {
            mode = trap_save_mode(mode);
        }
        let penalty = pending_saving_throw_penalty(
            combat_conditions(&projected),
            ruleset,
            CombatTarget::Player,
        );
        let penalty_roll = penalty
            .as_ref()
            .map(|(_, sides)| {
                roll_saving_throw_penalty(
                    rng,
                    &format!("{}: saving throw penalty", hazard.warning),
                    *sides,
                )
                .map(Box::new)
            })
            .transpose()?;
        let modifier = modifier
            .checked_sub(penalty_roll.as_ref().map_or(0, |roll| roll.total))
            .ok_or_else(|| {
                "the hazard saving throw penalty exceeds the supported modifier".to_owned()
            })?;
        if let Some(roll) = penalty_roll.as_ref() {
            events.push(GameEvent::DiceRolled { roll: roll.clone() });
        }
        let roll = roll_attack_with_mode(rng, &hazard.warning, modifier, mode)
            .ok_or_else(|| "the hazard saving throw could not be rolled".to_owned())?;
        let saved = !auto_failed && roll.total >= i16::from(hazard.save_dc);
        events.push(GameEvent::DiceRolled {
            roll: Box::new(roll),
        });
        events.push(GameEvent::CombatHazardActivated {
            hazard: hazard.id.clone(),
            saved,
            penalty_condition: penalty.as_ref().map(|(condition, _)| condition.clone()),
            penalty_roll,
        });
        if let Some((condition, _)) = penalty {
            consume_saving_throw_penalty(&mut projected, CombatTarget::Player, &condition);
        }
        if !saved
            && hazard.magical_condition.is_some()
            && apply_hazard_condition(&mut projected, &hazard.id, ruleset)
        {
            events.push(GameEvent::CombatHazardConditionApplied {
                hazard: hazard.id.clone(),
            });
        }
        let mut damage = if saved {
            if hazard.half_on_save {
                hazard.damage / 2
            } else {
                0
            }
        } else {
            hazard.damage
        };
        if hazard.is_trap
            && character_has_effect(&projected, ruleset, |effect| {
                matches!(effect, crate::AtomicEffect::ResistTrapDamage)
            })
        {
            damage /= 2;
        }
        let hp = projected
            .player_character
            .as_ref()
            .map_or(0, |player| player.hp);
        let amount = i32::from(damage).min(hp.max(0));
        if amount > 0 {
            let remaining_hp = hp - amount;
            let index = events.len();
            append_combat_damage_event(
                events,
                &projected,
                ruleset,
                CombatTarget::Player,
                amount,
                remaining_hp,
                rng,
            )?;
            let Some(GameEvent::CombatDamageApplied {
                concentration_save, ..
            }) = events.get(index)
            else {
                return Err("the hazard damage event is missing".to_owned());
            };
            apply_combat_damage(
                &mut projected,
                ruleset,
                CombatTarget::Player,
                amount,
                remaining_hp,
                concentration_save.as_deref(),
            )?;
            if remaining_hp == 0 {
                break;
            }
        }
    }
    Ok(projected)
}

pub(super) fn apply_hazard_condition(
    state: &mut GameState,
    hazard: &ContentId,
    ruleset: &RulesetCatalog,
) -> bool {
    let Some(combat) = state.combat.as_ref() else {
        return false;
    };
    let Some(field) = combat.battlefield.as_ref() else {
        return false;
    };
    let Some(position) = field.positions.get(&crate::BattlefieldActor::Player) else {
        return false;
    };
    let Some(definition) = combat
        .setup
        .battlefield
        .as_ref()
        .and_then(|field| field.tactics.as_ref())
        .and_then(|tactics| {
            tactics
                .hazards
                .iter()
                .find(|definition| definition.id == *hazard)
        })
    else {
        return false;
    };
    let Some(effect) = &definition.magical_condition else {
        return false;
    };
    if effect.rounds == 0
        || field
            .disabled_interactables
            .contains(&definition.disabled_by)
        || !definition.affects(*position, combat.round)
        || !ruleset
            .conditions
            .iter()
            .any(|condition| condition.id == effect.condition)
        || combat.conditions.iter().any(|active| {
            active.target == CombatTarget::Player
                && active.condition == effect.condition
                && active.rounds_remaining > 0
        })
    {
        return false;
    }
    let pending = available_condition_resistance_resource(state, ruleset).map(|resource| {
        crate::PendingHazardResistance {
            hazard: hazard.clone(),
            condition: effect.condition.clone(),
            resource,
        }
    });
    let condition = CombatCondition {
        appearance_description: None,
        target: CombatTarget::Player,
        condition: effect.condition.clone(),
        source_spell: None,
        source_spell_level: None,
        concentration_slot_level: None,
        rounds_remaining: effect.rounds,
        ends_on_save: None,
        save_timing: crate::ConditionSaveTiming::default(),
        save_dc: None,
        pending_damage: None,
        sustained_cast: None,
    };
    let combat = state.combat.as_mut().unwrap();
    combat.conditions.push(condition);
    if let Some(pending) = pending {
        combat.pending_hazard_resistances.push(pending);
        state.advance_combat_reaction_sequence();
        state.selected_choice = 0;
    }
    true
}

pub(super) fn apply_hazard_reaction(
    state: &mut GameState,
    event: &GameEvent,
    ruleset: &RulesetCatalog,
) -> bool {
    let Some(combat) = state.combat.as_ref() else {
        return false;
    };
    let Some(first) = combat.pending_hazard_resistances.first() else {
        return false;
    };
    match event {
        GameEvent::CombatHazardConditionDeclined { hazard } if first.hazard == *hazard => {
            let pending = &mut state.combat.as_mut().unwrap().pending_hazard_resistances;
            pending.remove(0);
            if !pending.is_empty() {
                state.advance_combat_reaction_sequence();
                state.selected_choice = 0;
            }
            true
        }
        GameEvent::CombatHazardConditionResisted {
            pending,
            previous_resource,
            current_resource,
        } if first == pending && !combat.player_reaction_used => {
            let actual = derive_current_character(state, ruleset)
                .ok()
                .flatten()
                .and_then(|character| character.resources.get(&pending.resource).copied());
            if actual != Some(*previous_resource)
                || previous_resource.current <= 0
                || current_resource.current != previous_resource.current - 1
                || current_resource.maximum != previous_resource.maximum
                || !combat.conditions.iter().any(|active| {
                    active.target == CombatTarget::Player
                        && active.condition == pending.condition
                        && active.source_spell.is_none()
                })
            {
                return false;
            }
            state
                .character
                .as_mut()
                .unwrap()
                .resources
                .insert(pending.resource.clone(), *current_resource);
            let combat = state.combat.as_mut().unwrap();
            combat.conditions.retain(|active| {
                active.target != CombatTarget::Player
                    || active.condition != pending.condition
                    || active.source_spell.is_some()
            });
            combat.pending_hazard_resistances.clear();
            combat.player_reaction_used = true;
            true
        }
        _ => false,
    }
}

pub(super) fn finish_hazard_reaction(
    state: &GameState,
    ruleset: &RulesetCatalog,
    rng: &mut ChaCha8Rng,
    event: GameEvent,
) -> Result<Vec<GameEvent>, String> {
    let mut projected = state.clone();
    if !apply_hazard_reaction(&mut projected, &event, ruleset) {
        return Err("the magical hazard reaction is no longer available".to_owned());
    }
    let events = vec![event];
    let combat = projected
        .combat
        .as_ref()
        .ok_or_else(|| "there is no active duel".to_owned())?;
    if !combat.pending_hazard_resistances.is_empty() {
        return Ok(events);
    }
    let hp = projected
        .player_character
        .as_ref()
        .map_or(0, |player| player.hp);
    let armor = spell_target_armor_class(&projected, ruleset, CombatTarget::Player)?;
    Ok(append_enemy_turn_inner(
        events,
        &projected,
        combat,
        hp,
        i16::from(armor),
        ruleset,
        rng,
        true,
    ))
}
