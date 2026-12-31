//! Spell cast event replay.

use super::super::{
    AtomicEffect, ChaCha8Rng, CombatTarget, GameCommand, GameEvent, GameState, MagicCommand,
    RngCore, RulesetCatalog, RuntimeRules, SeedableRng, SpellCastResolution,
    SpellEffectApplication, TargetedSpellCast, TargetedSpellCastRequest, active_character_features,
    active_condition_definitions, condition_has_tag, delayed_spell_resolution,
    effect_contains_held_object_target, handle_command_with_rng, handle_game_targeted_spell_cast,
    wears_nonproficient_armor,
};
use super::apply_events_with_magic_rules_and_shop_locations;
use super::social_harm::apply_veela_charm_harm;

pub(in crate::engine) fn command_for_delayed_spell_check(
    cast: &TargetedSpellCast,
) -> Option<GameCommand> {
    let resolution = delayed_spell_resolution(cast)?;
    if !cast.additional_targets.is_empty() {
        let slot_level = resolution.slot_level?;
        return Some(GameCommand::CastSpellAtTargets {
            spell: resolution.spell.clone(),
            slot_level,
            character_level: resolution.character_level,
            targets: std::iter::once(cast.target)
                .chain(cast.additional_targets.iter().copied())
                .collect(),
        });
    }
    if let Some(center_feet_from_player) = cast.area_center_feet_from_player {
        return Some(GameCommand::CastSpellAtAreaPoint {
            spell: resolution.spell.clone(),
            slot_level: resolution.slot_level,
            free_cast_resource: resolution.free_cast_resource.clone(),
            character_level: resolution.character_level,
            target: cast.target,
            center_feet_from_player,
            metamagic_options: resolution.metamagic_options.clone(),
            fierce_spell_level_increase: resolution.fierce_spell_level_increase,
            resistant_spell_level_increase: resolution.resistant_spell_level_increase,
            condition_to_remove: cast.condition_to_remove.clone(),
            held_object_target: cast.held_object_target.clone(),
            object_drop_direction: cast.object_drop_direction,
        });
    }
    Some(GameCommand::CastSpellAtTargetWithAdjustments {
        spell: resolution.spell.clone(),
        slot_level: resolution.slot_level,
        free_cast_resource: resolution.free_cast_resource.clone(),
        character_level: resolution.character_level,
        target: cast.target,
        metamagic_options: resolution.metamagic_options.clone(),
        fierce_spell_level_increase: resolution.fierce_spell_level_increase,
        resistant_spell_level_increase: resolution.resistant_spell_level_increase,
        condition_to_remove: cast.condition_to_remove.clone(),
        held_object_target: cast.held_object_target.clone(),
        object_drop_direction: cast.object_drop_direction,
    })
}

pub(in crate::engine) fn replay_targeted_spell_cast(
    state: &mut GameState,
    events: &[GameEvent],
    index: usize,
    runtime_rules: &RuntimeRules<'_>,
) -> Option<usize> {
    let Some(GameEvent::TargetedSpellCast(cast)) = events.get(index) else {
        return None;
    };
    let resolution = cast.magic_events.iter().find_map(|event| match event {
        crate::MagicEvent::SpellCastResolved { resolution } => Some(resolution),
        _ => None,
    })?;
    let is_ritual_cast = resolution.slot_level.is_some()
        && resolution.free_cast_resource.is_none()
        && cast.magic_events.len() == 1;
    if is_ritual_cast {
        return replay_ritual_targeted_spell_cast(
            state,
            events,
            index,
            runtime_rules,
            cast,
            resolution,
        );
    }
    if !cast.additional_targets.is_empty() {
        return replay_additional_targeted_spell_cast(
            state,
            events,
            index,
            runtime_rules,
            cast,
            resolution,
        );
    }
    let has_held_object_target = resolution
        .effects
        .iter()
        .any(effect_contains_held_object_target);
    if let Some(center_feet_from_player) = cast.area_center_feet_from_player {
        let command = GameCommand::CastSpellAtAreaPoint {
            spell: resolution.spell.clone(),
            slot_level: resolution.slot_level,
            free_cast_resource: resolution.free_cast_resource.clone(),
            character_level: resolution.character_level,
            target: cast.target,
            center_feet_from_player,
            metamagic_options: resolution.metamagic_options.clone(),
            fierce_spell_level_increase: resolution.fierce_spell_level_increase,
            resistant_spell_level_increase: resolution.resistant_spell_level_increase,
            condition_to_remove: cast.condition_to_remove.clone(),
            held_object_target: cast.held_object_target.clone(),
            object_drop_direction: cast.object_drop_direction,
        };
        return replay_command_batch(state, events, index, runtime_rules, &command);
    }
    if resolution.fierce_spell_level_increase > 0
        || resolution.resistant_spell_level_increase > 0
        || cast.condition_to_remove.is_some()
        || has_held_object_target
    {
        let command = GameCommand::CastSpellAtTargetWithAdjustments {
            spell: resolution.spell.clone(),
            slot_level: resolution.slot_level,
            free_cast_resource: resolution.free_cast_resource.clone(),
            character_level: resolution.character_level,
            target: cast.target,
            metamagic_options: resolution.metamagic_options.clone(),
            fierce_spell_level_increase: resolution.fierce_spell_level_increase,
            resistant_spell_level_increase: resolution.resistant_spell_level_increase,
            condition_to_remove: cast.condition_to_remove.clone(),
            held_object_target: cast.held_object_target.clone(),
            object_drop_direction: cast.object_drop_direction,
        };
        return replay_command_batch(state, events, index, runtime_rules, &command);
    }
    let command = command_for_targeted_spell_cast(cast, resolution);
    replay_command_batch(state, events, index, runtime_rules, &command)
}

fn command_for_targeted_spell_cast(
    cast: &TargetedSpellCast,
    resolution: &SpellCastResolution,
) -> GameCommand {
    match (
        resolution.free_cast_resource.as_ref(),
        resolution.metamagic_options.is_empty(),
    ) {
        (None, true) => GameCommand::CastSpellAtTarget {
            spell: resolution.spell.clone(),
            slot_level: resolution.slot_level,
            character_level: resolution.character_level,
            target: cast.target,
        },
        (None, false) => GameCommand::CastSpellAtTargetWithMetamagic {
            spell: resolution.spell.clone(),
            slot_level: resolution.slot_level,
            character_level: resolution.character_level,
            target: cast.target,
            metamagic_options: resolution.metamagic_options.clone(),
        },
        (Some(resource), true) => GameCommand::CastFreeSpellAtTarget {
            spell: resolution.spell.clone(),
            resource: resource.clone(),
            cast_level: resolution.slot_level.unwrap_or_default(),
            character_level: resolution.character_level,
            target: cast.target,
        },
        (Some(resource), false) => GameCommand::CastFreeSpellAtTargetWithMetamagic {
            spell: resolution.spell.clone(),
            resource: resource.clone(),
            cast_level: resolution.slot_level.unwrap_or_default(),
            character_level: resolution.character_level,
            target: cast.target,
            metamagic_options: resolution.metamagic_options.clone(),
        },
    }
}

/// Rebuilds the supported slot-cast command for an event with extra targets.
///
/// Additional-target casts currently exclude free casts, spell adjustments,
/// and targeting modes that carry more state than the target list.
fn replay_additional_targeted_spell_cast(
    state: &mut GameState,
    events: &[GameEvent],
    index: usize,
    runtime_rules: &RuntimeRules<'_>,
    cast: &TargetedSpellCast,
    resolution: &SpellCastResolution,
) -> Option<usize> {
    if resolution.free_cast_resource.is_some()
        || !resolution.metamagic_options.is_empty()
        || resolution.fierce_spell_level_increase > 0
        || resolution.resistant_spell_level_increase > 0
        || cast.area_center_feet_from_player.is_some()
        || cast.condition_to_remove.is_some()
        || cast.held_object_target.is_some()
        || cast.object_drop_direction.is_some()
    {
        return None;
    }
    let command = GameCommand::CastSpellAtTargets {
        spell: resolution.spell.clone(),
        slot_level: resolution.slot_level?,
        character_level: resolution.character_level,
        targets: std::iter::once(cast.target)
            .chain(cast.additional_targets.iter().copied())
            .collect(),
    };
    replay_command_batch(state, events, index, runtime_rules, &command)
}

pub(in crate::engine) fn replay_ritual_targeted_spell_cast(
    state: &mut GameState,
    events: &[GameEvent],
    index: usize,
    runtime_rules: &RuntimeRules<'_>,
    cast: &crate::TargetedSpellCast,
    resolution: &crate::SpellCastResolution,
) -> Option<usize> {
    let Some(GameEvent::RitualCastingTimeElapsed {
        spell,
        current_minute,
        ..
    }) = index
        .checked_sub(1)
        .and_then(|previous| events.get(previous))
    else {
        return None;
    };
    if spell != &resolution.spell
        || cast.target != CombatTarget::Player
        || cast.area_center_feet_from_player.is_some()
        || cast.condition_to_remove.is_some()
        || cast.held_object_target.is_some()
        || cast.object_drop_direction.is_some()
        || !resolution.metamagic_options.is_empty()
        || resolution.fierce_spell_level_increase > 0
        || resolution.resistant_spell_level_increase > 0
        || state
            .world
            .as_ref()
            .is_none_or(|world| world.clock.total_minutes != *current_minute)
    {
        return None;
    }
    let request = TargetedSpellCastRequest {
        spell: resolution.spell.clone(),
        slot_level: None,
        ritual: true,
        free_cast_resource: None,
        character_level: resolution.character_level,
        target: CombatTarget::Player,
        additional_targets: Vec::new(),
        area_center_feet_from_player: None,
        metamagic_options: Vec::new(),
        fierce_spell_level_increase: 0,
        resistant_spell_level_increase: 0,
        condition_to_remove: None,
        held_object_target: None,
        object_drop_direction: None,
    };
    let mut replay_rng = rng_from_state(state);
    let expected = handle_game_targeted_spell_cast(
        state,
        runtime_rules.ruleset,
        runtime_rules.magic,
        &request,
        &mut replay_rng,
        None,
    );
    if expected.is_empty()
        || matches!(expected.first(), Some(GameEvent::CommandRejected { .. }))
        || events.get(index..index.checked_add(expected.len())?) != Some(expected.as_slice())
    {
        return None;
    }
    apply_events_with_magic_rules_and_shop_locations(
        state,
        &expected,
        runtime_rules.inventory,
        runtime_rules.loot,
        runtime_rules.ruleset,
        runtime_rules.magic,
        runtime_rules.shop_locations,
        runtime_rules.quests,
        &runtime_rules.social.regions,
    );
    Some(expected.len())
}

pub(in crate::engine) fn replay_command_batch(
    state: &mut GameState,
    events: &[GameEvent],
    index: usize,
    runtime_rules: &RuntimeRules<'_>,
    command: &GameCommand,
) -> Option<usize> {
    let mut replay_rng = rng_from_state(state);
    let expected = handle_command_with_rng(state, command, runtime_rules, &mut replay_rng);
    let end = index.checked_add(expected.len())?;
    let actual = events.get(index..end)?;
    let exact = actual == expected;
    if expected.is_empty()
        || (!exact
            && !matches_legacy_movement_batch(&expected, actual)
            && !matches_legacy_disguise_batch(&expected, actual, runtime_rules.ruleset))
    {
        return None;
    }
    let replay_events = if exact { &expected[..] } else { actual };
    let harm_index = replay_events.iter().position(|event| {
        matches!(
            event,
            GameEvent::Relationship(event)
                if matches!(
                    event.as_ref(),
                    crate::RelationshipEvent::VeelaCharmEndedByHarm { .. }
                )
        )
    });
    let apply_combat_slice = |state: &mut GameState, slice: &[GameEvent]| {
        if !slice.is_empty() {
            apply_events_with_magic_rules_and_shop_locations(
                state,
                slice,
                runtime_rules.inventory,
                runtime_rules.loot,
                runtime_rules.ruleset,
                runtime_rules.magic,
                runtime_rules.shop_locations,
                runtime_rules.quests,
                &runtime_rules.social.regions,
            );
        }
    };
    if let Some(harm_index) = harm_index {
        let Some(GameEvent::Relationship(harm_event)) = replay_events.get(harm_index) else {
            return None;
        };
        apply_combat_slice(state, &replay_events[..harm_index]);
        if !apply_veela_charm_harm(
            state,
            &replay_events[..harm_index],
            harm_event,
            &runtime_rules.social.relationships,
        ) {
            return None;
        }
        apply_combat_slice(state, &replay_events[harm_index + 1..]);
    } else {
        apply_combat_slice(state, replay_events);
    }
    Some(expected.len())
}

/// Older appearance casts did not store their spell DC in condition snapshots.
pub(in crate::engine) fn matches_legacy_disguise_batch(
    expected: &[GameEvent],
    actual: &[GameEvent],
    ruleset: &RulesetCatalog,
) -> bool {
    if expected.len() != actual.len() {
        return false;
    }
    let mut normalized = expected.to_vec();
    for (expected, actual) in normalized.iter_mut().zip(actual) {
        let (GameEvent::TargetedSpellCast(expected), GameEvent::TargetedSpellCast(actual)) =
            (expected, actual)
        else {
            continue;
        };
        for (expected, actual) in expected.applications.iter_mut().zip(&actual.applications) {
            let ((
                SpellEffectApplication::ConditionsChanged {
                    current: expected, ..
                },
                SpellEffectApplication::ConditionsChanged {
                    current: actual, ..
                },
            )
            | (
                SpellEffectApplication::WorldConditionsChanged {
                    current: expected, ..
                },
                SpellEffectApplication::WorldConditionsChanged {
                    current: actual, ..
                },
            )) = (expected, actual)
            else {
                continue;
            };
            for (expected, actual) in expected.iter_mut().zip(actual) {
                if expected.save_dc.is_some()
                    && actual.save_dc.is_none()
                    && expected.ends_on_save.is_none()
                    && condition_has_tag(
                        ruleset,
                        &expected.condition,
                        crate::ConditionTag::InspectableDisguise,
                    )
                {
                    expected.save_dc = None;
                }
            }
        }
    }
    normalized == actual
}

/// Matches old movement batches that predate explicit movement costs.
///
/// Replaying the original events lets the reducer restore their legacy
/// full-movement cost while keeping every other event field exact.
pub(in crate::engine) fn matches_legacy_movement_batch(
    expected: &[GameEvent],
    actual: &[GameEvent],
) -> bool {
    expected.len() == actual.len()
        && expected
            .iter()
            .zip(actual)
            .all(|(expected, actual)| match (expected, actual) {
                (
                    GameEvent::CombatMoved {
                        actor: expected_actor,
                        previous_distance_feet: expected_previous,
                        current_distance_feet: expected_current,
                        movement_spent_feet: Some(_),
                    },
                    GameEvent::CombatMoved {
                        actor: actual_actor,
                        previous_distance_feet: actual_previous,
                        current_distance_feet: actual_current,
                        movement_spent_feet: None,
                    },
                ) => {
                    expected_actor == actual_actor
                        && expected_previous == actual_previous
                        && expected_current == actual_current
                }
                _ => expected == actual,
            })
}

pub(in crate::engine) fn validate_free_spell_cast_resource(
    character: &crate::CharacterAggregate,
    ruleset_catalog: &RulesetCatalog,
    spell: &crate::ContentId,
    resource: &crate::ContentId,
    cast_level: u8,
) -> Result<(), String> {
    let Some((expected_resource, expected_level)) =
        ruleset_catalog.available_free_spell_cast(character, spell)
    else {
        return Err("the spell has no available feature-granted free cast".to_owned());
    };
    if expected_resource != *resource || expected_level != cast_level {
        return Err("the free cast does not match the selected spell feature".to_owned());
    }
    Ok(())
}

pub(in crate::engine) fn validate_magic_command_free_cast(
    character: &crate::CharacterAggregate,
    ruleset_catalog: &RulesetCatalog,
    command: &MagicCommand,
) -> Result<(), String> {
    let (spell, resource, cast_level) = match command {
        MagicCommand::CastFreeSpell {
            spell,
            resource,
            cast_level,
            ..
        }
        | MagicCommand::CastFreeSpellWithMetamagic {
            spell,
            resource,
            cast_level,
            ..
        } => (spell, resource, Some(*cast_level)),
        MagicCommand::CastSpellWithAdjustments {
            spell,
            slot_level,
            free_cast_resource: Some(resource),
            ..
        } => (spell, resource, *slot_level),
        _ => return Ok(()),
    };
    let cast_level = cast_level
        .ok_or_else(|| "a feature-granted free cast requires a spell level".to_owned())?;
    validate_free_spell_cast_resource(character, ruleset_catalog, spell, resource, cast_level)
}

pub(in crate::engine) fn player_casting_restrictions(
    state: &GameState,
    ruleset: &RulesetCatalog,
) -> (bool, bool) {
    let conditions = state
        .combat
        .as_ref()
        .filter(|combat| combat.outcome.is_none())
        .map_or_else(
            || {
                state
                    .world
                    .as_ref()
                    .map_or(&[][..], |world| world.timed_conditions.as_slice())
            },
            |combat| combat.conditions.as_slice(),
        );
    active_condition_definitions(conditions, ruleset, CombatTarget::Player).fold(
        (false, false),
        |(wand, somatic), condition| {
            (
                wand || (ruleset.requires_wand
                    && condition
                        .tags
                        .contains(&crate::ConditionTag::WandUnavailable)),
                somatic
                    || condition
                        .tags
                        .contains(&crate::ConditionTag::SomaticUnavailable),
            )
        },
    )
}

pub(in crate::engine) fn validate_casting_components(
    state: &GameState,
    ruleset: &RulesetCatalog,
    resolution: &SpellCastResolution,
) -> Result<(), String> {
    if wears_nonproficient_armor(state, ruleset) {
        return Err("spellcasting requires proficiency with equipped armor".to_owned());
    }
    let (wand, somatic) = player_casting_restrictions(state, ruleset);
    if !wand && !somatic {
        return Ok(());
    }
    let spell = ruleset
        .spells
        .iter()
        .find(|spell| spell.id == resolution.spell)
        .ok_or_else(|| "the spell is missing from the active ruleset".to_owned())?;
    if !(wand || somatic && spell.casting.somatic_component) {
        return Ok(());
    }
    let allowed = active_character_features(state, ruleset).any(|feature| {
        feature.effects.iter().any(|effect| {
            matches!(effect, AtomicEffect::AllowWandlessCasting { spells } if spells.contains(&spell.id))
        })
    });
    if !allowed {
        return Err("this spell requires an available wand or somatic components".to_owned());
    }
    if resolution
        .slot_level
        .is_some_and(|level| level > spell.level)
    {
        return Err("wandless casting cannot use a higher-level spell slot".to_owned());
    }
    Ok(())
}

pub(in crate::engine) fn validate_free_spell_cast_resource_for_resolution(
    character: &crate::CharacterAggregate,
    ruleset_catalog: &RulesetCatalog,
    resolution: &SpellCastResolution,
) -> Result<(), String> {
    let Some(resource) = &resolution.free_cast_resource else {
        return Ok(());
    };
    let cast_level = resolution
        .slot_level
        .ok_or_else(|| "the free cast is missing its spell level".to_owned())?;
    validate_free_spell_cast_resource(
        character,
        ruleset_catalog,
        &resolution.spell,
        resource,
        cast_level,
    )
}

pub(in crate::engine) fn consume_free_spell_cast(
    character: &mut crate::CharacterAggregate,
    ruleset: &RulesetCatalog,
    resolution: &SpellCastResolution,
) -> Result<(), String> {
    let Some(resource_id) = &resolution.free_cast_resource else {
        return Ok(());
    };
    if resource_id == &resolution.spell
        && ruleset
            .at_will_spell_cast(character, &resolution.spell)
            .is_some()
    {
        return Ok(());
    }
    let Some(resource) = character.resources.get_mut(resource_id) else {
        return Err("the free-cast resource is missing from the character".to_owned());
    };
    if resource.current <= 0 || resource.maximum <= 0 {
        return Err("the free-cast resource has no uses remaining".to_owned());
    }
    resource.current -= 1;
    Ok(())
}

pub(in crate::engine) fn validate_metamagic_resources(
    character: &crate::CharacterAggregate,
    ruleset_catalog: &RulesetCatalog,
    resolution: &SpellCastResolution,
) -> Result<(), String> {
    if resolution.sorcery_points_spent == 0 {
        return if resolution.sorcery_point_resource.is_none() {
            Ok(())
        } else {
            Err("a zero-cost cast cannot name a Sorcery Point resource".to_owned())
        };
    }
    let resource_id = resolution
        .sorcery_point_resource
        .as_ref()
        .ok_or_else(|| "cast is missing its Sorcery Point resource".to_owned())?;
    if !ruleset_catalog
        .resources
        .iter()
        .any(|resource| &resource.id == resource_id)
    {
        return Err(format!(
            "Sorcery Point resource `{resource_id}` is not defined by the ruleset"
        ));
    }
    let resource = character
        .resources
        .get(resource_id)
        .ok_or_else(|| format!("Sorcery Point resource `{resource_id}` is unavailable"))?;
    if resource.current < i32::from(resolution.sorcery_points_spent)
        || resource.current < 0
        || resource.maximum < resource.current
    {
        return Err("not enough Sorcery Points are available for this cast".to_owned());
    }
    Ok(())
}

pub(in crate::engine) fn consume_metamagic_resources(
    character: &mut crate::CharacterAggregate,
    resolution: &SpellCastResolution,
) -> Result<(), String> {
    if resolution.sorcery_points_spent == 0 {
        return Ok(());
    }
    let resource_id = resolution
        .sorcery_point_resource
        .as_ref()
        .ok_or_else(|| "cast is missing its Sorcery Point resource".to_owned())?;
    let resource = character
        .resources
        .get_mut(resource_id)
        .ok_or_else(|| format!("Sorcery Point resource `{resource_id}` is unavailable"))?;
    let spent = i32::from(resolution.sorcery_points_spent);
    if resource.current < spent || resource.current < 0 || resource.maximum < resource.current {
        return Err("not enough Sorcery Points are available for this cast".to_owned());
    }
    resource.current -= spent;
    Ok(())
}

pub(crate) fn rng_from_state(state: &GameState) -> ChaCha8Rng {
    let mut rng = ChaCha8Rng::seed_from_u64(state.rng_seed);
    for _ in 0..state.rng_counter {
        let _ = rng.next_u32();
    }
    rng
}
