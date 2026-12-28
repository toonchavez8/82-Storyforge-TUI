use super::{
    ChaCha8Rng, CombatAction, CombatActor, CombatTarget, DiceGroup, DiceRoll, DiceRollRequest,
    GameCommand, GameEvent, GameState, InventoryRules, RulesetCatalog, RuntimeRules,
    apply_events_with_magic_rules_and_shop_locations, foresight_pool_size, handle_command_with_rng,
    rejected_command, rng_from_state, roll_attack_with_mode,
};

pub(super) fn plan(
    state: &GameState,
    action: CombatAction,
    index: usize,
    ruleset: &RulesetCatalog,
    inventory: &InventoryRules,
    rng: &mut ChaCha8Rng,
    opponent: bool,
) -> Vec<GameEvent> {
    plan_at_target(
        state,
        action,
        CombatTarget::Enemy,
        index,
        ruleset,
        inventory,
        rng,
        opponent,
    )
}

#[expect(
    clippy::too_many_arguments,
    reason = "Foresight planning mirrors the shared targeted action inputs"
)]
pub(super) fn plan_at_target(
    state: &GameState,
    action: CombatAction,
    target: CombatTarget,
    index: usize,
    ruleset: &RulesetCatalog,
    inventory: &InventoryRules,
    rng: &mut ChaCha8Rng,
    opponent: bool,
) -> Vec<GameEvent> {
    let supported = if opponent {
        action.supports_opponent_foresight() && super::foresight_spell::available(state, ruleset)
    } else {
        action.supports_foresight_attack() || action.supports_foresight_check()
    };
    if !supported
        || foresight_pool_size(state, ruleset).is_none()
        || state
            .combat
            .as_ref()
            .is_none_or(|combat| combat.foresight_used_round == Some(combat.round))
    {
        return rejected_command("Foresight is unavailable for this action".into());
    }
    let Some(value) = state
        .foresight_rolls
        .get(index)
        .copied()
        .filter(|value| (1..=20).contains(value))
    else {
        return rejected_command("that Foresight roll is unavailable".into());
    };
    let selection = Some((index, value));
    let mut events = super::resolve_combat_action_at_target(
        state,
        action,
        target,
        ruleset,
        inventory,
        rng,
        if opponent { None } else { selection },
        if opponent { selection } else { None },
    );
    if matches!(events.first(), Some(GameEvent::CommandRejected { .. })) {
        return events;
    }
    if !events
        .iter()
        .any(|event| matches!(event, GameEvent::ForesightCombatRollUsed { .. }))
    {
        return rejected_command("the selected action did not make an eligible roll".into());
    }
    let chosen = if opponent {
        GameEvent::ForesightOpponentCheckChosen {
            action,
            roll_index: index,
        }
    } else {
        GameEvent::ForesightCombatActionChosen {
            action,
            roll_index: index,
        }
    };
    events.insert(0, chosen);
    events
}

pub(super) fn roll(
    rng: &mut ChaCha8Rng,
    label: &str,
    modifier: i16,
    mode: crate::RollMode,
    foresight: Option<(usize, u8)>,
) -> Option<(DiceRoll, GameEvent)> {
    if let Some((index, value)) = foresight {
        let roll = DiceRoll {
            request: DiceRollRequest {
                label: label.to_owned(),
                dice: vec![DiceGroup {
                    count: 1,
                    sides: 20,
                }],
                modifier,
                mode: crate::RollMode::Normal,
                drop_lowest: 0,
                drop_highest: 0,
                d20_floor: None,
            },
            dice: vec![crate::RolledDie {
                sides: 20,
                value,
                kept: true,
            }],
            total: i16::from(value).saturating_add(modifier),
        };
        let event = GameEvent::ForesightCombatRollUsed {
            index,
            roll: Box::new(roll.clone()),
        };
        Some((roll, event))
    } else {
        let roll = roll_attack_with_mode(rng, label, modifier, mode)?;
        let event = GameEvent::DiceRolled {
            roll: Box::new(roll.clone()),
        };
        Some((roll, event))
    }
}

pub(super) fn roll_check(
    rng: &mut ChaCha8Rng,
    request: &DiceRollRequest,
    foresight: Option<(usize, u8)>,
) -> Option<(DiceRoll, GameEvent)> {
    if foresight.is_some() {
        if request.dice
            != [DiceGroup {
                count: 1,
                sides: 20,
            }]
            || request.drop_lowest != 0
            || request.drop_highest != 0
        {
            return None;
        }
        roll(
            rng,
            &request.label,
            request.modifier,
            request.mode,
            foresight,
        )
    } else {
        let roll = super::roll_dice(rng, request)?;
        let event = GameEvent::DiceRolled {
            roll: Box::new(roll.clone()),
        };
        Some((roll, event))
    }
}

pub(super) fn attack_roll(event: &GameEvent) -> Option<&DiceRoll> {
    match event {
        GameEvent::DiceRolled { roll } | GameEvent::ForesightCombatRollUsed { roll, .. } => {
            Some(roll)
        }
        _ => None,
    }
}

pub(super) fn matches_roll(roll: &DiceRoll, expected: &DiceRollRequest) -> bool {
    let mut request = expected.clone();
    request.mode = crate::RollMode::Normal;
    request.d20_floor = None;
    let [die] = roll.dice.as_slice() else {
        return false;
    };
    roll.request == request
        && die.sides == 20
        && die.kept
        && (1..=20).contains(&die.value)
        && roll.total == i16::from(die.value).saturating_add(request.modifier)
}

pub(super) fn apply(
    state: &mut GameState,
    events: &[GameEvent],
    index: usize,
    ruleset: &RulesetCatalog,
) {
    let Some(GameEvent::ForesightCombatRollUsed {
        index: pool_index,
        roll,
    }) = events.get(index)
    else {
        return;
    };
    let [die] = roll.dice.as_slice() else {
        return;
    };
    let valid = foresight_pool_size(state, ruleset).is_some()
        && state.foresight_rolls.get(*pool_index) == Some(&die.value)
        && matches_roll(roll, &roll.request)
        && events[..index].iter().any(|event| {
            matches!(event, GameEvent::CombatActionDeclared { action }
                if action.supports_foresight_attack() || action.supports_foresight_check() || action.supports_opponent_foresight())
        })
        && (matches!(events.get(index + 1), Some(GameEvent::CombatAttackResolved {
            attacker: CombatActor::Player, total, ..
        }) if *total == roll.total)
            || valid_contest_check(events, index, roll)
            || matches!(events.get(index + 1), Some(GameEvent::CombatEscapeResolved { total, .. })
                if *total == roll.total && roll.request.label == "Escape check")
            || matches!(events.get(index + 1), Some(GameEvent::CombatStabilizationCheckResolved { total, .. })
                if *total == roll.total && roll.request.label.ends_with(" stabilization check"))
            || matches!(events.get(index + 1), Some(GameEvent::CombatIntimidationResolved { .. })
                if roll.request.label == "Combat intimidation")
            || valid_opponent_check(state, events, index, roll, ruleset))
        && state
            .combat
            .as_ref()
            .is_some_and(|combat| combat.foresight_used_round != Some(combat.round));
    if valid {
        state.foresight_rolls.remove(*pool_index);
        if let Some(combat) = state.combat.as_mut() {
            combat.foresight_used_round = Some(combat.round);
        }
    }
}

fn valid_opponent_check(
    state: &GameState,
    events: &[GameEvent],
    index: usize,
    roll: &DiceRoll,
    ruleset: &RulesetCatalog,
) -> bool {
    let Some(combat) = state.combat.as_ref() else {
        return false;
    };
    if !super::can_observe_duel_opponent(state, ruleset) {
        return false;
    }
    let prior = index.checked_sub(1).and_then(|prior| events.get(prior));
    if matches!(prior, Some(GameEvent::SustainedSpellActionResolved { save, .. }) if save.as_ref() == roll)
    {
        return true;
    }
    if !matches!(prior, Some(GameEvent::DiceRolled { .. })) {
        return false;
    }
    match events.get(index + 1) {
        Some(GameEvent::CombatGrappleResolved { opponent_total, .. }) => {
            *opponent_total == roll.total
                && roll.request.label == format!("{} grapple defense", combat.setup.enemy_name)
        }
        Some(GameEvent::CombatDisarmResolved { opponent_total, .. }) => {
            *opponent_total == roll.total
                && roll.request.label == format!("{} disarm defense", combat.setup.enemy_name)
        }
        _ => false,
    }
}

fn valid_contest_check(events: &[GameEvent], index: usize, roll: &DiceRoll) -> bool {
    matches!(
        roll.request.label.as_str(),
        "Grapple: Strength (Athletics) check" | "Disarm: Strength (Athletics) check"
    ) && matches!(events.get(index + 1), Some(GameEvent::DiceRolled { .. }))
        && matches!(events.get(index + 2), Some(
            GameEvent::CombatGrappleResolved { player_total, .. }
                | GameEvent::CombatDisarmResolved { player_total, .. }
        ) if *player_total == roll.total)
}

pub(super) fn replay(
    state: &mut GameState,
    events: &[GameEvent],
    index: usize,
    runtime: &RuntimeRules<'_>,
    action: CombatAction,
    roll_index: usize,
    opponent: bool,
) -> Option<usize> {
    let target = events
        .get(index.saturating_add(1)..)
        .unwrap_or_default()
        .iter()
        .find_map(|event| match event {
            GameEvent::CombatAttackResolved {
                attacker: CombatActor::Player,
                target: Some(target),
                ..
            } => Some(*target),
            _ => None,
        })
        .unwrap_or(CombatTarget::Enemy);
    let command = if opponent {
        GameCommand::CombatActionWithOpponentForesight { action, roll_index }
    } else if target != CombatTarget::Enemy {
        GameCommand::CombatActionAtTargetWithForesight {
            action,
            target,
            roll_index,
        }
    } else {
        GameCommand::CombatActionWithForesight { action, roll_index }
    };
    let expected = handle_command_with_rng(state, &command, runtime, &mut rng_from_state(state));
    if !matches!(
        expected.first(),
        Some(
            GameEvent::ForesightCombatActionChosen { .. }
                | GameEvent::ForesightOpponentCheckChosen { .. }
        )
    ) || events.get(index..index.checked_add(expected.len())?) != Some(expected.as_slice())
    {
        return None;
    }
    apply_events_with_magic_rules_and_shop_locations(
        state,
        &expected[1..],
        runtime.inventory,
        runtime.loot,
        runtime.ruleset,
        runtime.magic,
        runtime.shop_locations,
        runtime.quests,
        &runtime.social.regions,
    );
    Some(expected.len())
}
