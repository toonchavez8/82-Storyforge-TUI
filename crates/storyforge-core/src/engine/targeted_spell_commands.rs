//! Route targeted and ritual spell commands.

use super::{
    ChaCha8Rng, CombatTarget, GameCommand, GameEvent, GameState, InventoryRules, LootRules,
    MagicRules, RulesetCatalog, TargetedSpellCastRequest, advance_clock_events,
    apply_events_with_magic_rules, handle_game_targeted_spell_cast, rejected_command,
    validate_ritual_spell_cast,
};

// Keep each supported cast command's defaults visible beside its conversion.
#[allow(clippy::too_many_lines)]
pub(super) fn handle_game_targeted_spell_command(
    state: &GameState,
    ruleset_catalog: &RulesetCatalog,
    magic_rules: &MagicRules,
    command: &GameCommand,
    rng: &mut ChaCha8Rng,
    foresight: Option<(usize, u8)>,
) -> Vec<GameEvent> {
    let request = match command {
        GameCommand::CastSpellAtTarget {
            spell,
            slot_level,
            character_level,
            target,
        } => TargetedSpellCastRequest {
            spell: spell.clone(),
            slot_level: *slot_level,
            ritual: false,
            free_cast_resource: None,
            character_level: *character_level,
            target: *target,
            additional_targets: Vec::new(),
            area_center_feet_from_player: None,
            metamagic_options: Vec::new(),
            fierce_spell_level_increase: 0,
            resistant_spell_level_increase: 0,
            condition_to_remove: None,
            held_object_target: None,
            object_drop_direction: None,
        },
        GameCommand::CastSpellAtTargets {
            spell,
            slot_level,
            character_level,
            targets,
        } => {
            let Some((target, additional_targets)) = targets.split_first() else {
                return rejected_command("a spell cast needs at least one target".to_owned());
            };
            TargetedSpellCastRequest {
                spell: spell.clone(),
                slot_level: Some(*slot_level),
                ritual: false,
                free_cast_resource: None,
                character_level: *character_level,
                target: *target,
                additional_targets: additional_targets.to_vec(),
                area_center_feet_from_player: None,
                metamagic_options: Vec::new(),
                fierce_spell_level_increase: 0,
                resistant_spell_level_increase: 0,
                condition_to_remove: None,
                held_object_target: None,
                object_drop_direction: None,
            }
        }
        GameCommand::CastFreeSpellAtTarget {
            spell,
            resource,
            cast_level,
            character_level,
            target,
        } => TargetedSpellCastRequest {
            spell: spell.clone(),
            slot_level: Some(*cast_level),
            ritual: false,
            free_cast_resource: Some(resource.clone()),
            character_level: *character_level,
            target: *target,
            additional_targets: Vec::new(),
            area_center_feet_from_player: None,
            metamagic_options: Vec::new(),
            fierce_spell_level_increase: 0,
            resistant_spell_level_increase: 0,
            condition_to_remove: None,
            held_object_target: None,
            object_drop_direction: None,
        },
        GameCommand::CastSpellAtTargetWithMetamagic {
            spell,
            slot_level,
            character_level,
            target,
            metamagic_options,
        } => TargetedSpellCastRequest {
            spell: spell.clone(),
            slot_level: *slot_level,
            ritual: false,
            free_cast_resource: None,
            character_level: *character_level,
            target: *target,
            additional_targets: Vec::new(),
            area_center_feet_from_player: None,
            metamagic_options: metamagic_options.clone(),
            fierce_spell_level_increase: 0,
            resistant_spell_level_increase: 0,
            condition_to_remove: None,
            held_object_target: None,
            object_drop_direction: None,
        },
        GameCommand::CastFreeSpellAtTargetWithMetamagic {
            spell,
            resource,
            cast_level,
            character_level,
            target,
            metamagic_options,
        } => TargetedSpellCastRequest {
            spell: spell.clone(),
            slot_level: Some(*cast_level),
            ritual: false,
            free_cast_resource: Some(resource.clone()),
            character_level: *character_level,
            target: *target,
            additional_targets: Vec::new(),
            area_center_feet_from_player: None,
            metamagic_options: metamagic_options.clone(),
            fierce_spell_level_increase: 0,
            resistant_spell_level_increase: 0,
            condition_to_remove: None,
            held_object_target: None,
            object_drop_direction: None,
        },
        GameCommand::CastSpellAtTargetWithAdjustments {
            spell,
            slot_level,
            free_cast_resource,
            character_level,
            target,
            metamagic_options,
            fierce_spell_level_increase,
            resistant_spell_level_increase,
            condition_to_remove,
            held_object_target,
            object_drop_direction,
        } => TargetedSpellCastRequest {
            spell: spell.clone(),
            slot_level: *slot_level,
            ritual: false,
            free_cast_resource: free_cast_resource.clone(),
            character_level: *character_level,
            target: *target,
            additional_targets: Vec::new(),
            area_center_feet_from_player: None,
            metamagic_options: metamagic_options.clone(),
            fierce_spell_level_increase: *fierce_spell_level_increase,
            resistant_spell_level_increase: *resistant_spell_level_increase,
            condition_to_remove: condition_to_remove.clone(),
            held_object_target: held_object_target.clone(),
            object_drop_direction: *object_drop_direction,
        },
        GameCommand::CastSpellAtAreaPoint {
            spell,
            slot_level,
            free_cast_resource,
            character_level,
            target,
            center_feet_from_player,
            metamagic_options,
            fierce_spell_level_increase,
            resistant_spell_level_increase,
            condition_to_remove,
            held_object_target,
            object_drop_direction,
        } => TargetedSpellCastRequest {
            spell: spell.clone(),
            slot_level: *slot_level,
            ritual: false,
            free_cast_resource: free_cast_resource.clone(),
            character_level: *character_level,
            target: *target,
            additional_targets: Vec::new(),
            area_center_feet_from_player: Some(*center_feet_from_player),
            metamagic_options: metamagic_options.clone(),
            fierce_spell_level_increase: *fierce_spell_level_increase,
            resistant_spell_level_increase: *resistant_spell_level_increase,
            condition_to_remove: condition_to_remove.clone(),
            held_object_target: held_object_target.clone(),
            object_drop_direction: *object_drop_direction,
        },
        _ => return rejected_command("the command is not a targeted spell cast".to_owned()),
    };
    handle_game_targeted_spell_cast(
        state,
        ruleset_catalog,
        magic_rules,
        &request,
        rng,
        foresight,
    )
}

pub(super) fn handle_game_ritual_spell_cast(
    state: &GameState,
    ruleset_catalog: &RulesetCatalog,
    magic_rules: &MagicRules,
    spell: &crate::ContentId,
    character_level: u8,
    rng: &mut ChaCha8Rng,
) -> Vec<GameEvent> {
    if let Err(reason) = validate_ritual_spell_cast(state, ruleset_catalog, magic_rules, spell) {
        return rejected_command(reason);
    }
    let Some(world) = state.world.as_ref() else {
        return rejected_command("ritual casting requires an installed world clock".to_owned());
    };
    let previous_minute = world.clock.total_minutes;
    let Some(current_minute) = previous_minute.checked_add(1) else {
        return rejected_command("the world clock cannot advance further".to_owned());
    };
    let clock_events = advance_clock_events(state, 1);
    if clock_events.is_empty() {
        return rejected_command("ritual casting requires an installed world clock".to_owned());
    }

    let mut projected = state.clone();
    apply_events_with_magic_rules(
        &mut projected,
        &clock_events,
        &InventoryRules::default(),
        &LootRules::default(),
        ruleset_catalog,
        magic_rules,
    );
    if projected
        .world
        .as_ref()
        .is_none_or(|world| world.clock.total_minutes != current_minute)
    {
        return rejected_command("the ritual's casting time could not be applied".to_owned());
    }

    let request = TargetedSpellCastRequest {
        spell: spell.clone(),
        slot_level: None,
        ritual: true,
        free_cast_resource: None,
        character_level,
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
    let mut candidate_rng = rng.clone();
    let cast_events = handle_game_targeted_spell_cast(
        &projected,
        ruleset_catalog,
        magic_rules,
        &request,
        &mut candidate_rng,
        None,
    );
    if matches!(cast_events.first(), Some(GameEvent::CommandRejected { .. })) {
        return cast_events;
    }

    *rng = candidate_rng;
    let mut events = vec![GameEvent::RitualCastingTimeElapsed {
        spell: spell.clone(),
        previous_minute,
        current_minute,
        clock_events,
    }];
    events.extend(cast_events);
    events
}
