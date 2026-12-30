//! Resolve targeted spell casts and their event batches.

use super::{
    Cell, ChaCha8Rng, CombatTarget, GameEvent, GameState, MagicRules, RulesetCatalog, SpellEffect,
    SpellEffectApplication, TargetedSpellCast, TargetedSpellCastRequest,
    TargetedSpellEffectsContext, append_combat_response, append_pending_enemy_attack_resolution,
    append_pending_hostile_spell_turn_resolution, apply_delayed_spell_check,
    apply_targeted_spell_effects, area_affected_targets_for_spell, delayed_action_spell_minimum,
    dispel_check_roll, duel_cover, effect_contains_held_object_drop,
    effect_contains_held_object_target, magic_rejection, magic_rules_for_state, rejected_command,
    resolve_hostile_spell_cast, resolve_prior_incantato_history, roll_attack_with_mode,
    targeted_magic_command, targeted_spell_casting_time, targeted_spell_reaction_options,
    validate_additional_spell_targets, validate_casting_components,
    validate_condition_cure_selection, validate_magic_command_free_cast,
    validate_metamagic_resources, validate_ritual_spell_cast, validate_targeted_spell_cast,
    validate_targeted_spell_effects,
};

#[expect(
    clippy::too_many_lines,
    reason = "targeted casting validates resources, applies effects, and resolves an active reaction in one audited flow"
)]
pub(super) fn handle_game_targeted_spell_cast(
    state: &GameState,
    ruleset_catalog: &RulesetCatalog,
    magic_rules: &MagicRules,
    request: &TargetedSpellCastRequest,
    rng: &mut ChaCha8Rng,
    foresight: Option<(usize, u8)>,
) -> Vec<GameEvent> {
    if request.ritual {
        if request.target != CombatTarget::Player
            || request.slot_level.is_some()
            || request.free_cast_resource.is_some()
            || request.area_center_feet_from_player.is_some()
            || !request.metamagic_options.is_empty()
            || request.fierce_spell_level_increase > 0
            || request.resistant_spell_level_increase > 0
            || request.condition_to_remove.is_some()
            || request.held_object_target.is_some()
            || request.object_drop_direction.is_some()
        {
            return rejected_command(
                "ritual casts can only target the player without adjustments".to_owned(),
            );
        }
        if let Err(reason) =
            validate_ritual_spell_cast(state, ruleset_catalog, magic_rules, &request.spell)
        {
            return rejected_command(reason);
        }
    }
    if let Err(reason) = validate_targeted_spell_cast(state, request) {
        return rejected_command(reason);
    }

    let active_rules = match magic_rules_for_state(magic_rules, ruleset_catalog, state) {
        Ok(rules) => rules,
        Err(error) => return vec![magic_rejection(&error)],
    };
    let Some(character) = state.character.as_ref() else {
        return rejected_command(
            "targeted spellcasting requires an installed ruleset-aware character".to_owned(),
        );
    };
    let command = targeted_magic_command(request);
    if state
        .combat
        .as_ref()
        .is_some_and(|combat| combat.pending_enemy_spell.is_some())
        && request.free_cast_resource.is_some()
    {
        return rejected_command(
            "a hostile spell reaction must spend an available spell slot".to_owned(),
        );
    }
    if let Err(reason) = validate_magic_command_free_cast(character, ruleset_catalog, &command) {
        return rejected_command(reason);
    }
    let mut magic_events =
        active_rules.handle(&character.spellcasting, &command, &ruleset_catalog.spells);
    if matches!(
        magic_events.as_slice(),
        [crate::MagicEvent::MagicCommandRejected { .. }]
    ) {
        return vec![GameEvent::Magic(Box::new(magic_events))];
    }
    if let Err(reason) = resolve_prior_incantato_history(&mut magic_events, state, ruleset_catalog)
    {
        return rejected_command(reason);
    }
    let Some(resolution) = magic_events.iter().find_map(|event| match event {
        crate::MagicEvent::SpellCastResolved { resolution } => Some(resolution),
        _ => None,
    }) else {
        return rejected_command("the spell did not produce a cast resolution".to_owned());
    };
    let Some(base_spell_level) = ruleset_catalog
        .spells
        .iter()
        .find(|spell| spell.id == resolution.spell)
        .map(|spell| spell.level)
    else {
        return rejected_command("the selected spell is not in the active ruleset".to_owned());
    };
    let spell_has_area_effect = resolution
        .effects
        .iter()
        .any(|effect| matches!(effect, SpellEffect::Area { .. }));
    if !spell_has_area_effect
        && state.combat.as_ref().is_some_and(|combat| {
            combat.barrier_blocks_effect_from(
                CombatTarget::Player,
                request.target,
                Some(base_spell_level),
            )
        })
    {
        return rejected_command("the target is protected by a spell barrier".to_owned());
    }
    if let Err(reason) = validate_casting_components(state, ruleset_catalog, resolution) {
        return rejected_command(reason);
    }
    let resolved_spell_id = resolution.spell.clone();
    if !request.additional_targets.is_empty() {
        let Some(spell) = ruleset_catalog
            .spells
            .iter()
            .find(|spell| spell.id == resolved_spell_id)
        else {
            return rejected_command("the selected spell is not in the active ruleset".to_owned());
        };
        if let Err(reason) = validate_additional_spell_targets(
            state,
            ruleset_catalog,
            spell,
            resolution,
            request.target,
            &request.additional_targets,
        ) {
            return rejected_command(reason);
        }
    }
    if request.target != CombatTarget::Player
        && request.area_center_feet_from_player.is_none()
        && state
            .combat
            .as_ref()
            .is_some_and(|combat| duel_cover(combat, request.target) == crate::Cover::Full)
    {
        return rejected_command("the opponent has full cover from the player".to_owned());
    }
    if let Err(reason) = validate_condition_cure_selection(
        state,
        ruleset_catalog,
        request.target,
        resolution,
        request.condition_to_remove.as_ref(),
    ) {
        return rejected_command(reason);
    }
    if let Err(reason) = validate_metamagic_resources(character, ruleset_catalog, resolution) {
        return rejected_command(reason);
    }
    let casting_time = match targeted_spell_casting_time(
        state,
        ruleset_catalog,
        &resolution.spell,
        request.target,
        resolution.effective_spell_level(),
        resolution.quickened_spell,
        resolution.quickened_spell_action_cantrip_only,
    ) {
        Ok(time) => time,
        Err(reason) => return rejected_command(reason),
    };
    if let Err(reason) =
        validate_targeted_spell_effects(state, ruleset_catalog, request.target, &resolution.effects)
    {
        return rejected_command(reason);
    }
    if let Some(crate::SpellTargets::PointWithin { .. }) = ruleset_catalog
        .spells
        .iter()
        .find(|spell| spell.id == resolution.spell)
        .map(|spell| spell.casting.targets)
        && let Err(reason) = area_affected_targets_for_spell(
            state,
            ruleset_catalog,
            &resolution.spell,
            request.target,
            0,
            request.area_center_feet_from_player,
            true,
        )
    {
        return rejected_command(reason);
    }
    if request.area_center_feet_from_player.is_some()
        && !resolution.effects.iter().any(|effect| {
            matches!(
                effect,
                SpellEffect::Area { .. } | SpellEffect::CreateCombatArea { .. }
            )
        })
    {
        return rejected_command(
            "an area center can only be selected for an area spell".to_owned(),
        );
    }

    let uses_held_object_target = resolution
        .effects
        .iter()
        .any(effect_contains_held_object_target);
    let uses_held_object_drop = resolution
        .effects
        .iter()
        .any(effect_contains_held_object_drop);
    if request.held_object_target.is_some() && !uses_held_object_target {
        return rejected_command(
            "a held-object selection was supplied to a spell without a held-object effect"
                .to_owned(),
        );
    }
    if request.object_drop_direction.is_some() && !uses_held_object_drop {
        return rejected_command(
            "a drop direction was supplied to a spell without a held-object drop effect".to_owned(),
        );
    }

    let mut candidate_rng = rng.clone();
    let mut casting_check = None;
    if casting_time == crate::SpellCastingTime::Action
        && let Some(combat) = state.combat.as_ref().filter(|combat| {
            combat.pending_enemy_attack.is_none() && combat.pending_enemy_spell.is_none()
        })
        && let Some(minimum_roll) =
            delayed_action_spell_minimum(combat, ruleset_catalog, CombatTarget::Player)
    {
        let Some(roll) = roll_attack_with_mode(
            &mut candidate_rng,
            "Spell casting delay",
            0,
            crate::RollMode::Normal,
        ) else {
            return rejected_command("the spell casting delay could not be rolled".to_owned());
        };
        if roll.total >= i16::from(minimum_roll) {
            let pending = crate::PendingDelayedSpell {
                cast: TargetedSpellCast {
                    target: request.target,
                    additional_targets: request.additional_targets.clone(),
                    area_center_feet_from_player: request.area_center_feet_from_player,
                    condition_to_remove: request.condition_to_remove.clone(),
                    held_object_target: request.held_object_target.clone(),
                    object_drop_direction: request.object_drop_direction,
                    magic_events: magic_events.clone(),
                    applications: Vec::new(),
                },
                ready_on_round: combat.round.saturating_add(1),
            };
            let check = GameEvent::CombatSpellCastingChecked {
                spell: resolved_spell_id,
                roll: Box::new(roll),
                delayed: Some(Box::new(pending)),
            };
            let mut projected = state.clone();
            if !apply_delayed_spell_check(&mut projected, &check, ruleset_catalog, magic_rules) {
                return rejected_command("the delayed spell could not be recorded".to_owned());
            }
            let events = match append_combat_response(
                vec![check],
                &projected,
                ruleset_catalog,
                &mut candidate_rng,
                true,
            ) {
                Ok(events) => events,
                Err(reason) => return rejected_command(reason),
            };
            *rng = candidate_rng;
            return events;
        }
        casting_check = Some(GameEvent::CombatSpellCastingChecked {
            spell: resolved_spell_id.clone(),
            roll: Box::new(roll),
            delayed: None,
        });
    }
    let foresight_roll = Cell::new(foresight);
    let context = TargetedSpellEffectsContext {
        ruleset_catalog,
        magic_rules: Some(&active_rules),
        magic_events: &magic_events,
        resolution,
        target: request.target,
        area_center_feet_from_player: request.area_center_feet_from_player,
        condition_to_remove: request.condition_to_remove.as_ref(),
        held_object_target: request.held_object_target.as_ref(),
        object_drop_direction: request.object_drop_direction,
        foresight_roll: Some(&foresight_roll),
    };
    let (mut projected_state, mut applications, mut dice_rolls) =
        match apply_targeted_spell_effects(state, &context, &mut candidate_rng) {
            Ok(result) => result,
            Err(reason) => return rejected_command(reason),
        };
    for target in &request.additional_targets {
        let additional_context = TargetedSpellEffectsContext {
            ruleset_catalog,
            magic_rules: None,
            magic_events: &magic_events,
            resolution,
            target: *target,
            area_center_feet_from_player: None,
            condition_to_remove: None,
            held_object_target: None,
            object_drop_direction: None,
            foresight_roll: Some(&foresight_roll),
        };
        let (next_state, mut target_applications, mut target_rolls) =
            match apply_targeted_spell_effects(
                &projected_state,
                &additional_context,
                &mut candidate_rng,
            ) {
                Ok(result) => result,
                Err(reason) => return rejected_command(reason),
            };
        projected_state = next_state;
        applications.append(&mut target_applications);
        dice_rolls.append(&mut target_rolls);
    }
    let mut selected_roll = if let Some((index, _)) = foresight {
        if foresight_roll.get().is_some() {
            return rejected_command("the spell did not make an eligible roll".into());
        }
        let Some(roll) = applications
            .iter()
            .find_map(|application| match application {
                SpellEffectApplication::RangedSpellAttack { roll, .. }
                | SpellEffectApplication::SavingThrow { roll, .. }
                    if request.target != CombatTarget::Player =>
                {
                    Some(roll.clone())
                }
                SpellEffectApplication::HostileSpellInterruption { check_roll, .. } => {
                    check_roll.as_deref().cloned()
                }
                SpellEffectApplication::DispelResolved { check, .. } => check.clone(),
                SpellEffectApplication::AllSpellsDispelled { attempts } => {
                    attempts.iter().find_map(dispel_check_roll).cloned()
                }
                _ => None,
            })
        else {
            return rejected_command("the spell did not make an eligible roll".into());
        };
        Some((index, roll))
    } else {
        None
    };
    let has_hostile_interruption = applications.iter().any(|application| {
        matches!(
            application,
            SpellEffectApplication::HostileSpellInterruption { .. }
        )
    });
    let hostile_spell_interrupted = applications.iter().any(|application| {
        matches!(
            application,
            SpellEffectApplication::HostileSpellInterruption {
                interrupted: true,
                ..
            }
        )
    });

    let cast = TargetedSpellCast {
        target: request.target,
        additional_targets: request.additional_targets.clone(),
        area_center_feet_from_player: request.area_center_feet_from_player,
        condition_to_remove: request.condition_to_remove.clone(),
        held_object_target: request.held_object_target.clone(),
        object_drop_direction: request.object_drop_direction,
        magic_events,
        applications,
    };
    let mut events = Vec::new();
    events.extend(casting_check);
    events.push(GameEvent::TargetedSpellCast(Box::new(cast)));
    events.extend(dice_rolls.into_iter().map(|roll| {
        if selected_roll
            .as_ref()
            .is_some_and(|(_, expected)| *expected == roll)
        {
            let (index, _) = selected_roll.take().expect("the selected roll exists");
            GameEvent::ForesightSpellRollUsed {
                index,
                roll: Box::new(roll),
            }
        } else {
            GameEvent::DiceRolled {
                roll: Box::new(roll),
            }
        }
    }));

    if let Some(pending) = state
        .combat
        .as_ref()
        .and_then(|combat| combat.pending_enemy_attack.clone())
    {
        if request.target != CombatTarget::Player
            || !pending.available_spells.contains(&resolved_spell_id)
        {
            return rejected_command(
                "the selected spell is not available for this reaction".to_owned(),
            );
        }
        events = match append_pending_enemy_attack_resolution(
            events,
            &projected_state,
            &pending,
            ruleset_catalog,
            &mut candidate_rng,
        ) {
            Ok(events) => events,
            Err(reason) => return rejected_command(reason),
        };
    } else if let Some(pending) = state
        .combat
        .as_ref()
        .and_then(|combat| combat.pending_enemy_spell.as_deref().cloned())
    {
        let targeted_reaction = request.target == CombatTarget::Player
            && targeted_spell_reaction_options(state, ruleset_catalog)
                .is_some_and(|options| options.spell == request.spell);
        if (request.target != CombatTarget::Enemy && !targeted_reaction)
            || request.free_cast_resource.is_some()
            || (!has_hostile_interruption && !targeted_reaction)
        {
            return rejected_command(
                "the selected spell is not available for this hostile spell reaction".to_owned(),
            );
        }
        if hostile_spell_interrupted {
            events = match append_pending_hostile_spell_turn_resolution(
                events,
                &projected_state,
                ruleset_catalog,
                &mut candidate_rng,
            ) {
                Ok(events) => events,
                Err(reason) => return rejected_command(reason),
            };
        } else {
            let (cast, rolls) = match resolve_hostile_spell_cast(
                &projected_state,
                &pending.action,
                pending.casting_save.as_ref(),
                ruleset_catalog,
                &mut candidate_rng,
            ) {
                Ok(resolved) => resolved,
                Err(reason) => return rejected_command(reason),
            };
            events.push(cast);
            events.extend(rolls.into_iter().map(|roll| GameEvent::DiceRolled {
                roll: Box::new(roll),
            }));
            events = match append_pending_hostile_spell_turn_resolution(
                events,
                &projected_state,
                ruleset_catalog,
                &mut candidate_rng,
            ) {
                Ok(events) => events,
                Err(reason) => return rejected_command(reason),
            };
        }
    } else {
        events = match append_combat_response(
            events,
            &projected_state,
            ruleset_catalog,
            &mut candidate_rng,
            casting_time == crate::SpellCastingTime::Action,
        ) {
            Ok(events) => events,
            Err(reason) => return rejected_command(reason),
        };
    }
    if matches!(events.first(), Some(GameEvent::CommandRejected { .. })) {
        return events;
    }
    *rng = candidate_rng;
    events
}
