//! Replays items magic events.

use super::super::super::{
    CombatAction, CombatTarget, GameEvent, SpellCastSource,
    apply_deferred_nonverbal_hostile_spell_condition, apply_delayed_spell_check,
    apply_delayed_spell_completion, apply_hazard_condition, apply_hazard_reaction,
    apply_hostile_spell_casting_check, apply_hostile_spell_deflection_event,
    apply_hostile_spell_interruption_application_with_condition_timing,
    apply_spell_effect_application, break_sustaining_effects_on_cast, magic_rules_for_state,
    player_spell_effects, resolve_flexible_casting, scene_flag_spell_updates,
    shop_location_rejection, should_defer_nonverbal_hostile_spell_condition,
    spell_damage_feature_dice, targeted_spell_casting_time, validate_additional_spell_targets,
    validate_forceful_magic_bonus_order,
};
use super::super::{
    apply_combat_condition_resisted_event, apply_hostile_spell_cast_event, consume_free_spell_cast,
    consume_metamagic_resources, validate_casting_components,
    validate_free_spell_cast_resource_for_resolution, validate_metamagic_resources,
};
use super::{ReplayContext, ReplayStep};

#[expect(
    clippy::too_many_lines,
    reason = "keeps related event validation and state updates together"
)]
pub(super) fn apply(
    context: &mut ReplayContext<'_>,
    event_index: usize,
    event: &GameEvent,
) -> ReplayStep {
    let state = &mut *context.state;
    let events = context.events;
    let inventory_rules = context.inventory_rules;
    let loot_rules = context.loot_rules;
    let ruleset_catalog = context.ruleset_catalog;
    let magic_rules = context.magic_rules;
    let shop_locations = context.shop_locations;
    let regions = context.regions;
    match event {
        GameEvent::CharacterStartingMoneyGranted {
            amount,
            previous,
            current,
        } => {
            let character_grant = state
                .character
                .as_ref()
                .map(|character| character.starting_money);
            if character_grant != Some(*amount)
                || state.money != *previous
                || previous.checked_add(*amount).ok() != Some(*current)
            {
                return ReplayStep::Stop;
            }
            state.money = *current;
        }
        GameEvent::Item(item_event) => match item_event.as_ref() {
            crate::ItemEvent::StartingItemClaimed { .. } => {
                if let Some(character) = state.character.as_mut() {
                    crate::item_command::apply_starting_item_claim(
                        &mut state.inventory,
                        &mut state.equipment,
                        inventory_rules,
                        character,
                        item_event,
                    );
                }
            }
            crate::ItemEvent::ItemPurchased { quote, .. } => {
                if shop_location_rejection(state, quote.shop(), shop_locations).is_none()
                    && quote.regional_adjustment() == regions.shop_adjustment(state, quote.shop())
                {
                    crate::commerce::apply_purchase_event(state, inventory_rules, item_event);
                }
            }
            crate::ItemEvent::ItemSold { quote, .. } => {
                if shop_location_rejection(state, quote.shop(), shop_locations).is_none() {
                    crate::commerce::apply_sale_event(state, inventory_rules, item_event);
                }
            }
            crate::ItemEvent::LootClaimed { .. } => {
                crate::loot::apply_loot_claim_event(state, inventory_rules, loot_rules, item_event);
            }
            _ => crate::apply_item_events_with_character(
                &mut state.inventory,
                &mut state.equipment,
                inventory_rules,
                state.character.as_ref(),
                std::slice::from_ref(item_event.as_ref()),
            ),
        },
        GameEvent::Magic(magic_events) => {
            let is_standalone_ritual_cast = magic_events.len() == 1
                && magic_events
                    .iter()
                    .find_map(|event| match event {
                        crate::MagicEvent::SpellCastResolved { resolution } => Some(resolution),
                        _ => None,
                    })
                    .is_some_and(|resolution| {
                        resolution.slot_level.is_some()
                            && resolution.free_cast_resource.is_none()
                            && ruleset_catalog
                                .spells
                                .iter()
                                .find(|spell| spell.id == resolution.spell)
                                .is_some_and(|spell| spell.ritual)
                    });
            if is_standalone_ritual_cast {
                return ReplayStep::SkipCleanup;
            }
            let active_rules = magic_rules_for_state(magic_rules, ruleset_catalog, state);
            if let (Some(character), Ok(mut active_rules)) =
                (state.character.as_ref(), active_rules)
            {
                if let Some(GameEvent::LongRestCantripExchange { exchange, .. }) = events
                    .iter()
                    .take(2)
                    .find(|event| matches!(event, GameEvent::LongRestCantripExchange { .. }))
                    && matches!(
                        magic_events.as_slice(),
                        [crate::MagicEvent::SpellReplaced { previous, replacement, .. }]
                            if previous == &exchange.previous && replacement == &exchange.replacement
                    )
                {
                    // The outer replay path has already verified the complete rest batch.
                    active_rules.set_learning_window_open(true);
                }
                let mut spellcasting = character.spellcasting.clone();
                if active_rules
                    .apply_events(&mut spellcasting, magic_events, &ruleset_catalog.spells)
                    .is_err()
                {
                    return ReplayStep::SkipCleanup;
                }

                let flag_updates = magic_events
                    .iter()
                    .find_map(|event| match event {
                        crate::MagicEvent::SpellCastResolved { resolution } => Some(resolution),
                        _ => None,
                    })
                    .map_or_else(
                        || Ok(Vec::new()),
                        |resolution| {
                            if state.combat.is_some() {
                                Err(crate::MagicError::CombatEncounterActive)
                            } else {
                                scene_flag_spell_updates(&state.flags, resolution)
                            }
                        },
                    );

                let Ok(flag_updates) = flag_updates else {
                    return ReplayStep::SkipCleanup;
                };
                let Some(resolution) = magic_events.iter().find_map(|event| match event {
                    crate::MagicEvent::SpellCastResolved { resolution } => Some(resolution),
                    _ => None,
                }) else {
                    if let [
                        crate::MagicEvent::SpellReplaced {
                            previous,
                            replacement,
                            ..
                        },
                    ] = magic_events.as_slice()
                        && let Some(legacy) = state.player_character.as_mut()
                    {
                        for spell in legacy
                            .spellcasting
                            .known_cantrips
                            .iter_mut()
                            .chain(&mut legacy.spellcasting.known_spells)
                        {
                            if spell == previous {
                                spell.clone_from(replacement);
                            }
                        }
                    }
                    if matches!(
                        magic_events.as_slice(),
                        [crate::MagicEvent::PreparedSpellsChanged { .. }]
                    ) && let Some(legacy) = state.player_character.as_mut()
                    {
                        legacy
                            .spellcasting
                            .prepared_spells
                            .clone_from(&spellcasting.prepared_spells);
                    }
                    if let Some(character) = state.character.as_mut() {
                        character.spellcasting = spellcasting;
                    }
                    for (key, value) in flag_updates {
                        state.flags.insert(key, value);
                    }
                    return ReplayStep::SkipCleanup;
                };
                let mut updated_character = character.clone();
                updated_character.spellcasting = spellcasting;
                if validate_casting_components(state, ruleset_catalog, resolution).is_err()
                    || validate_free_spell_cast_resource_for_resolution(
                        character,
                        ruleset_catalog,
                        resolution,
                    )
                    .is_err()
                    || consume_free_spell_cast(&mut updated_character, ruleset_catalog, resolution)
                        .is_err()
                    || validate_metamagic_resources(character, ruleset_catalog, resolution).is_err()
                    || consume_metamagic_resources(&mut updated_character, resolution).is_err()
                {
                    return ReplayStep::SkipCleanup;
                }
                state.character = Some(updated_character);
                for (key, value) in flag_updates {
                    state.flags.insert(key, value);
                }
            }
        }
        GameEvent::FlexibleCastingResolved { resolution } => {
            let Ok(expected) = resolve_flexible_casting(state, ruleset_catalog, resolution.action)
            else {
                return ReplayStep::SkipCleanup;
            };
            if expected != **resolution {
                return ReplayStep::SkipCleanup;
            }
            let Some(character) = state.character.as_mut() else {
                return ReplayStep::SkipCleanup;
            };
            character.resources.insert(
                resolution.sorcery_point_resource.clone(),
                resolution.current_sorcery_points,
            );
            character
                .spellcasting
                .slots
                .clone_from(&resolution.current_spell_slots);
            character
                .spellcasting
                .temporary_slots
                .clone_from(&resolution.current_temporary_slots);
            if let Some(combat) = state.combat.as_mut() {
                combat.bonus_action_used = true;
            }
        }
        GameEvent::TargetedSpellCast(cast) => {
            let reaction_was_pending = state.combat.as_ref().is_some_and(|combat| {
                combat.pending_enemy_attack.is_some() || combat.pending_enemy_spell.is_some()
            });
            let Some(character) = state.character.as_ref() else {
                return ReplayStep::SkipCleanup;
            };
            let Ok(active_rules) = magic_rules_for_state(magic_rules, ruleset_catalog, state)
            else {
                return ReplayStep::SkipCleanup;
            };
            let mut spellcasting = character.spellcasting.clone();
            if active_rules
                .apply_events(
                    &mut spellcasting,
                    &cast.magic_events,
                    &ruleset_catalog.spells,
                )
                .is_err()
            {
                return ReplayStep::SkipCleanup;
            }
            let Some(resolution) = cast.magic_events.iter().find_map(|event| match event {
                crate::MagicEvent::SpellCastResolved { resolution } => Some(resolution),
                _ => None,
            }) else {
                return ReplayStep::SkipCleanup;
            };
            if !cast.additional_targets.is_empty() {
                let Some(spell) = ruleset_catalog
                    .spells
                    .iter()
                    .find(|spell| spell.id == resolution.spell)
                else {
                    return ReplayStep::SkipCleanup;
                };
                if validate_additional_spell_targets(
                    state,
                    ruleset_catalog,
                    spell,
                    resolution,
                    cast.target,
                    &cast.additional_targets,
                )
                .is_err()
                {
                    return ReplayStep::SkipCleanup;
                }
            }
            let Ok(casting_time) = targeted_spell_casting_time(
                state,
                ruleset_catalog,
                &resolution.spell,
                cast.target,
                resolution.effective_spell_level(),
                resolution.quickened_spell,
                resolution.quickened_spell_action_cantrip_only,
            ) else {
                return ReplayStep::SkipCleanup;
            };
            if validate_casting_components(state, ruleset_catalog, resolution).is_err()
                || validate_free_spell_cast_resource_for_resolution(
                    character,
                    ruleset_catalog,
                    resolution,
                )
                .is_err()
                || validate_metamagic_resources(character, ruleset_catalog, resolution).is_err()
            {
                return ReplayStep::SkipCleanup;
            }
            let effects = player_spell_effects(state, ruleset_catalog, &resolution.effects);
            let targets = std::iter::once(cast.target)
                .chain(cast.additional_targets.iter().copied())
                .collect::<Vec<_>>();
            let Some(application_count) = effects.len().checked_mul(targets.len()) else {
                return ReplayStep::SkipCleanup;
            };
            if application_count != cast.applications.len() {
                return ReplayStep::SkipCleanup;
            }
            let forceful_magic_bonus_dice = spell_damage_feature_dice(state, ruleset_catalog);
            if validate_forceful_magic_bonus_order(&cast.applications, &forceful_magic_bonus_dice)
                .is_err()
            {
                return ReplayStep::SkipCleanup;
            }
            let mut projected = state.clone();
            break_sustaining_effects_on_cast(
                &mut projected,
                ruleset_catalog,
                &resolution.spell,
                resolution.slot_level,
            );
            let Some(projected_character) = projected.character.as_mut() else {
                return ReplayStep::SkipCleanup;
            };
            projected_character.spellcasting = spellcasting;
            let mut valid =
                consume_free_spell_cast(projected_character, ruleset_catalog, resolution).is_ok()
                    && consume_metamagic_resources(projected_character, resolution).is_ok();
            let ordered_effects = targets
                .iter()
                .flat_map(|target| effects.iter().map(move |effect| (*target, *effect)));
            for ((target, effect), application) in ordered_effects.zip(&cast.applications) {
                let defer_hostile_condition = should_defer_nonverbal_hostile_spell_condition(
                    events,
                    event_index,
                    ruleset_catalog,
                    effect,
                    application,
                );
                let cast_source = SpellCastSource {
                    spell: &resolution.spell,
                    caster: CombatTarget::Player,
                    level: resolution.effective_spell_level(),
                    slot_level: resolution.slot_level,
                    resistant_level: resolution.resistant_spell_level(),
                    save_dc_override: None,
                    spell_attack_bonus_override: None,
                    casting_ability_modifier_override: None,
                    automatic_success_target: None,
                    use_player_casting_features: true,
                    foresight_roll_used: matches!(
                        events.first(),
                        Some(
                            GameEvent::ForesightSpellCastChosen { .. }
                                | GameEvent::ForesightAdjustedSpellCastChosen { .. }
                        )
                    ) && events
                        .iter()
                        .any(|event| matches!(event, GameEvent::ForesightSpellRollUsed { .. })),
                };
                let application_result = if defer_hostile_condition {
                    apply_hostile_spell_interruption_application_with_condition_timing(
                        &mut projected,
                        ruleset_catalog,
                        target,
                        effect,
                        application,
                        cast_source,
                        true,
                    )
                } else {
                    apply_spell_effect_application(
                        &mut projected,
                        ruleset_catalog,
                        target,
                        effect,
                        application,
                        false,
                        cast_source,
                    )
                };
                if application_result.is_err() {
                    valid = false;
                    break;
                }
            }
            if valid {
                if let crate::SpellCastingTime::BonusAction {
                    action_cantrip_only,
                } = casting_time
                    && let Some(combat) = projected.combat.as_mut()
                {
                    combat.bonus_action_used = true;
                    combat.bonus_spell_limits_action = action_cantrip_only;
                }
                if reaction_was_pending && let Some(combat) = projected.combat.as_mut() {
                    combat.player_reaction_used = true;
                }
                *state = projected;
            }
        }
        GameEvent::CombatHostileSpellCastingChecked {
            action,
            roll,
            casting_save,
            delayed,
        } => {
            if !*delayed
                && !matches!(events.get(event_index + 1),
                    Some(GameEvent::CombatHostileSpellCast(cast)) if cast.action == *action)
                && !matches!(events.get(event_index + 1),
                        Some(GameEvent::CombatHostileSpellReactionOffered { pending }) if pending.action == *action)
            {
                return ReplayStep::SkipCleanup;
            }
            let _ = apply_hostile_spell_casting_check(
                state,
                action,
                roll,
                casting_save.as_ref(),
                *delayed,
                ruleset_catalog,
            );
        }
        GameEvent::CombatSpellCastingChecked { .. } => {
            let _ = apply_delayed_spell_check(state, event, ruleset_catalog, magic_rules);
        }
        GameEvent::CombatDelayedSpellCompleted { applications } => {
            if matches!(
                events.get(event_index.wrapping_sub(1)),
                Some(GameEvent::CombatActionDeclared {
                    action: CombatAction::CompleteDelayedSpell
                })
            ) {
                let _ = apply_delayed_spell_completion(state, ruleset_catalog, applications);
            }
        }
        GameEvent::CombatConditionResisted { .. } => {
            let _ = apply_combat_condition_resisted_event(state, event, ruleset_catalog);
        }
        GameEvent::CombatHazardConditionApplied { hazard } => {
            if matches!(events.get(event_index.wrapping_sub(1)),
                    Some(GameEvent::CombatHazardActivated { hazard: previous, saved: false, .. }) if previous == hazard)
            {
                apply_hazard_condition(state, hazard, ruleset_catalog);
            }
        }
        GameEvent::CombatHazardConditionResisted { .. }
        | GameEvent::CombatHazardConditionDeclined { .. } => {
            apply_hazard_reaction(state, event, ruleset_catalog);
        }
        GameEvent::CombatHostileSpellCast(cast) => {
            if apply_hostile_spell_cast_event(state, cast, ruleset_catalog).is_ok() {
                let _ = apply_deferred_nonverbal_hostile_spell_condition(
                    state,
                    ruleset_catalog,
                    events,
                    event_index,
                    cast,
                );
            }
        }
        GameEvent::CombatHostileSpellDeflected(deflection) => {
            let _ = apply_hostile_spell_deflection_event(state, deflection, ruleset_catalog);
        }

        _ => unreachable!("event routed to the wrong replay handler"),
    }
    ReplayStep::Applied
}
