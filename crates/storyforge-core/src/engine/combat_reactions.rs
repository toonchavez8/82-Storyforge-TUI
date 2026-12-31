//! Resolve prepared counters and hostile spell reactions.

use super::{
    Ability, ChaCha8Rng, CharacterResource, CombatActor, CombatOutcome, CombatState, CombatTarget,
    ContentId, GameEvent, GameState, RulesetCatalog, ability_modifier, action_surge,
    append_additional_opponent_responses, append_combat_end, append_condition_turn_end,
    append_downed_enemy_turn, append_enemy_basic_attack_damage_event, append_enemy_turn,
    append_pending_additional_opponent_attack_resolution, append_round_advance,
    apply_combat_condition_resisted_event, armor_class_with_conditions, attack_hits,
    configured_ability_modifier, configured_derived_value, derive_current_character,
    duel_stabilization_available, event_batch_downed_target, finish_hazard_reaction,
    has_living_additional_opponents, hostile_spell_interruption_options, player_can_react,
    protection_reaction_available, protection_roll_mode, rejected_command,
    resolve_hostile_spell_cast, resolve_hostile_spell_deflection, roll_attack_with_mode, roll_dice,
    spell_deflection_options, spell_target_armor_class, targeted_spell_reaction_options,
};

pub(super) fn counter_ability_modifier(
    state: &GameState,
    ruleset: &RulesetCatalog,
    counter: &crate::CounterDefinition,
) -> Result<i16, String> {
    let derived = derive_current_character(state, ruleset)?
        .ok_or_else(|| "a ruleset-aware character is required to counter".to_owned())?;
    let modifier = derived
        .ability_modifiers
        .get(&counter.ability)
        .ok_or_else(|| "the counter ability is unavailable".to_owned())?;
    i16::try_from(*modifier).map_err(|_| "the counter modifier is out of range".to_owned())
}

pub(super) fn resolve_prepared_counter(
    state: &GameState,
    ruleset: &RulesetCatalog,
    rng: &mut ChaCha8Rng,
) -> Vec<GameEvent> {
    let Some(combat) = state.combat.as_ref() else {
        return rejected_command("there is no active duel".to_owned());
    };
    if !player_can_react(combat, ruleset) {
        return rejected_command("the player cannot take a reaction to counter a spell".to_owned());
    }
    let Some(counter) = combat
        .pending_counter()
        .filter(|counter| counter.known_by(state.character.as_ref()))
    else {
        return rejected_command("no prepared counter matches the pending spell".to_owned());
    };
    let modifier = match counter_ability_modifier(state, ruleset, counter) {
        Ok(modifier) => modifier,
        Err(reason) => return rejected_command(reason),
    };
    let Some(roll) =
        roll_attack_with_mode(rng, "Prepared counter", modifier, crate::RollMode::Normal)
    else {
        return rejected_command("the counter check could not be rolled".to_owned());
    };
    let spell = combat
        .pending_enemy_spell
        .as_ref()
        .unwrap()
        .action
        .spell
        .clone();
    let success = roll.total >= i16::from(counter.difficulty);
    let events = vec![
        GameEvent::DiceRolled {
            roll: Box::new(roll.clone()),
        },
        GameEvent::CombatCounterResolved {
            counter: counter.id.clone(),
            spell,
            roll: Box::new(roll),
            success,
        },
    ];
    if success {
        match append_pending_hostile_spell_turn_resolution(events, state, ruleset, rng) {
            Ok(events) => events,
            Err(reason) => rejected_command(reason),
        }
    } else {
        let mut events = events;
        events.extend(decline_combat_reaction(state, ruleset, rng));
        if events
            .iter()
            .any(|event| matches!(event, GameEvent::CommandRejected { .. }))
        {
            return rejected_command("the hostile spell could not be resolved".to_owned());
        }
        events
    }
}

pub(super) fn decline_combat_reaction(
    state: &GameState,
    ruleset_catalog: &RulesetCatalog,
    rng: &mut ChaCha8Rng,
) -> Vec<GameEvent> {
    if let Some(pending) = state
        .combat
        .as_ref()
        .and_then(|combat| combat.pending_hazard_resistances.first())
    {
        let event = GameEvent::CombatHazardConditionDeclined {
            hazard: pending.hazard.clone(),
        };
        return finish_hazard_reaction(state, ruleset_catalog, rng, event)
            .unwrap_or_else(rejected_command);
    }
    if let Some(events) = decline_additional_opponent_foresight(state, ruleset_catalog, rng) {
        return events;
    }
    if state
        .combat
        .as_ref()
        .is_some_and(|combat| combat.pending_condition_resistance.is_some())
    {
        return match append_pending_hostile_spell_turn_resolution(
            vec![GameEvent::CombatReactionDeclined],
            state,
            ruleset_catalog,
            rng,
        ) {
            Ok(events) => events,
            Err(reason) => rejected_command(reason),
        };
    }
    if let Some(pending) = state
        .combat
        .as_ref()
        .and_then(|combat| combat.pending_protection_attack.clone())
    {
        return match append_pending_protection_attack_resolution(
            vec![GameEvent::CombatReactionDeclined],
            state,
            &pending,
            false,
            ruleset_catalog,
            rng,
        ) {
            Ok(events) => events,
            Err(reason) => rejected_command(reason),
        };
    }
    if let Some(pending) = state
        .combat
        .as_ref()
        .and_then(|combat| combat.pending_enemy_attack.clone())
    {
        return match append_pending_enemy_attack_resolution(
            vec![GameEvent::CombatReactionDeclined],
            state,
            &pending,
            ruleset_catalog,
            rng,
        ) {
            Ok(events) => events,
            Err(reason) => rejected_command(reason),
        };
    }
    let Some(pending) = state
        .combat
        .as_ref()
        .and_then(|combat| combat.pending_enemy_spell.as_deref())
    else {
        return rejected_command("there is no pending combat reaction to decline".to_owned());
    };
    let (cast, rolls) = match resolve_hostile_spell_cast(
        state,
        &pending.action,
        pending.casting_save.as_ref(),
        ruleset_catalog,
        rng,
    ) {
        Ok(resolved) => resolved,
        Err(reason) => return rejected_command(reason),
    };
    let mut events = vec![GameEvent::CombatReactionDeclined, cast];
    events.extend(rolls.into_iter().map(|roll| GameEvent::DiceRolled {
        roll: Box::new(roll),
    }));
    match append_pending_hostile_spell_turn_resolution(events, state, ruleset_catalog, rng) {
        Ok(events) => events,
        Err(reason) => rejected_command(reason),
    }
}

fn decline_additional_opponent_foresight(
    state: &GameState,
    ruleset_catalog: &RulesetCatalog,
    rng: &mut ChaCha8Rng,
) -> Option<Vec<GameEvent>> {
    let combat = state.combat.as_ref()?;
    if combat.pending_additional_opponent_foresight.is_some() {
        return Some(super::resolve_pending_additional_opponent_attack_foresight(
            state,
            None,
            ruleset_catalog,
            rng,
        ));
    }
    combat
        .pending_additional_opponent_condition_foresight
        .is_some()
        .then(|| {
            super::resolve_pending_additional_opponent_condition_foresight(
                state,
                None,
                ruleset_catalog,
                rng,
            )
        })
}

pub(super) fn use_protection_reaction(
    state: &GameState,
    ruleset_catalog: &RulesetCatalog,
    rng: &mut ChaCha8Rng,
) -> Vec<GameEvent> {
    let Some(pending) = state
        .combat
        .as_ref()
        .and_then(|combat| combat.pending_protection_attack.clone())
    else {
        return rejected_command("there is no pending Protection reaction".to_owned());
    };
    match append_pending_protection_attack_resolution(
        vec![GameEvent::CombatProtectionReactionUsed {
            target: pending.target,
        }],
        state,
        &pending,
        true,
        ruleset_catalog,
        rng,
    ) {
        Ok(events) => events,
        Err(reason) => rejected_command(reason),
    }
}

fn append_pending_protection_attack_resolution(
    mut events: Vec<GameEvent>,
    state: &GameState,
    pending: &crate::PendingProtectionAttack,
    use_protection: bool,
    ruleset_catalog: &RulesetCatalog,
    rng: &mut ChaCha8Rng,
) -> Result<Vec<GameEvent>, String> {
    let combat = state
        .combat
        .as_ref()
        .ok_or_else(|| "the pending Protection reaction has no active duel".to_owned())?;
    if combat.pending_protection_attack.as_ref() != Some(pending) {
        return Err("the pending Protection attack no longer matches the encounter".to_owned());
    }
    let crate::CombatTarget::Ally(ally_id) = pending.target else {
        return Err("Protection can only defend an encounter ally".to_owned());
    };
    let Some(ally) = combat
        .allies
        .iter()
        .find(|ally| ally.id == ally_id && ally.hit_points > 0)
    else {
        return Err("the protected ally is no longer conscious".to_owned());
    };
    if use_protection
        && !protection_reaction_available(state, combat, pending.target, ruleset_catalog)
    {
        return Err("Protection is no longer available for this attack".to_owned());
    }
    let attack_mode = if use_protection {
        protection_roll_mode(pending.attack_mode)
    } else {
        pending.attack_mode
    };
    let attack = roll_attack_with_mode(
        rng,
        &format!("{} attack", combat.setup.enemy_name),
        pending.attack_modifier,
        attack_mode,
    )
    .ok_or_else(|| "the enemy attack dice could not be rolled".to_owned())?;
    let hit = attack_hits(&attack, pending.target_ac);
    events.push(GameEvent::DiceRolled {
        roll: Box::new(attack.clone()),
    });
    events.push(GameEvent::CombatAttackResolved {
        attacker: CombatActor::Enemy,
        target: Some(pending.target),
        total: attack.total,
        target_ac: pending.target_ac,
        hit,
    });
    if hit {
        let damage = roll_dice(rng, &combat.setup.enemy_damage)
            .ok_or_else(|| "the enemy damage dice could not be rolled".to_owned())?;
        events.push(GameEvent::DiceRolled {
            roll: Box::new(damage.clone()),
        });
        append_enemy_basic_attack_damage_event(
            &mut events,
            state,
            ruleset_catalog,
            i32::from(damage.total.max(0)),
            pending.target,
            ally.hit_points,
            rng,
        )?;
    }
    let (events, ended) = append_condition_turn_end(
        events,
        state,
        combat,
        CombatTarget::Enemy,
        ruleset_catalog,
        rng,
    )?;
    if ended {
        return Ok(events);
    }
    if combat.setup.additional_opponents.is_empty() {
        Ok(append_round_advance(events, combat, state))
    } else {
        append_additional_opponent_responses(events, state, combat, ruleset_catalog, rng, None)
    }
}

pub(super) fn deflect_pending_hostile_spell(
    state: &GameState,
    redirect_target: Option<CombatTarget>,
    ruleset_catalog: &RulesetCatalog,
    rng: &mut ChaCha8Rng,
) -> Vec<GameEvent> {
    let (deflection, rolls) =
        match resolve_hostile_spell_deflection(state, redirect_target, ruleset_catalog, rng) {
            Ok(resolved) => resolved,
            Err(reason) => return rejected_command(reason),
        };
    let mut events = vec![deflection];
    events.extend(rolls.into_iter().map(|roll| GameEvent::DiceRolled {
        roll: Box::new(roll),
    }));
    match append_pending_hostile_spell_turn_resolution(events, state, ruleset_catalog, rng) {
        Ok(events) => events,
        Err(reason) => rejected_command(reason),
    }
}

pub(super) fn append_pending_hostile_spell_turn_resolution(
    events: Vec<GameEvent>,
    state: &GameState,
    ruleset_catalog: &RulesetCatalog,
    rng: &mut ChaCha8Rng,
) -> Result<Vec<GameEvent>, String> {
    let combat = state
        .combat
        .as_ref()
        .ok_or_else(|| "the pending hostile spell has no active duel".to_owned())?;
    if events.iter().any(|event| {
        matches!(
            event,
            GameEvent::CombatHostileSpellCast(cast)
                if cast.condition_resistance.is_some()
        )
    }) {
        return Ok(events);
    }
    if event_batch_downed_target(&events, CombatTarget::Player) {
        return Ok(append_combat_end(
            events,
            combat,
            CombatOutcome::Defeat,
            state,
        ));
    }
    if event_batch_downed_target(&events, CombatTarget::Enemy) {
        return Ok(append_combat_end(
            events,
            combat,
            CombatOutcome::Victory,
            state,
        ));
    }
    let (events, ended) = append_condition_turn_end(
        events,
        state,
        combat,
        CombatTarget::Enemy,
        ruleset_catalog,
        rng,
    )?;
    if ended {
        return Ok(events);
    }
    if !combat.setup.additional_opponents.is_empty() {
        return append_additional_opponent_responses(
            events,
            state,
            combat,
            ruleset_catalog,
            rng,
            None,
        );
    }
    Ok(append_round_advance(events, combat, state))
}

pub(super) fn resist_pending_combat_condition(
    state: &GameState,
    condition: &ContentId,
    ruleset_catalog: &RulesetCatalog,
    rng: &mut ChaCha8Rng,
) -> Vec<GameEvent> {
    if let Some(pending) = state
        .combat
        .as_ref()
        .and_then(|combat| combat.pending_hazard_resistances.first())
    {
        if pending.condition != *condition {
            return rejected_command(
                "the selected condition is not available for resistance".to_owned(),
            );
        }
        let Some(previous_resource) = derive_current_character(state, ruleset_catalog)
            .ok()
            .flatten()
            .and_then(|character| character.resources.get(&pending.resource).copied())
        else {
            return rejected_command("the condition-resistance resource is unavailable".to_owned());
        };
        let Some(current) = previous_resource.current.checked_sub(1) else {
            return rejected_command("no condition-resistance uses remain".to_owned());
        };
        let event = GameEvent::CombatHazardConditionResisted {
            pending: pending.clone(),
            previous_resource,
            current_resource: CharacterResource {
                current,
                maximum: previous_resource.maximum,
            },
        };
        return finish_hazard_reaction(state, ruleset_catalog, rng, event)
            .unwrap_or_else(rejected_command);
    }
    let Some(combat) = state.combat.as_ref() else {
        return rejected_command("there is no active duel".to_owned());
    };
    let Some(pending) = combat.pending_condition_resistance.as_ref() else {
        return rejected_command("there is no pending condition to resist".to_owned());
    };
    if combat.player_reaction_used || !pending.conditions.contains(condition) {
        return rejected_command(
            "the selected condition is not available for resistance".to_owned(),
        );
    }
    if state.character.is_none() {
        return rejected_command("condition resistance requires an installed character".to_owned());
    }
    let Some(previous_resource) = derive_current_character(state, ruleset_catalog)
        .ok()
        .flatten()
        .and_then(|derived| derived.resources.get(&pending.resource).copied())
    else {
        return rejected_command("the condition-resistance resource is unavailable".to_owned());
    };
    let Some(current_value) = previous_resource.current.checked_sub(1) else {
        return rejected_command("no condition-resistance uses remain".to_owned());
    };
    let current_resource = crate::CharacterResource {
        current: current_value,
        maximum: previous_resource.maximum,
    };
    let mut current_conditions = combat.conditions.clone();
    current_conditions.retain(|active| {
        active.target != CombatTarget::Player
            || active.condition != *condition
            || active.source_spell.as_ref() != Some(&pending.source_spell)
    });
    let event = GameEvent::CombatConditionResisted {
        source_spell: pending.source_spell.clone(),
        condition: condition.clone(),
        resource: pending.resource.clone(),
        previous_resource,
        current_resource,
        previous_conditions: combat.conditions.clone(),
        current_conditions,
    };
    let mut projected = state.clone();
    if let Err(reason) =
        apply_combat_condition_resisted_event(&mut projected, &event, ruleset_catalog)
    {
        return rejected_command(reason);
    }
    match append_pending_hostile_spell_turn_resolution(vec![event], state, ruleset_catalog, rng) {
        Ok(events) => events,
        Err(reason) => rejected_command(reason),
    }
}

pub(super) fn append_enemy_spell_reaction_offer(
    events: &mut Vec<GameEvent>,
    state: &GameState,
    turn_combat: &CombatState,
    action: &crate::DuelHostileSpellAction,
    casting_save: Option<&crate::HostileSpellcastingSave>,
    ruleset_catalog: &RulesetCatalog,
) -> bool {
    let pending = crate::PendingEnemySpell {
        action: action.clone(),
        casting_save: casting_save.cloned(),
    };
    let mut pending_state = state.clone();
    pending_state.combat = Some(turn_combat.clone());
    let Some(combat) = pending_state.combat.as_mut() else {
        return false;
    };
    combat.pending_enemy_spell = Some(Box::new(pending.clone()));
    if pending_state
        .combat
        .as_ref()
        .and_then(CombatState::pending_counter)
        .is_none_or(|counter| {
            !player_can_react(turn_combat, ruleset_catalog)
                || !counter.known_by(pending_state.character.as_ref())
                || counter_ability_modifier(&pending_state, ruleset_catalog, counter).is_err()
        })
        && spell_deflection_options(&pending_state, ruleset_catalog).is_none()
        && hostile_spell_interruption_options(&pending_state, ruleset_catalog).is_none()
        && targeted_spell_reaction_options(&pending_state, ruleset_catalog).is_none()
    {
        return false;
    }
    events.push(GameEvent::CombatHostileSpellReactionOffered {
        pending: Box::new(pending),
    });
    true
}

pub(super) fn append_pending_enemy_attack_resolution(
    mut events: Vec<GameEvent>,
    state: &GameState,
    pending: &crate::PendingEnemyAttack,
    ruleset_catalog: &RulesetCatalog,
    rng: &mut ChaCha8Rng,
) -> Result<Vec<GameEvent>, String> {
    let combat = state
        .combat
        .as_ref()
        .ok_or_else(|| "the pending enemy attack has no active duel".to_owned())?;
    if pending.attacker_opponent.is_some() {
        return append_pending_additional_opponent_attack_resolution(
            events,
            state,
            pending,
            ruleset_catalog,
            rng,
        );
    }
    let player = state
        .player_character
        .as_ref()
        .ok_or_else(|| "the pending enemy attack has no player character".to_owned())?;
    let target_ac = spell_target_armor_class(state, ruleset_catalog, CombatTarget::Player)?;
    let hit = attack_hits(&pending.roll, target_ac);
    events.push(GameEvent::CombatAttackResolved {
        attacker: CombatActor::Enemy,
        target: Some(CombatTarget::Player),
        total: pending.roll.total,
        target_ac,
        hit,
    });
    if hit {
        let damage = roll_dice(rng, &combat.setup.enemy_damage)
            .ok_or_else(|| "the enemy damage dice could not be rolled".to_owned())?;
        let rolled_damage = i32::from(damage.total.max(0));
        events.push(GameEvent::DiceRolled {
            roll: Box::new(damage),
        });
        let remaining_hp = append_enemy_basic_attack_damage_event(
            &mut events,
            state,
            ruleset_catalog,
            rolled_damage,
            CombatTarget::Player,
            player.hp,
            rng,
        )?;
        if remaining_hp <= 0 {
            return Ok(append_combat_end(
                events,
                combat,
                CombatOutcome::Defeat,
                state,
            ));
        }
    }
    let (events, ended) = append_condition_turn_end(
        events,
        state,
        combat,
        CombatTarget::Enemy,
        ruleset_catalog,
        rng,
    )?;
    if ended {
        return Ok(events);
    }
    if !combat.setup.additional_opponents.is_empty() {
        return append_additional_opponent_responses(
            events,
            state,
            combat,
            ruleset_catalog,
            rng,
            None,
        );
    }
    Ok(append_round_advance(events, combat, state))
}

pub(super) fn append_combat_response(
    mut events: Vec<GameEvent>,
    state: &GameState,
    ruleset_catalog: &RulesetCatalog,
    rng: &mut ChaCha8Rng,
    end_player_turn: bool,
) -> Result<Vec<GameEvent>, String> {
    let Some(combat) = state.combat.as_ref() else {
        return Ok(events);
    };
    if end_player_turn && let Some(response) = action_surge::finish_turn_action(&events, combat) {
        if response.defer_enemy_turn {
            return Ok(response.events);
        }
        let mut projected_state = state.clone();
        projected_state.combat = Some(response.combat);
        return append_combat_response(
            response.events,
            &projected_state,
            ruleset_catalog,
            rng,
            true,
        );
    }
    if combat.enemy_hp <= 0 {
        if has_living_additional_opponents(&events, combat) {
            return append_downed_enemy_turn(events, state, combat, ruleset_catalog, rng);
        }
        if event_batch_downed_target(&events, CombatTarget::Enemy) {
            return Ok(events);
        }
        if duel_stabilization_available(state, ruleset_catalog) {
            return append_downed_enemy_turn(events, state, combat, ruleset_catalog, rng);
        }
        return Ok(append_combat_end(
            events,
            combat,
            CombatOutcome::Victory,
            state,
        ));
    }
    if state
        .player_character
        .as_ref()
        .is_some_and(|character| character.hp <= 0)
    {
        return Ok(append_combat_end(
            events,
            combat,
            CombatOutcome::Defeat,
            state,
        ));
    }
    if !end_player_turn {
        return Ok(events);
    }
    let Some(player) = state.player_character.as_ref() else {
        return Err("a player character is required for combat".to_owned());
    };
    let derived = derive_current_character(state, ruleset_catalog)?;
    let dexterity_modifier = match configured_ability_modifier(derived.as_ref(), Ability::Dexterity)
    {
        Ok(Some(modifier)) => modifier,
        Ok(None) => i16::from(ability_modifier(player.abilities.dexterity)),
        Err(reason) => return Err(reason),
    };
    let base_player_ac = configured_derived_value(derived.as_ref(), "core.derived.armor_class")
        .unwrap_or_else(|| 10 + i32::from(dexterity_modifier))
        .try_into()
        .map_err(|_| "derived armor class exceeds the supported range".to_owned())?;
    let Some(combat) = state.combat.as_ref() else {
        return Err("the duel ended during action resolution".to_owned());
    };
    let player_ac = armor_class_with_conditions(
        base_player_ac,
        &combat.conditions,
        ruleset_catalog,
        CombatTarget::Player,
    )?;
    events = append_enemy_turn(
        events,
        state,
        combat,
        player.hp,
        i16::from(player_ac),
        ruleset_catalog,
        rng,
    );
    Ok(events)
}
