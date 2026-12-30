//! Initialize encounters and roll attack checks.

use super::{
    ChaCha8Rng, CombatState, CombatTarget, DiceGroup, DiceRoll, DiceRollRequest, DuelSetup,
    GameEvent, GameState, InventoryRules, LootRules, MagicRules, QuestRules, RulesetCatalog,
    advance_clock_events, append_enemy_turn, apply_events_with_magic_rules_and_shop_locations,
    character_has_effect, lunar_boundary_before_end, rejected_command, roll_dice,
    spell_target_armor_class,
};

/// Validates and starts a content-authored duel.
pub(super) fn start_duel(
    state: &GameState,
    setup: &DuelSetup,
    ruleset: &RulesetCatalog,
    rng: &mut ChaCha8Rng,
) -> Vec<GameEvent> {
    if state
        .player_character
        .as_ref()
        .is_none_or(|character| character.hp <= 0)
    {
        return vec![GameEvent::CommandRejected {
            reason: "a player character is required before entering a duel".to_owned(),
        }];
    }
    if state.combat.is_some() {
        return vec![GameEvent::CommandRejected {
            reason: "a duel is already active".to_owned(),
        }];
    }
    if setup.enemy_hp <= 0
        || setup.enemy_ac == 0
        || setup.item_heal <= 0
        || setup.item_name.trim().is_empty()
        || !setup.enemy_damage.is_valid()
        || !setup.has_valid_additional_opponents()
        || !setup.has_valid_initial_dropped_objects()
        || !setup.has_valid_identical_beast_groups()
        || !setup.has_valid_movement()
        || !setup.has_valid_battlefield(ruleset)
    {
        return vec![GameEvent::CommandRejected {
            reason: "the duel setup is invalid".to_owned(),
        }];
    }
    append_encounter_start(Vec::new(), state, setup.clone(), ruleset, rng)
}

pub(super) fn append_encounter_start(
    mut events: Vec<GameEvent>,
    state: &GameState,
    setup: DuelSetup,
    ruleset: &RulesetCatalog,
    rng: &mut ChaCha8Rng,
) -> Vec<GameEvent> {
    let Some(rest) = setup.rest_interruption else {
        return append_duel_start(events, state, setup, ruleset, rng);
    };
    if !rest.is_valid()
        || setup.enemy_hp <= 0
        || setup.enemy_ac == 0
        || setup.item_heal <= 0
        || setup.item_name.trim().is_empty()
        || !setup.enemy_damage.is_valid()
        || !setup.has_valid_additional_opponents()
        || !setup.has_valid_initial_dropped_objects()
        || !setup.has_valid_identical_beast_groups()
        || !setup.has_valid_movement()
        || !setup.has_valid_battlefield(ruleset)
        || state.combat.is_some()
        || state
            .player_character
            .as_ref()
            .is_none_or(|player| player.hp <= 0)
        || state
            .world
            .as_ref()
            .is_none_or(|world| !world.can_rest || world.journey.is_some())
        || lunar_boundary_before_end(state, ruleset, u32::from(rest.minutes)).is_some()
    {
        return rejected_command("the authored rest interruption is unavailable".into());
    }
    let elapsed = advance_clock_events(state, u32::from(rest.minutes));
    if elapsed
        .iter()
        .any(|event| matches!(event, GameEvent::SceneEntered { .. }))
    {
        return rejected_command("a scheduled scene interrupts the rest first".into());
    }
    let mut projected = state.clone();
    apply_events_with_magic_rules_and_shop_locations(
        &mut projected,
        &elapsed,
        &InventoryRules::default(),
        &LootRules::default(),
        ruleset,
        &MagicRules::default(),
        None,
        &QuestRules::default(),
        &crate::RegionRules::default(),
    );
    events.push(GameEvent::RestInterrupted {
        setup: Box::new(setup.clone()),
    });
    events.extend(elapsed);
    events.extend(append_duel_start(
        Vec::new(),
        &projected,
        setup,
        ruleset,
        rng,
    ));
    events
}

pub(super) fn prevents_opening_surprise(
    state: &GameState,
    ruleset: &RulesetCatalog,
    rest: Option<crate::RestInterruption>,
) -> bool {
    state
        .player_character
        .as_ref()
        .is_some_and(|player| player.hp > 0)
        && character_has_effect(state, ruleset, |effect| {
            matches!(effect, crate::AtomicEffect::PreventSurpriseWhileConscious)
                || (rest.is_some_and(|rest| rest.player_kept_watch)
                    && matches!(
                        effect,
                        crate::AtomicEffect::ProtectRestingGroupWhileWatching
                    ))
        })
}

pub(super) fn append_duel_start(
    mut events: Vec<GameEvent>,
    state: &GameState,
    setup: DuelSetup,
    ruleset: &RulesetCatalog,
    rng: &mut ChaCha8Rng,
) -> Vec<GameEvent> {
    let surprised = setup.player_surprised;
    let rest = setup.rest_interruption;
    events.push(GameEvent::CombatStarted {
        combat: Box::new(CombatState::from_setup(setup)),
    });
    if !surprised {
        return events;
    }
    let Some(player_hp) = state
        .player_character
        .as_ref()
        .map(|player| player.hp)
        .filter(|hp| *hp > 0)
    else {
        return rejected_command(
            "a conscious player is required for a surprised duel opening".to_owned(),
        );
    };
    let prevented = prevents_opening_surprise(state, ruleset, rest);
    events.push(GameEvent::CombatOpeningSurpriseResolved { prevented });
    if prevented {
        return events;
    }
    // The duel always gives the player the first turn. Surprise skips that turn,
    // so the opponent acts before the first player choice.
    let mut projected = state.clone();
    apply_events_with_magic_rules_and_shop_locations(
        &mut projected,
        &events,
        &InventoryRules::default(),
        &LootRules::default(),
        ruleset,
        &MagicRules::default(),
        None,
        &QuestRules::default(),
        &crate::RegionRules::default(),
    );
    projected.event_log.extend(events.iter().cloned());
    let Some(combat) = projected.combat.as_ref() else {
        return rejected_command("the duel could not be started".to_owned());
    };
    let armor_class = match spell_target_armor_class(&projected, ruleset, CombatTarget::Player) {
        Ok(armor_class) => armor_class,
        Err(reason) => return rejected_command(reason),
    };
    append_enemy_turn(
        events,
        &projected,
        combat,
        player_hp,
        i16::from(armor_class),
        ruleset,
        rng,
    )
}

pub(super) fn opening_surprise_skipped(
    events: &[GameEvent],
    state: &GameState,
    ruleset: &RulesetCatalog,
) -> bool {
    state.combat.as_ref().is_some_and(|combat| combat.round == 1)
        && !prevents_opening_surprise(
            state,
            ruleset,
            state.combat.as_ref().and_then(|combat| combat.setup.rest_interruption),
        )
        && events.windows(2).any(|pair| matches!(pair,
            [GameEvent::CombatStarted { combat }, GameEvent::CombatOpeningSurpriseResolved { prevented: false }]
                if combat.setup.player_surprised
        ))
        && !events.iter().any(|event| matches!(event, GameEvent::CombatRoundAdvanced { .. }))
}

/// Rolls one d20 attack-style request with a supplied modifier.
#[cfg(test)]
pub(super) fn roll_attack(rng: &mut ChaCha8Rng, label: &str, modifier: i16) -> Option<DiceRoll> {
    roll_attack_with_mode(rng, label, modifier, crate::RollMode::Normal)
}

pub(super) fn roll_attack_with_mode(
    rng: &mut ChaCha8Rng,
    label: &str,
    modifier: i16,
    mode: crate::RollMode,
) -> Option<DiceRoll> {
    roll_dice(
        rng,
        &DiceRollRequest {
            label: label.to_owned(),
            dice: vec![DiceGroup {
                count: 1,
                sides: 20,
            }],
            modifier,
            mode,
            drop_lowest: 0,
            drop_highest: 0,
            d20_floor: None,
        },
    )
}
