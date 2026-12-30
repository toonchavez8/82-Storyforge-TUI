//! Resolve duel movement, terrain, and occupied spaces.

use super::{
    CombatAction, CombatCondition, CombatState, CombatTarget, ContentId, DuelDistanceChange,
    GameState, RulesetCatalog, active_condition_definitions, apply_exhaustion_speed,
    character_has_effect, condition_has_tag, configured_derived_value, derive_current_character,
    exhaustion_effects_for_target, is_prone,
};

pub(super) fn restricted_movement_speed(
    conditions: &[CombatCondition],
    ruleset: &RulesetCatalog,
    target: CombatTarget,
    base_speed: u16,
) -> u16 {
    let mut halved = false;
    let mut reduction = 0;
    let mut increase = 0_u16;
    for definition in active_condition_definitions(conditions, ruleset, target) {
        match definition.movement_restriction {
            Some(crate::MovementRestriction::Stopped) => return 0,
            Some(crate::MovementRestriction::Halved) => halved = true,
            Some(crate::MovementRestriction::ReducedBy(feet)) => reduction = reduction.max(feet),
            Some(crate::MovementRestriction::IncreasedBy(feet)) => {
                increase = increase.saturating_add(feet);
            }
            None => {}
        }
    }
    // Apply positive effects before reductions and halving so every movement
    // restriction sees the target's current, modified speed.
    let speed = base_speed
        .saturating_add(increase)
        .saturating_sub(reduction);
    if halved { speed / 2 } else { speed }
}

pub(super) fn duel_creature_clearance(
    state: &GameState,
    ruleset: &RulesetCatalog,
    opponent: &crate::DuelOpponent,
) -> Result<u16, String> {
    let Some(opponent_size) = opponent.size else {
        return Ok(5);
    };
    let player_size =
        state
            .character
            .as_ref()
            .map_or(Ok(crate::CreatureSize::Medium), |character| {
                crate::physical::character_size(character, ruleset)
                    .map_err(|error| error.to_string())
            })?;
    Ok(crate::physical::creature_clearance(
        player_size,
        opponent_size,
    ))
}

pub(super) fn occupied_space_crossing_distance(
    state: &GameState,
    ruleset: &RulesetCatalog,
    opponent: &crate::DuelOpponent,
    clearance: u16,
) -> Result<u16, String> {
    let character = state
        .character
        .as_ref()
        .ok_or_else(|| "crossing an occupied space requires a character feature".to_owned())?;
    let player_size =
        crate::physical::character_size(character, ruleset).map_err(|error| error.to_string())?;
    let opponent_size = opponent
        .size
        .filter(|size| *size > player_size)
        .ok_or_else(|| "the opponent must be larger than the player".to_owned())?;
    if !crate::physical::can_move_through_larger(character, ruleset)
        || opponent.distance_feet < clearance
    {
        return Err("the player cannot cross this occupied space".to_owned());
    }
    opponent
        .distance_feet
        .checked_add(clearance)
        .and_then(|distance| distance.checked_add(opponent_size.space_feet()))
        .ok_or_else(|| "the crossing distance exceeds the supported range".to_owned())
}

pub(super) fn duel_terrain_movement_cost(
    state: &GameState,
    ruleset: &RulesetCatalog,
    environment: crate::DuelMovementEnvironment,
) -> u16 {
    match environment {
        crate::DuelMovementEnvironment::Water
            if !state.character.as_ref().is_some_and(|character| {
                character.aquatic_adaptation && crate::metamorph::has_feature(character, ruleset)
            }) =>
        {
            2
        }
        crate::DuelMovementEnvironment::Climbing
            if !character_has_effect(state, ruleset, |effect| {
                matches!(effect, crate::AtomicEffect::IgnoreClimbingMovementCost)
            }) =>
        {
            2
        }
        _ => 1,
    }
}

// Overlapping difficult terrain adds its cost only once. Clip and merge the
// areas along the traveled segment so movement outside them keeps its cost.
pub(super) fn duel_movement_cost(
    combat: &CombatState,
    from: i32,
    to: i32,
    base_cost: u16,
    ground: bool,
) -> u32 {
    let start = i64::from(from.min(to));
    let end = i64::from(from.max(to));
    let mut cost = (end - start) * i64::from(base_cost);
    if ground {
        let mut intervals: Vec<_> = combat
            .areas
            .iter()
            .filter(|area| {
                area.kind == crate::CombatAreaKind::DifficultTerrain && area.rounds_remaining > 0
            })
            .filter_map(|area| {
                let center = i64::from(area.center_feet_from_player);
                let radius = i64::from(area.radius_feet);
                let left = start.max(center - radius);
                let right = end.min(center + radius);
                (left < right).then_some((left, right))
            })
            .collect();
        intervals.sort_unstable();
        let mut covered_until = start;
        for (left, right) in intervals {
            cost += (right - left.max(covered_until)).max(0);
            covered_until = covered_until.max(right);
        }
    }
    u32::try_from(cost).unwrap_or(u32::MAX)
}

// Find the farthest whole-foot destination within the available movement.
pub(super) fn duel_distance_with_budget(
    combat: &CombatState,
    from: i32,
    to: i32,
    budget: u16,
    base_cost: u16,
    ground: bool,
) -> u16 {
    let direction = if to >= from { 1 } else { -1 };
    let mut low = 0_u16;
    let mut high = u16::try_from(from.abs_diff(to))
        .unwrap_or(u16::MAX)
        .min(budget);
    while low < high {
        let middle = low + (high - low).div_ceil(2);
        let destination = from.saturating_add(i32::from(middle) * direction);
        if duel_movement_cost(combat, from, destination, base_cost, ground) <= u32::from(budget) {
            low = middle;
        } else {
            high = middle - 1;
        }
    }
    low
}

pub(super) fn player_duel_movement_budget(
    state: &GameState,
    ruleset: &RulesetCatalog,
    combat: &CombatState,
) -> Result<(u16, u16), String> {
    let derived = derive_current_character(state, ruleset)?;
    let base_speed = configured_derived_value(derived.as_ref(), "core.derived.speed").unwrap_or(30);
    let base_speed = u16::try_from(base_speed.max(0))
        .map_err(|_| "player speed exceeds the supported range".to_owned())?;
    let base_speed = apply_exhaustion_speed(
        base_speed,
        exhaustion_effects_for_target(state, ruleset, CombatTarget::Player),
    );
    let speed = restricted_movement_speed(
        &combat.conditions,
        ruleset,
        CombatTarget::Player,
        base_speed,
    );
    if speed == 0 {
        return Err("the player cannot move at their current speed".to_owned());
    }
    let ordinary_movement_remaining =
        if combat.player_movement_used && combat.player_movement_spent_feet == 0 {
            0
        } else {
            speed.saturating_sub(combat.player_movement_spent_feet)
        };
    let movement_remaining =
        ordinary_movement_remaining.saturating_add(combat.tactical_shift_movement_remaining_feet);
    if movement_remaining == 0 {
        return Err("no movement remains this turn".to_owned());
    }
    Ok((speed, movement_remaining))
}

/// Returns how much of a move must come from Tactical Shift's extra pool.
///
/// Ordinary movement is consumed first; any movement cost beyond the normal
/// speed allowance reduces the saved bonus pool. This keeps the extra movement
/// independent when Second Wind is used after the character has already moved.
pub(super) fn tactical_shift_movement_spent(
    combat: &CombatState,
    speed: u16,
    movement_cost: u16,
) -> u16 {
    let ordinary_remaining =
        if combat.player_movement_used && combat.player_movement_spent_feet == 0 {
            0
        } else {
            speed.saturating_sub(combat.player_movement_spent_feet)
        };
    movement_cost
        .saturating_sub(ordinary_remaining)
        .min(combat.tactical_shift_movement_remaining_feet)
}

pub(super) fn player_duel_move(
    state: &GameState,
    ruleset: &RulesetCatalog,
    action: CombatAction,
) -> Result<DuelDistanceChange, String> {
    let combat = state
        .combat
        .as_ref()
        .filter(|combat| combat.outcome.is_none())
        .ok_or_else(|| "there is no active duel".to_owned())?;
    let (Some(movement), Some(opponent)) = (combat.setup.movement, combat.setup.opponent) else {
        return Err("this encounter does not define duel movement".to_owned());
    };
    if !movement.is_valid() {
        return Err("this encounter defines invalid duel movement".to_owned());
    }
    if state
        .player_character
        .as_ref()
        .is_none_or(|player| player.hp <= 0)
    {
        return Err("a conscious player character is required for duel movement".to_owned());
    }
    let (speed, movement_remaining) = player_duel_movement_budget(state, ruleset, combat)?;
    let posture_cost = if is_prone(&combat.conditions, ruleset, CombatTarget::Player) {
        2
    } else {
        1
    };
    let terrain_cost = duel_terrain_movement_cost(state, ruleset, movement.environment);
    // Crawling and difficult movement each add one foot per foot traveled.
    let feet_per_distance_foot = posture_cost + terrain_cost - 1;
    let ground = movement.environment == crate::DuelMovementEnvironment::Ground;
    let previous = opponent.distance_feet;
    let clearance = duel_creature_clearance(state, ruleset, &opponent)?;
    if action == CombatAction::MoveThroughOpponent {
        let distance = occupied_space_crossing_distance(state, ruleset, &opponent, clearance)?;
        let cost = duel_movement_cost(
            combat,
            0,
            i32::from(distance),
            feet_per_distance_foot,
            ground,
        );
        let cost = u16::try_from(cost)
            .ok()
            .filter(|cost| *cost <= movement_remaining)
            .ok_or_else(|| {
                "there is not enough movement to cross the opponent's space".to_owned()
            })?;
        return Ok(DuelDistanceChange {
            previous,
            current: clearance,
            movement_spent_feet: cost,
            legacy_movement_spent_feet: speed,
        });
    }
    let destination = match action {
        // The player moves toward the opponent along the positive axis.
        CombatAction::MoveCloser => i32::from(previous.saturating_sub(clearance)),
        CombatAction::MoveAway => -i32::from(movement.retreat_limit_feet.saturating_sub(previous)),
        _ => return Err("the command is not a duel move".to_owned()),
    };
    let distance_available = duel_distance_with_budget(
        combat,
        0,
        destination,
        movement_remaining,
        feet_per_distance_foot,
        ground,
    );
    let current = match action {
        CombatAction::MoveCloser => previous.saturating_sub(distance_available),
        CombatAction::MoveAway => previous.saturating_add(distance_available),
        _ => unreachable!(),
    };
    if current == previous {
        return Err("the player has reached the movement limit in that direction".to_owned());
    }
    let moved_feet = previous.abs_diff(current);
    Ok(DuelDistanceChange {
        previous,
        current,
        movement_spent_feet: u16::try_from(duel_movement_cost(
            combat,
            0,
            if action == CombatAction::MoveCloser {
                i32::from(moved_feet)
            } else {
                -i32::from(moved_feet)
            },
            feet_per_distance_foot,
            ground,
        ))
        .map_err(|_| "movement cost exceeds the supported range".to_owned())?,
        legacy_movement_spent_feet: speed,
    })
}

pub(super) fn enemy_duel_move(
    state: &GameState,
    combat: &CombatState,
    ruleset: &RulesetCatalog,
) -> Option<DuelDistanceChange> {
    let movement = combat
        .setup
        .movement
        .filter(|movement| movement.is_valid())?;
    let opponent = combat.setup.opponent?;
    let previous = opponent.distance_feet;
    let clearance = duel_creature_clearance(state, ruleset, &opponent).ok()?;
    let (speed, feet_per_distance_foot, dancing_in_place) =
        enemy_movement_speed(combat, ruleset, movement);
    if combat.outcome.is_none() && dancing_in_place && speed > 0 {
        return Some(DuelDistanceChange {
            previous,
            current: previous,
            movement_spent_feet: speed,
            legacy_movement_spent_feet: speed,
        });
    }
    let minimum = movement.enemy_attack_range_feet.max(clearance);
    let ground = opponent.on_ground != Some(false);
    let traveled = duel_distance_with_budget(
        combat,
        i32::from(previous),
        i32::from(minimum.min(previous)),
        speed,
        feet_per_distance_foot,
        ground,
    );
    let current = previous.saturating_sub(traveled);
    (combat.outcome.is_none() && current < previous).then_some(DuelDistanceChange {
        previous,
        current,
        movement_spent_feet: u16::try_from(duel_movement_cost(
            combat,
            i32::from(current),
            i32::from(previous),
            feet_per_distance_foot,
            ground,
        ))
        .unwrap_or(u16::MAX),
        legacy_movement_spent_feet: speed,
    })
}

pub(super) fn enemy_movement_speed(
    combat: &CombatState,
    ruleset: &RulesetCatalog,
    movement: crate::DuelMovement,
) -> (u16, u16, bool) {
    let enemy_effects = ruleset
        .exhaustion
        .as_ref()
        .map_or_else(crate::ExhaustionEffects::default, |profile| {
            profile.effects_at_level(combat.enemy_exhaustion_levels)
        });
    let enemy_speed = apply_exhaustion_speed(movement.enemy_speed_feet, enemy_effects);
    let speed = restricted_movement_speed(
        &combat.conditions,
        ruleset,
        CombatTarget::Enemy,
        enemy_speed,
    );
    let dancing_in_place = combat.conditions.iter().any(|active| {
        active.target == CombatTarget::Enemy
            && active.rounds_remaining > 0
            && condition_has_tag(
                ruleset,
                &active.condition,
                crate::ConditionTag::DancingInPlace,
            )
    });
    let feet_per_distance_foot = if is_prone(&combat.conditions, ruleset, CombatTarget::Enemy) {
        2
    } else {
        1
    };
    (speed, feet_per_distance_foot, dancing_in_place)
}

pub(super) fn enemy_zone_move(
    state: &GameState,
    combat: &CombatState,
    ruleset: &RulesetCatalog,
    zone: &ContentId,
) -> Option<DuelDistanceChange> {
    if combat.outcome.is_some() || !combat.boss_allows(crate::BossAction::MoveToZone) {
        return None;
    }
    let movement = combat
        .setup
        .movement
        .filter(|movement| movement.is_valid())?;
    let opponent = combat.setup.opponent?;
    let clearance = i32::from(duel_creature_clearance(state, ruleset, &opponent).ok()?);
    let field = combat.battlefield.as_ref()?;
    let player = *field.positions.get(&crate::BattlefieldActor::Player)?;
    let position = *field.positions.get(&crate::BattlefieldActor::Opponent)?;
    let zone = combat
        .setup
        .battlefield
        .as_ref()?
        .tactics
        .as_ref()?
        .zones
        .iter()
        .find(|entry| entry.id == *zone)?;
    if zone.start > zone.end {
        return None;
    }
    let direction = if position >= player { 1 } else { -1 };
    if (direction > 0 && zone.end < player.saturating_add(clearance))
        || (direction < 0 && zone.start > player.saturating_sub(clearance))
    {
        return None;
    }
    let destination = position.clamp(zone.start, zone.end);
    if destination == position {
        return None;
    }
    let (speed, cost, dancing) = enemy_movement_speed(combat, ruleset, movement);
    if speed == 0 || dancing {
        return None;
    }
    let destination_distance = if direction > 0 {
        destination.saturating_sub(player)
    } else {
        player.saturating_sub(destination)
    }
    .max(clearance);
    let previous = i32::from(opponent.distance_feet);
    let ground = opponent.on_ground != Some(false);
    let traveled =
        duel_distance_with_budget(combat, previous, destination_distance, speed, cost, ground);
    if traveled == 0 {
        return None;
    }
    let current = if destination_distance >= previous {
        opponent.distance_feet.checked_add(traveled)?
    } else {
        opponent.distance_feet.checked_sub(traveled)?
    };
    let movement_spent_feet = u16::try_from(duel_movement_cost(
        combat,
        previous,
        i32::from(current),
        cost,
        ground,
    ))
    .ok()?;
    Some(DuelDistanceChange {
        previous: opponent.distance_feet,
        current,
        movement_spent_feet,
        legacy_movement_spent_feet: speed,
    })
}
