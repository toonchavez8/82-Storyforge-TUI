//! Handle actions that finish before the ordinary duel attack sequence.

use super::{
    ChaCha8Rng, CombatAction, CombatActor, CombatOutcome, CombatTarget, GameEvent, GameState,
    RulesetCatalog, active_dedications, active_sustaining_spell, append_combat_end,
    append_combat_response, append_tactical_objectives, bonus_action_excludes_action,
    bonus_condition_removal_event, class_healing, condition_prevents_actions,
    disarm_action_available, duel_stand_cost, grapple_action_available, martial_disarm_available,
    martial_grapple_available, martial_pin_available, martial_takedown_available, owned_grapple,
    player_casting_restrictions, player_duel_move, recoverable_thrown_weapon, rejected_command,
    resolve_delayed_spell_completion, resolve_stabilization_action, resolve_surrender_demand,
    resolve_surrender_response, resolve_sustained_spell_action, wears_nonproficient_armor,
};

#[expect(
    clippy::too_many_lines,
    reason = "early actions share ordered duel checks"
)]
pub(super) fn resolve(
    state: &GameState,
    action: CombatAction,
    ruleset_catalog: &RulesetCatalog,
    inventory_rules: &crate::InventoryRules,
    rng: &mut ChaCha8Rng,
    foresight: &mut Option<(usize, u8)>,
    opponent_foresight: &mut Option<(usize, u8)>,
) -> Option<Vec<GameEvent>> {
    let combat = state.combat.as_ref()?;
    if matches!(
        action,
        CombatAction::CastCantrip | CombatAction::CastLeveledSpell
    ) {
        if wears_nonproficient_armor(state, ruleset_catalog) {
            return Some(rejected_command(
                "spellcasting requires proficiency with equipped armor".to_owned(),
            ));
        }
        let (wand, somatic) = player_casting_restrictions(state, ruleset_catalog);
        if wand || somatic {
            return Some(rejected_command(
                "select a specific spell while casting is restricted".to_owned(),
            ));
        }
    }
    if action == CombatAction::EndTurn {
        if !combat.bonus_action_used
            && !combat.pending_martial_grapple
            && !combat.pending_offhand_attack
            && combat.pending_cleave_attack.is_none()
            && combat.action_surge_phase.is_none()
        {
            return Some(rejected_command(
                "a bonus action must be used before ending this way".to_owned(),
            ));
        }
        let mut candidate_rng = rng.clone();
        let mut projected = state.clone();
        let mut events = vec![GameEvent::CombatActionDeclared { action }];
        if combat.pending_martial_grapple {
            events.push(GameEvent::CombatMartialGrappleClosed { used: false });
            projected.combat.as_mut().unwrap().pending_martial_grapple = false;
        }
        if combat.pending_offhand_attack {
            events.push(GameEvent::CombatOffhandAttackDeclined);
            projected.combat.as_mut().unwrap().pending_offhand_attack = false;
        }
        if combat.pending_cleave_attack.is_some() {
            events.push(GameEvent::CombatCleaveAttackDeclined);
            projected.combat.as_mut().unwrap().pending_cleave_attack = None;
        }
        return Some(
            match append_combat_response(
                events,
                &projected,
                ruleset_catalog,
                &mut candidate_rng,
                true,
            ) {
                Ok(events) => {
                    *rng = candidate_rng;
                    events
                }
                Err(reason) => rejected_command(reason),
            },
        );
    }
    if let CombatAction::DismissSummon { index } = action {
        let Some((_, summon)) = combat
            .available_summon_dismissals()
            .into_iter()
            .find(|(i, _)| *i == index)
        else {
            return Some(rejected_command(
                "the selected helper is not active".to_owned(),
            ));
        };
        return Some(vec![
            GameEvent::CombatActionDeclared { action },
            GameEvent::CombatSummonDismissed {
                summon: summon.id.clone(),
            },
        ]);
    }
    if action == CombatAction::ReleaseGrapple {
        let Some(grapple) = owned_grapple(combat, ruleset_catalog) else {
            return Some(rejected_command(
                "there is no grapple to release".to_owned(),
            ));
        };
        return Some(vec![
            GameEvent::CombatActionDeclared { action },
            GameEvent::CombatGrappleReleased {
                condition: grapple.condition.clone(),
            },
        ]);
    }
    if let CombatAction::RecoverThrownWeapon { object_index } = action {
        let Some(object) =
            recoverable_thrown_weapon(state, ruleset_catalog, inventory_rules, object_index)
        else {
            return Some(rejected_command(
                "the thrown weapon is not within pickup range".to_owned(),
            ));
        };
        return Some(vec![
            GameEvent::CombatActionDeclared { action },
            GameEvent::CombatThrownWeaponRecovered {
                object_index,
                object,
            },
        ]);
    }
    if action == CombatAction::CompleteDelayedSpell {
        let mut candidate_rng = rng.clone();
        return Some(
            match resolve_delayed_spell_completion(state, ruleset_catalog, &mut candidate_rng) {
                Ok(events) => {
                    *rng = candidate_rng;
                    events
                }
                Err(reason) => rejected_command(reason),
            },
        );
    }
    if bonus_action_excludes_action(combat, ruleset_catalog)
        && !matches!(
            action,
            CombatAction::RespondToSurrender { .. }
                | CombatAction::RespondToSurrenderDemand { .. }
                | CombatAction::DismissBonusCondition { .. }
                | CombatAction::DismissSummon { .. }
                | CombatAction::ReleaseConcentration
                | CombatAction::MoveCloser
                | CombatAction::MoveAway
                | CombatAction::MoveThroughOpponent
                | CombatAction::StandUp
        )
    {
        return Some(rejected_command(
            "the active condition allows an action or a bonus action this turn".to_owned(),
        ));
    }
    if let CombatAction::RespondToSurrender { response } = action {
        return Some(resolve_surrender_response(
            state,
            combat,
            response,
            ruleset_catalog,
            rng,
        ));
    }
    if let CombatAction::RespondToSurrenderDemand { accept } = action {
        return Some(resolve_surrender_demand(
            state,
            combat,
            accept,
            ruleset_catalog,
            rng,
        ));
    }
    if let CombatAction::DismissBonusCondition { condition_index } = action {
        return Some(
            bonus_condition_removal_event(combat, ruleset_catalog, condition_index).map_or_else(
                || {
                    rejected_command(
                        "the selected bonus-action condition cannot be dismissed".to_owned(),
                    )
                },
                |event| vec![GameEvent::CombatActionDeclared { action }, event],
            ),
        );
    }
    if action == CombatAction::UseMetamorphMagic {
        return Some(rejected_command(
            "use the transformation command to select a change".to_owned(),
        ));
    }
    if action == CombatAction::AttemptStabilization {
        return Some(resolve_stabilization_action(
            state,
            ruleset_catalog,
            rng,
            foresight.take(),
        ));
    }
    if combat.enemy_hp <= 0 {
        return Some(append_combat_end(
            vec![GameEvent::CombatActionDeclared { action }],
            combat,
            CombatOutcome::Victory,
            state,
        ));
    }
    if let CombatAction::UseClassHealing { feature_index } = action {
        return Some(class_healing::resolve(
            state,
            ruleset_catalog,
            feature_index,
            rng,
        ));
    }
    if action == CombatAction::Grapple && !grapple_action_available(state, ruleset_catalog) {
        return Some(rejected_command(
            "grappling requires a target of known size within 5 feet and authored defense checks"
                .to_owned(),
        ));
    }
    if action == CombatAction::MartialGrapple
        && (!combat.pending_martial_grapple || !martial_grapple_available(state, ruleset_catalog))
    {
        return Some(rejected_command(
            "no bonus-action grapple is available".to_owned(),
        ));
    }
    if action == CombatAction::MartialPin && !martial_pin_available(state, ruleset_catalog) {
        return Some(rejected_command(
            "Pin requires a held opponent and the matching feature".to_owned(),
        ));
    }
    if action == CombatAction::MartialTakedown
        && !martial_takedown_available(state, ruleset_catalog)
    {
        return Some(rejected_command(
            "Takedown requires a held opponent and the matching feature".to_owned(),
        ));
    }
    if let CombatAction::Disarm { object_index } = action
        && !disarm_action_available(state, ruleset_catalog, object_index)
    {
        return Some(rejected_command(
            "disarming requires a held opponent object, an authored defense check, and a target within 5 feet"
                .to_owned(),
        ));
    }
    if let CombatAction::MartialDisarm { object_index, take } = action
        && !martial_disarm_available(state, ruleset_catalog, inventory_rules, object_index, take)
    {
        return Some(rejected_command(
            "Martial Artist Disarm requires a held target and an eligible object".to_owned(),
        ));
    }
    match action {
        CombatAction::UseSustainedSpell => {
            if condition_prevents_actions(combat, CombatTarget::Player, ruleset_catalog) {
                return Some(rejected_command(
                    "the caster cannot act while incapacitated".to_owned(),
                ));
            }
            let ending_dedications = if combat.dedication_upkeep_due {
                active_dedications(combat, ruleset_catalog)
            } else {
                Vec::new()
            };
            let mut projected_state = state.clone();
            if !ending_dedications.is_empty()
                && let Some(projected_combat) = projected_state.combat.as_mut()
            {
                projected_combat.conditions.retain(|condition| {
                    condition
                        .source_spell
                        .as_ref()
                        .is_none_or(|spell| !ending_dedications.contains(spell))
                });
                projected_combat
                    .areas
                    .retain(|area| !ending_dedications.contains(&area.source_spell));
                projected_combat.dedication_upkeep_due = false;
            }
            let Some(projected_combat) = projected_state.combat.as_ref() else {
                return Some(rejected_command("there is no active duel".to_owned()));
            };
            let mut events = match resolve_sustained_spell_action(
                &projected_state,
                projected_combat,
                ruleset_catalog,
                rng,
                opponent_foresight.take(),
            ) {
                Ok(events) => events,
                Err(reason) => return Some(rejected_command(reason)),
            };
            if !ending_dedications.is_empty() {
                events.insert(
                    1,
                    GameEvent::DedicationEnded {
                        spells: ending_dedications,
                    },
                );
            }
            return Some(events);
        }
        CombatAction::ReleaseConcentration => {
            return Some(
                if active_sustaining_spell(state, ruleset_catalog).is_some() {
                    vec![
                        GameEvent::CombatActionDeclared { action },
                        GameEvent::ConcentrationReleased,
                    ]
                } else {
                    rejected_command(
                        "there is no active concentration or dedication to release".to_owned(),
                    )
                },
            );
        }
        CombatAction::MoveCloser | CombatAction::MoveAway | CombatAction::MoveThroughOpponent => {
            return Some(match player_duel_move(state, ruleset_catalog, action) {
                Ok(change) => {
                    let mut projected = combat.clone();
                    if let Some(field) = projected.battlefield.as_mut() {
                        if action == CombatAction::MoveThroughOpponent {
                            field.player_crossed_opponent(change.current);
                        } else {
                            field.duel_moved(CombatActor::Player, change.previous, change.current);
                        }
                    }
                    let mut events = vec![
                        GameEvent::CombatActionDeclared { action },
                        change.event(CombatActor::Player),
                    ];
                    if let Some(outcome) = append_tactical_objectives(&mut events, &mut projected) {
                        append_combat_end(events, &projected, outcome, state)
                    } else {
                        events
                    }
                }
                Err(reason) => rejected_command(reason),
            });
        }
        CombatAction::StandUp => {
            return Some(match duel_stand_cost(state, combat, ruleset_catalog) {
                Ok(cost) => vec![
                    GameEvent::CombatActionDeclared { action },
                    GameEvent::CombatStoodUp {
                        actor: CombatActor::Player,
                        movement_spent_feet: cost,
                    },
                ],
                Err(reason) => rejected_command(reason),
            });
        }
        _ => {}
    }

    None
}
