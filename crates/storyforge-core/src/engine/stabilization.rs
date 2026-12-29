//! Validate stabilization targets and resolve stabilization checks.

use super::{
    Ability, ChaCha8Rng, CombatAction, CombatState, CombatTarget, DiceGroup, DiceRollRequest,
    GameEvent, GameState, RulesetCatalog, ability_modifier, append_enemy_turn,
    armor_class_with_conditions, armor_impairs_ability, condition_check_mode,
    condition_prevents_actions, condition_skill_check_disadvantage, configured_ability_modifier,
    configured_derived_value, derive_current_character, equipped_skill_disadvantage,
    foresight_combat, proficient_ability_check_d20_floor, rejected_command,
    scene_check_skill_modifier, set_target_hit_points, target_hit_points,
};

pub(crate) fn validate_stabilize_target(
    state: &GameState,
    ruleset_catalog: &RulesetCatalog,
    target: CombatTarget,
) -> Result<(), String> {
    let combat = state
        .combat
        .as_ref()
        .ok_or_else(|| "stabilization requires an active duel".to_owned())?;
    let player_hp = state
        .player_character
        .as_ref()
        .map_or(0, |character| character.hp);
    let (hit_points, _) = target_hit_points(state, ruleset_catalog, target)?;
    if hit_points != 0 || combat.life_state(target, player_hp) != crate::CombatLifeState::Downed {
        return Err("the selected being is not downed at 0 hit points".to_owned());
    }
    let living_being = match target {
        CombatTarget::Player => state.player_character.is_some(),
        CombatTarget::Enemy => combat.setup.opponent.is_some_and(|opponent| {
            matches!(
                opponent.kind,
                crate::DuelCreatureKind::Living
                    | crate::DuelCreatureKind::Beast
                    | crate::DuelCreatureKind::Boggart
            )
        }),
        CombatTarget::AdditionalOpponent(id) => combat
            .setup
            .additional_opponents
            .iter()
            .find(|opponent| opponent.id == id)
            .is_some_and(|opponent| {
                matches!(
                    opponent.targeting.kind,
                    crate::DuelCreatureKind::Living
                        | crate::DuelCreatureKind::Beast
                        | crate::DuelCreatureKind::Boggart
                )
            }),
        // Encounter allies represent participating living characters.
        CombatTarget::Ally(id) => combat
            .setup
            .battlefield
            .as_ref()
            .is_some_and(|field| field.allies.iter().any(|ally| ally.id == id)),
    };
    if !living_being {
        return Err("the selected target is not a living being".to_owned());
    }
    Ok(())
}

pub(super) fn active_stabilization_check<'a>(
    combat: &'a CombatState,
    ruleset_catalog: &'a RulesetCatalog,
) -> Option<(&'a crate::CombatCondition, &'a crate::StabilizationCheck)> {
    combat
        .conditions
        .iter()
        .filter(|active| active.target == CombatTarget::Enemy && active.rounds_remaining > 0)
        .find_map(|active| {
            let definition = ruleset_catalog
                .conditions
                .iter()
                .find(|definition| definition.id == active.condition)?;
            Some((active, definition.stabilization_check.as_ref()?))
        })
}

pub(super) fn duel_stabilization_available(
    state: &GameState,
    ruleset_catalog: &RulesetCatalog,
) -> bool {
    let Some(combat) = state.combat.as_ref() else {
        return false;
    };
    combat.outcome.is_none()
        && combat.enemy_hp == 0
        && combat.pending_enemy_attack.is_none()
        && combat.pending_enemy_spell.is_none()
        && combat.life_state(
            CombatTarget::Enemy,
            state
                .player_character
                .as_ref()
                .map_or(0, |character| character.hp),
        ) == crate::CombatLifeState::Downed
        && combat.setup.opponent.is_some_and(|opponent| {
            matches!(
                opponent.kind,
                crate::DuelCreatureKind::Living
                    | crate::DuelCreatureKind::Beast
                    | crate::DuelCreatureKind::Boggart
            )
        })
        && state
            .player_character
            .as_ref()
            .is_some_and(|character| character.hp > 0)
        && !condition_prevents_actions(combat, CombatTarget::Player, ruleset_catalog)
        && active_stabilization_check(combat, ruleset_catalog).is_some()
}

pub(super) fn stabilization_check_request(
    state: &GameState,
    ruleset_catalog: &RulesetCatalog,
    check: &crate::StabilizationCheck,
) -> Result<DiceRollRequest, String> {
    let player = state
        .player_character
        .as_ref()
        .ok_or_else(|| "a player character is required for a stabilization check".to_owned())?;
    let derived = derive_current_character(state, ruleset_catalog)?;
    let ability_modifier = match configured_ability_modifier(derived.as_ref(), check.ability)? {
        Some(modifier) => modifier,
        None => i16::from(ability_modifier(player.abilities.get(check.ability))),
    };
    let skill_modifier =
        scene_check_skill_modifier(state, derived.as_ref(), ruleset_catalog, Some(&check.skill))?;
    let modifier = ability_modifier.saturating_add(skill_modifier);
    let skill_title = ruleset_catalog
        .skills
        .iter()
        .find(|skill| skill.id == check.skill)
        .map(|skill| skill.title.as_str())
        .ok_or_else(|| format!("stabilization check uses unknown skill `{}`", check.skill))?;
    Ok(DiceRollRequest {
        label: format!("{skill_title} stabilization check"),
        dice: vec![DiceGroup {
            count: 1,
            sides: 20,
        }],
        modifier,
        mode: condition_check_mode(
            state,
            ruleset_catalog,
            check.ability,
            check.mode,
            condition_skill_check_disadvantage(
                state,
                ruleset_catalog,
                check.ability,
                Some(&check.skill),
            ) || armor_impairs_ability(state, ruleset_catalog, check.ability)
                || equipped_skill_disadvantage(state, ruleset_catalog, Some(&check.skill)),
        ),
        drop_lowest: 0,
        drop_highest: 0,
        d20_floor: proficient_ability_check_d20_floor(
            state,
            ruleset_catalog,
            check.ability,
            Some(&check.skill),
        ),
    })
}

pub(super) fn resolve_stabilization_action(
    state: &GameState,
    ruleset_catalog: &RulesetCatalog,
    rng: &mut ChaCha8Rng,
    foresight: Option<(usize, u8)>,
) -> Vec<GameEvent> {
    if !duel_stabilization_available(state, ruleset_catalog) {
        return rejected_command(
            "stabilization requires a downed living opponent with an active stabilization condition"
                .to_owned(),
        );
    }
    let Some(combat) = state.combat.as_ref() else {
        return rejected_command("there is no active duel".to_owned());
    };
    let Some((active, check)) = active_stabilization_check(combat, ruleset_catalog) else {
        return rejected_command("the target has no active stabilization check".to_owned());
    };
    let Ok(request) = stabilization_check_request(state, ruleset_catalog, check) else {
        return rejected_command("the stabilization check is not configured correctly".to_owned());
    };
    let mut candidate_rng = rng.clone();
    let Some((roll, roll_event)) =
        foresight_combat::roll_check(&mut candidate_rng, &request, foresight)
    else {
        return rejected_command("the stabilization check could not be rolled".to_owned());
    };
    let success = roll.total >= i16::from(check.dc);
    let (previous_hit_points, maximum_hit_points) =
        match target_hit_points(state, ruleset_catalog, CombatTarget::Enemy) {
            Ok(hit_points) => hit_points,
            Err(reason) => return rejected_command(reason),
        };
    let current_hit_points = if success {
        previous_hit_points
            .saturating_add(i32::from(check.hit_points_on_success))
            .min(maximum_hit_points)
    } else {
        previous_hit_points
    };
    let mut events = vec![
        GameEvent::CombatActionDeclared {
            action: CombatAction::AttemptStabilization,
        },
        roll_event,
        GameEvent::CombatStabilizationCheckResolved {
            condition: active.condition.clone(),
            total: roll.total,
            dc: check.dc,
            success,
            previous_hit_points,
            current_hit_points,
        },
    ];
    let mut projected = state.clone();
    if let Err(reason) =
        set_target_hit_points(&mut projected, CombatTarget::Enemy, current_hit_points)
    {
        return rejected_command(reason);
    }
    let Some(projected_combat) = projected.combat.as_ref() else {
        return rejected_command("there is no active duel".to_owned());
    };
    let derived = match derive_current_character(&projected, ruleset_catalog) {
        Ok(derived) => derived,
        Err(reason) => return rejected_command(reason),
    };
    let Some(player) = projected.player_character.as_ref() else {
        return rejected_command("a player character is required for combat".to_owned());
    };
    let dexterity_modifier = match configured_ability_modifier(derived.as_ref(), Ability::Dexterity)
    {
        Ok(Some(modifier)) => modifier,
        Ok(None) => i16::from(ability_modifier(player.abilities.dexterity)),
        Err(reason) => return rejected_command(reason),
    };
    let base_player_ac = configured_derived_value(derived.as_ref(), "core.derived.armor_class")
        .unwrap_or_else(|| 10 + i32::from(dexterity_modifier));
    let Ok(base_player_ac) = base_player_ac.try_into() else {
        return rejected_command("derived armor class exceeds the supported range".to_owned());
    };
    let player_ac = match armor_class_with_conditions(
        base_player_ac,
        &projected_combat.conditions,
        ruleset_catalog,
        CombatTarget::Player,
    ) {
        Ok(armor_class) => i16::from(armor_class),
        Err(reason) => return rejected_command(reason),
    };
    events = append_enemy_turn(
        events,
        &projected,
        projected_combat,
        player.hp,
        player_ac,
        ruleset_catalog,
        &mut candidate_rng,
    );
    if matches!(events.first(), Some(GameEvent::CommandRejected { .. })) {
        return events;
    }
    *rng = candidate_rng;
    events
}

pub(super) fn stabilization_check_event_is_valid(
    state: &GameState,
    prior_events: &[GameEvent],
    ruleset_catalog: &RulesetCatalog,
    event: &GameEvent,
) -> bool {
    let GameEvent::CombatStabilizationCheckResolved {
        condition,
        total,
        dc,
        success,
        previous_hit_points,
        current_hit_points,
    } = event
    else {
        return false;
    };
    let action_is_stabilization = prior_events.iter().rev().find_map(|event| match event {
        GameEvent::CombatActionDeclared { action } => Some(*action),
        _ => None,
    }) == Some(CombatAction::AttemptStabilization);
    if !action_is_stabilization || !duel_stabilization_available(state, ruleset_catalog) {
        return false;
    }
    let Some(combat) = state.combat.as_ref() else {
        return false;
    };
    let Some((active, check)) = active_stabilization_check(combat, ruleset_catalog) else {
        return false;
    };
    let Ok(request) = stabilization_check_request(state, ruleset_catalog, check) else {
        return false;
    };
    let Some(roll) = prior_events.iter().rev().find_map(|event| match event {
        GameEvent::DiceRolled { roll } | GameEvent::ForesightCombatRollUsed { roll, .. } => {
            Some(roll.as_ref())
        }
        _ => None,
    }) else {
        return false;
    };
    let expected_success = roll.total >= i16::from(check.dc);
    let Ok((expected_previous_hit_points, maximum_hit_points)) =
        target_hit_points(state, ruleset_catalog, CombatTarget::Enemy)
    else {
        return false;
    };
    let expected_current_hit_points = if expected_success {
        expected_previous_hit_points
            .saturating_add(i32::from(check.hit_points_on_success))
            .min(maximum_hit_points)
    } else {
        expected_previous_hit_points
    };
    active.condition == *condition
        && (roll.request == request || foresight_combat::matches_roll(roll, &request))
        && roll.total == *total
        && *dc == check.dc
        && *success == expected_success
        && *previous_hit_points == expected_previous_hit_points
        && *current_hit_points == expected_current_hit_points
}
