#[path = "foresight_combat/replay.rs"]
mod replay;

use super::{
    ChaCha8Rng, CombatAction, CombatActor, CombatTarget, DiceGroup, DiceRoll, DiceRollRequest,
    GameCommand, GameEvent, GameState, InventoryRules, RulesetCatalog, RuntimeRules,
    apply_events_with_magic_rules_and_shop_locations, foresight_pool_size, handle_command_with_rng,
    rejected_command, rng_from_state, roll_attack_with_mode,
};

pub(super) use replay::{apply, replay};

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
