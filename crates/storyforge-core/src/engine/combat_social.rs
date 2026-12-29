//! Resolve calm, charm, and surrender actions in a duel.

use super::{
    AtomicEffect, ChaCha8Rng, CombatAction, CombatCondition, CombatOutcome, CombatState,
    CombatTarget, ContentId, GameEvent, GameState, InventoryRules, RulesetCatalog,
    append_combat_end, append_combat_response, append_condition_turn_end, append_enemy_turn,
    append_round_advance, append_tactical_objectives, calm_beast_check_request, calm_beast_feature,
    combat_save_roll_mode, condition_prevents_actions, derive_current_character, rejected_command,
    roll_attack_with_mode, spell_target_armor_class, target_saving_throw_state,
};

pub(super) fn resolve_calm_beast(
    state: &GameState,
    ruleset: &RulesetCatalog,
    target: CombatTarget,
    rng: &mut ChaCha8Rng,
) -> Vec<GameEvent> {
    let Some((feature, resource, skill, dc, condition)) =
        calm_beast_feature(state, ruleset, target)
    else {
        return rejected_command(
            "a visible hostile beast and an available calming feature are required".to_owned(),
        );
    };
    let Some(combat) = state.combat.as_ref() else {
        return rejected_command("there is no active duel".to_owned());
    };
    let Some(previous_resource) = derive_current_character(state, ruleset)
        .ok()
        .flatten()
        .and_then(|derived| derived.resources.get(resource).copied())
    else {
        return rejected_command("the calming resource is unavailable".to_owned());
    };
    let request = match calm_beast_check_request(state, ruleset, skill) {
        Ok(request) => request,
        Err(reason) => return rejected_command(reason),
    };
    let Some(roll) = crate::roll_dice(rng, &request) else {
        return rejected_command("the calming check could not be rolled".to_owned());
    };
    let success = roll.total >= i16::from(dc);
    let current_resource = crate::CharacterResource {
        current: previous_resource.current - 1,
        ..previous_resource
    };
    let previous_conditions = combat.conditions.clone();
    let mut current_conditions = previous_conditions.clone();
    if success {
        current_conditions.push(CombatCondition {
            appearance_description: None,
            target,
            condition: condition.clone(),
            source_spell: None,
            source_spell_level: None,
            concentration_slot_level: None,
            rounds_remaining: u16::MAX,
            ends_on_save: None,
            save_timing: crate::ConditionSaveTiming::default(),
            save_dc: None,
            pending_damage: None,
            sustained_cast: None,
        });
    }
    let events = vec![
        GameEvent::CombatActionDeclared {
            action: CombatAction::CalmBeast,
        },
        GameEvent::CombatBeastCalmed {
            target,
            feature: feature.clone(),
            resource: resource.clone(),
            previous_resource,
            current_resource,
            roll: Box::new(roll.clone()),
            dc,
            success,
            previous_conditions,
            current_conditions: current_conditions.clone(),
        },
        GameEvent::DiceRolled {
            roll: Box::new(roll),
        },
    ];
    let mut projected = state.clone();
    if let Some(character) = projected.character.as_mut() {
        character
            .resources
            .insert(resource.clone(), current_resource);
    }
    if let Some(combat) = projected.combat.as_mut() {
        combat.conditions = current_conditions;
    }
    append_combat_response(events, &projected, ruleset, rng, true).unwrap_or_else(rejected_command)
}

pub(super) fn active_charm_action<'a>(
    state: &'a GameState,
    ruleset: &'a RulesetCatalog,
) -> Option<(&'a ContentId, &'a ContentId, &'a AtomicEffect)> {
    let character = state.character.as_ref()?;
    character.features.iter().find_map(|feature_id| {
        let feature = ruleset
            .features
            .iter()
            .find(|feature| &feature.id == feature_id)?;
        let effect = feature
            .effects
            .iter()
            .find(|effect| matches!(effect, AtomicEffect::CharmHumanoid { .. }))?;
        let AtomicEffect::CharmHumanoid { resource, .. } = effect else {
            return None;
        };
        Some((feature_id, resource, effect))
    })
}

pub(super) fn charm_action_available(state: &GameState, ruleset: &RulesetCatalog) -> bool {
    let Some(combat) = state.combat.as_ref().filter(|combat| {
        combat.outcome.is_none()
            && combat.enemy_hp > 0
            && combat.pending_enemy_attack.is_none()
            && combat.pending_enemy_spell.is_none()
    }) else {
        return false;
    };
    if state
        .player_character
        .as_ref()
        .is_none_or(|player| player.hp <= 0)
    {
        return false;
    }
    if condition_prevents_actions(combat, CombatTarget::Player, ruleset) {
        return false;
    }
    let Some((_, resource, effect)) = active_charm_action(state, ruleset) else {
        return false;
    };
    let AtomicEffect::CharmHumanoid {
        range_feet,
        condition,
        ..
    } = effect
    else {
        return false;
    };
    let Some(opponent) = combat.setup.opponent else {
        return false;
    };
    if opponent.kind != crate::DuelCreatureKind::Humanoid
        || !opponent.visible
        || !opponent.attracted_to_character
        || opponent.distance_feet > *range_feet
    {
        return false;
    }
    if !ruleset.conditions.iter().any(|definition| {
        definition.id == *condition
            && definition.prevents_hostile_actions
            && definition.ends_when_harmed_by_player
    }) {
        return false;
    }
    let Ok(Some(derived)) = derive_current_character(state, ruleset) else {
        return false;
    };
    derived
        .resources
        .get(resource)
        .is_some_and(|uses| uses.current > 0)
}

pub(super) fn combine_roll_modes(left: crate::RollMode, right: crate::RollMode) -> crate::RollMode {
    match (left, right) {
        (crate::RollMode::Normal, mode) | (mode, crate::RollMode::Normal) => mode,
        (left, right) if left == right => left,
        _ => crate::RollMode::Normal,
    }
}

#[expect(
    clippy::too_many_lines,
    reason = "the validated charm roll and atomic resource/condition events stay together for replay review"
)]
pub(super) fn resolve_charm_action(
    state: &GameState,
    ruleset: &RulesetCatalog,
    rng: &mut ChaCha8Rng,
) -> Vec<GameEvent> {
    if !charm_action_available(state, ruleset) {
        return rejected_command(
            "charming requires an available ruleset feature and a visible, attracted humanoid within range"
                .to_owned(),
        );
    }
    let Some(combat) = state.combat.as_ref() else {
        return rejected_command("there is no active duel".to_owned());
    };
    let Some((feature, resource, effect)) = active_charm_action(state, ruleset) else {
        return rejected_command("the character has no active creature charm feature".to_owned());
    };
    let AtomicEffect::CharmHumanoid {
        save_ability,
        save_dc,
        condition,
        duration_rounds,
        advantage_if_hostile,
        ..
    } = effect
    else {
        return rejected_command("the active feature has no supported charm action".to_owned());
    };
    let Some(character) = state.character.as_ref() else {
        return rejected_command("a ruleset-aware character is required".to_owned());
    };
    let previous_resource = match derive_current_character(state, ruleset) {
        Ok(Some(derived)) => derived.resources.get(resource).copied(),
        Ok(None) | Err(_) => None,
    };
    let Some(previous_resource) = previous_resource.filter(|resource| resource.current > 0) else {
        return rejected_command("no charm uses remain".to_owned());
    };
    let Some(dc) = crate::character_model::evaluate_rule_formula(save_dc, character, ruleset)
        .ok()
        .and_then(|dc| u8::try_from(dc).ok())
        .filter(|dc| (1..=30).contains(dc))
    else {
        return rejected_command("the charm saving throw DC is invalid".to_owned());
    };
    let (modifier, auto_failed) =
        match target_saving_throw_state(state, ruleset, CombatTarget::Enemy, save_ability) {
            Ok(result) => result,
            Err(reason) => return rejected_command(reason),
        };
    let condition_mode = combat_save_roll_mode(
        state,
        &combat.conditions,
        ruleset,
        CombatTarget::Enemy,
        save_ability,
    );
    let hostile_advantage = if *advantage_if_hostile
        && combat
            .setup
            .opponent
            .is_some_and(|opponent| opponent.hostile)
    {
        crate::RollMode::Advantage
    } else {
        crate::RollMode::Normal
    };
    let mode = combine_roll_modes(condition_mode, hostile_advantage);
    let Some(roll) = roll_attack_with_mode(rng, "Creature charm: saving throw", modifier, mode)
    else {
        return rejected_command("the target's charm saving throw could not be rolled".to_owned());
    };
    let success = !auto_failed && roll.total >= i16::from(dc);
    let current_resource = crate::CharacterResource {
        current: previous_resource.current - 1,
        maximum: previous_resource.maximum,
    };
    let previous_conditions = combat.conditions.clone();
    let mut current_conditions = previous_conditions.clone();
    if !success {
        if let Some(existing) = current_conditions
            .iter_mut()
            .find(|active| active.target == CombatTarget::Enemy && active.condition == *condition)
        {
            existing.rounds_remaining = *duration_rounds;
        } else {
            current_conditions.push(crate::CombatCondition {
                appearance_description: None,
                target: CombatTarget::Enemy,
                condition: condition.clone(),
                source_spell: None,
                source_spell_level: None,
                concentration_slot_level: None,
                rounds_remaining: *duration_rounds,
                ends_on_save: None,
                save_timing: crate::ConditionSaveTiming::default(),
                save_dc: None,
                pending_damage: None,
                sustained_cast: None,
            });
        }
    }
    let mut events = vec![
        GameEvent::CombatActionDeclared {
            action: CombatAction::UseCharmAction,
        },
        GameEvent::CombatCharmResolved {
            feature: feature.clone(),
            resource: resource.clone(),
            previous_resource,
            current_resource,
            roll: Box::new(roll.clone()),
            dc,
            success,
            previous_conditions,
            current_conditions: current_conditions.clone(),
        },
        GameEvent::DiceRolled {
            roll: Box::new(roll),
        },
    ];
    let mut projected = state.clone();
    if let Some(character) = projected.character.as_mut() {
        character
            .resources
            .insert(resource.clone(), current_resource);
    }
    if let Some(combat) = projected.combat.as_mut() {
        combat.conditions = current_conditions;
    }
    match append_combat_response(events, &projected, ruleset, rng, true) {
        Ok(resolved) => {
            events = resolved;
            events
        }
        Err(reason) => rejected_command(reason),
    }
}

pub(super) fn resolve_surrender_response(
    state: &GameState,
    combat: &CombatState,
    response: crate::SurrenderResponse,
    ruleset: &RulesetCatalog,
    rng: &mut ChaCha8Rng,
) -> Vec<GameEvent> {
    let status = combat.surrender_status();
    if !matches!(
        status,
        Some(crate::SurrenderStatus::Pending | crate::SurrenderStatus::TermsRequested)
    ) || (response == crate::SurrenderResponse::DemandTerms
        && status != Some(crate::SurrenderStatus::Pending))
    {
        return rejected_command("there is no matching surrender response".to_owned());
    }
    let mut events = vec![GameEvent::CombatActionDeclared {
        action: CombatAction::RespondToSurrender { response },
    }];
    if response == crate::SurrenderResponse::DemandTerms {
        let Some(terms) = combat
            .morale_definition()
            .map(|definition| definition.terms.clone())
        else {
            return rejected_command("the opponent has no surrender terms".to_owned());
        };
        events.push(GameEvent::CombatSurrenderTermsRequested { terms });
        return events;
    }
    events.push(GameEvent::CombatSurrenderResolved { response });
    let mut projected = combat.clone();
    if let Some(morale) = projected
        .battlefield
        .as_mut()
        .and_then(|field| field.morale.as_mut())
    {
        morale.surrender = if response == crate::SurrenderResponse::Accept {
            crate::SurrenderStatus::Accepted
        } else {
            crate::SurrenderStatus::Refused
        };
    }
    if response == crate::SurrenderResponse::Accept {
        let outcome = append_tactical_objectives(&mut events, &mut projected)
            .unwrap_or(CombatOutcome::Victory);
        return append_combat_end(events, &projected, outcome, state);
    }
    let mut projected_state = state.clone();
    projected_state.combat = Some(projected.clone());
    let Some(hp) = state.player_character.as_ref().map(|player| player.hp) else {
        return rejected_command("a player character is required for combat".to_owned());
    };
    let ac = match spell_target_armor_class(&projected_state, ruleset, CombatTarget::Player) {
        Ok(ac) => i16::from(ac),
        Err(reason) => return rejected_command(reason),
    };
    append_enemy_turn(events, &projected_state, &projected, hp, ac, ruleset, rng)
}

pub(super) fn resolve_surrender_demand(
    state: &GameState,
    combat: &CombatState,
    accept: bool,
    ruleset: &RulesetCatalog,
    rng: &mut ChaCha8Rng,
) -> Vec<GameEvent> {
    if combat.surrender_demand_status() != Some(crate::SurrenderDemandStatus::Pending) {
        return rejected_command("there is no pending surrender demand".to_owned());
    }
    let events = vec![
        GameEvent::CombatActionDeclared {
            action: CombatAction::RespondToSurrenderDemand { accept },
        },
        GameEvent::CombatPlayerSurrenderResponded { accepted: accept },
    ];
    if accept {
        return append_combat_end(events, combat, CombatOutcome::Defeat, state);
    }
    let mut projected = combat.clone();
    if let Some(field) = projected.battlefield.as_mut() {
        field.surrender_demand = Some(crate::SurrenderDemandStatus::Refused);
    }
    match append_condition_turn_end(events, state, &projected, CombatTarget::Enemy, ruleset, rng) {
        Ok((events, true)) => events,
        Ok((events, false)) => append_round_advance(events, &projected, state),
        Err(reason) => rejected_command(reason),
    }
}

// Validate the inventory award before consuming the interaction. Both player
// and summoned-helper interactions use the same capacity and stack rules.
pub(super) fn retrieve_interaction_item(
    state: &GameState,
    combat: &CombatState,
    interactable: &ContentId,
    rules: &InventoryRules,
) -> Result<Option<GameEvent>, String> {
    let Some(item) = combat.retrieval_item(interactable) else {
        return Ok(None);
    };
    let command = crate::ItemCommand::AddStack {
        item: item.clone(),
        quantity: 1,
    };
    let events = crate::handle_item_command_with_character(
        &state.inventory,
        &state.equipment,
        rules,
        state.character.as_ref(),
        &command,
    );
    match events.into_iter().next() {
        Some(event @ crate::ItemEvent::StackAdded { .. }) => {
            Ok(Some(GameEvent::Item(Box::new(event))))
        }
        Some(crate::ItemEvent::ItemCommandRejected { reason }) => Err(reason),
        _ => Err("the retrieved item could not be added".to_owned()),
    }
}
