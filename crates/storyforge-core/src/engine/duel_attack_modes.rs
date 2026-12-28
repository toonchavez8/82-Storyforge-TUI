//! Apply attack roll modes and condition consumption.

use super::{
    Ability, CombatState, CombatTarget, GameState, RulesetCatalog, active_character_features,
    active_condition_definitions, armor_impairs_ability, condition_has_tag,
    exhaustion_effects_for_target,
};

pub(super) fn spend_next_attack_conditions(
    state: &mut GameState,
    ruleset: &RulesetCatalog,
    attacker: CombatTarget,
) {
    if let Some(combat) = state.combat.as_mut() {
        combat.conditions.retain(|active| {
            active.target != attacker || !is_spent_by_next_attack(ruleset, &active.condition)
        });
    }
}

fn is_spent_by_next_attack(ruleset: &RulesetCatalog, condition: &crate::ContentId) -> bool {
    condition_has_tag(
        ruleset,
        condition,
        crate::ConditionTag::DisadvantageOnNextAttack,
    ) || condition_has_tag(
        ruleset,
        condition,
        crate::ConditionTag::AdvantageOnNextAttack,
    )
}

pub(super) fn next_attack_projection(
    state: &GameState,
    ruleset: &RulesetCatalog,
    attacker: CombatTarget,
) -> Option<GameState> {
    let has_condition = state.combat.as_ref().is_some_and(|combat| {
        combat.conditions.iter().any(|active| {
            active.target == attacker
                && active.rounds_remaining > 0
                && is_spent_by_next_attack(ruleset, &active.condition)
        })
    });
    has_condition.then(|| {
        let mut projected = state.clone();
        spend_next_attack_conditions(&mut projected, ruleset, attacker);
        projected
    })
}

/// Projects a newly granted one-attack condition for later attacks in this action.
///
/// Replay consumes an older Vex condition when the current attack resolves,
/// then applies the event-generated replacement. This projection mirrors that
/// order before another attack in the same action is rolled.
pub(super) fn project_next_attack_condition(
    state: &GameState,
    ruleset: &RulesetCatalog,
    condition: &crate::CombatCondition,
) -> GameState {
    let mut projected = state.clone();
    spend_next_attack_conditions(&mut projected, ruleset, CombatTarget::Player);
    if let Some(combat) = projected.combat.as_mut() {
        combat.conditions.retain(|active| {
            active.target != CombatTarget::Player || active.condition != condition.condition
        });
        combat.conditions.push(condition.clone());
    }
    projected
}

pub(super) fn condition_attack_roll_mode(
    combat: Option<&CombatState>,
    attacker: CombatTarget,
    target: CombatTarget,
    ruleset_catalog: &RulesetCatalog,
    feature_advantage: bool,
    initial_disadvantage: bool,
) -> crate::RollMode {
    condition_attack_roll_mode_for_weapon(
        combat,
        attacker,
        target,
        ruleset_catalog,
        feature_advantage,
        initial_disadvantage,
        false,
    )
}

pub(super) fn condition_attack_roll_mode_for_weapon(
    combat: Option<&CombatState>,
    attacker: CombatTarget,
    target: CombatTarget,
    ruleset_catalog: &RulesetCatalog,
    feature_advantage: bool,
    initial_disadvantage: bool,
    ranged_attack: bool,
) -> crate::RollMode {
    let Some(combat) = combat else {
        return attack_mode_from_flags(feature_advantage, initial_disadvantage);
    };
    let mut advantage = feature_advantage;
    let mut disadvantage = initial_disadvantage;
    for active in combat.conditions.iter().filter(|active| {
        (active.target == attacker || active.target == target) && active.rounds_remaining > 0
    }) {
        let Some(definition) = ruleset_catalog
            .conditions
            .iter()
            .find(|definition| definition.id == active.condition)
        else {
            continue;
        };
        if active.target == attacker {
            disadvantage |= definition
                .tags
                .contains(&crate::ConditionTag::DisadvantageOnNextAttack);
            advantage |= definition
                .tags
                .contains(&crate::ConditionTag::AdvantageOnNextAttack);
            accumulate_attack_roll_mode(
                definition.attack_rolls_by,
                &mut advantage,
                &mut disadvantage,
            );
        }
        if active.target == target {
            let mode = if condition_has_tag(
                ruleset_catalog,
                &active.condition,
                crate::ConditionTag::Prone,
            ) {
                if ranged_attack {
                    Some(crate::RollMode::Disadvantage)
                } else {
                    combat
                        .setup
                        .opponent
                        .map_or(definition.attack_rolls_against, |opponent| {
                            Some(if opponent.distance_feet <= 5 {
                                crate::RollMode::Advantage
                            } else {
                                crate::RollMode::Disadvantage
                            })
                        })
                }
            } else {
                definition.attack_rolls_against
            };
            accumulate_attack_roll_mode(mode, &mut advantage, &mut disadvantage);
        }
    }
    attack_mode_from_flags(advantage, disadvantage)
}

pub(super) fn attack_mode_from_flags(advantage: bool, disadvantage: bool) -> crate::RollMode {
    match (advantage, disadvantage) {
        (true, false) => crate::RollMode::Advantage,
        (false, true) => crate::RollMode::Disadvantage,
        (true, true) | (false, false) => crate::RollMode::Normal,
    }
}

pub(super) fn broomstick_flight_disadvantage(
    state: &GameState,
    combat: Option<&CombatState>,
    attacker: CombatTarget,
    ruleset_catalog: &RulesetCatalog,
) -> bool {
    attacker == CombatTarget::Player
        && combat
            .and_then(|combat| combat.setup.movement)
            .is_some_and(|movement| {
                movement.environment == crate::DuelMovementEnvironment::BroomstickFlight
            })
        && !active_character_features(state, ruleset_catalog).any(|feature| {
            feature
                .effects
                .contains(&crate::AtomicEffect::IgnoreBroomstickFlightAttackDisadvantage)
        })
}

pub(super) fn combat_attack_roll_mode(
    state: &GameState,
    combat: Option<&CombatState>,
    attacker: CombatTarget,
    target: CombatTarget,
    ruleset_catalog: &RulesetCatalog,
) -> crate::RollMode {
    combat_attack_roll_mode_with_range(
        state,
        combat,
        attacker,
        target,
        ruleset_catalog,
        None,
        false,
    )
}

pub(super) fn combat_attack_roll_mode_with_range(
    state: &GameState,
    combat: Option<&CombatState>,
    attacker: CombatTarget,
    target: CombatTarget,
    ruleset_catalog: &RulesetCatalog,
    ranged_disadvantage: Option<bool>,
    armor_disadvantage: bool,
) -> crate::RollMode {
    let grapple_advantage = attacker == CombatTarget::Player
        && target == CombatTarget::Enemy
        && combat.is_some_and(|combat| {
            combat.conditions.iter().any(|active| {
                active.target == target
                    && active.rounds_remaining > 0
                    && active.source_spell.is_none()
                    && condition_has_tag(
                        ruleset_catalog,
                        &active.condition,
                        crate::ConditionTag::GrappleContest,
                    )
            })
        })
        && active_character_features(state, ruleset_catalog)
            .flat_map(|feature| &feature.effects)
            .any(|effect| {
                matches!(
                    effect,
                    crate::AtomicEffect::GrantAttackAdvantageAgainstGrappled
                )
            });
    let sunlight_disadvantage = attacker == CombatTarget::Player
        && crate::vision::sunlight_disadvantage(state, ruleset_catalog)
        && combat.is_some_and(|combat| {
            combat.in_direct_sunlight(&attacker.into()) || combat.in_direct_sunlight(&target.into())
        });
    let disadvantage = ranged_disadvantage == Some(true)
        || armor_disadvantage
        || sunlight_disadvantage
        || broomstick_flight_disadvantage(state, combat, attacker, ruleset_catalog)
        || exhaustion_effects_for_target(state, ruleset_catalog, attacker)
            .attack_and_save_disadvantage;
    if ranged_disadvantage.is_none() {
        return condition_attack_roll_mode(
            combat,
            attacker,
            target,
            ruleset_catalog,
            grapple_advantage,
            disadvantage,
        );
    }
    condition_attack_roll_mode_for_weapon(
        combat,
        attacker,
        target,
        ruleset_catalog,
        grapple_advantage,
        disadvantage,
        ranged_disadvantage.is_some(),
    )
}

pub(super) fn weapon_strike_attack_mode(
    state: &GameState,
    profile: &crate::WeaponProfile,
    ruleset: &RulesetCatalog,
) -> crate::RollMode {
    weapon_attack_mode_at_range(state, profile, ruleset, profile.normal_range_feet)
}

pub(super) fn weapon_throw_attack_mode(
    state: &GameState,
    profile: &crate::WeaponProfile,
    ruleset: &RulesetCatalog,
) -> crate::RollMode {
    weapon_attack_mode_at_range(
        state,
        profile,
        ruleset,
        profile.thrown_range.map(|range| range.normal_feet),
    )
}

fn weapon_attack_mode_at_range(
    state: &GameState,
    profile: &crate::WeaponProfile,
    ruleset: &RulesetCatalog,
    normal_range: Option<u16>,
) -> crate::RollMode {
    let combat = state.combat.as_ref();
    let ranged_disadvantage = normal_range.map(|normal_range| {
        combat.is_some_and(|combat| {
            combat.setup.opponent.is_some_and(|opponent| {
                opponent.distance_feet > normal_range
                    || (opponent.distance_feet <= 5
                        && opponent.hostile
                        && !active_condition_definitions(
                            &combat.conditions,
                            ruleset,
                            CombatTarget::Enemy,
                        )
                        .any(|condition| {
                            condition.prevents_actions
                                || condition.tags.contains(&crate::ConditionTag::Blinded)
                        })
                        && !combat
                            .area_blocks_sight_between(CombatTarget::Enemy, CombatTarget::Player))
            })
        })
    });
    combat_attack_roll_mode_with_range(
        state,
        combat,
        CombatTarget::Player,
        CombatTarget::Enemy,
        ruleset,
        ranged_disadvantage,
        armor_impairs_ability(state, ruleset, profile.attack_ability),
    )
}

pub(super) fn unarmed_strike_attack_mode(
    state: &GameState,
    ruleset: &RulesetCatalog,
) -> crate::RollMode {
    combat_attack_roll_mode_with_range(
        state,
        state.combat.as_ref(),
        CombatTarget::Player,
        CombatTarget::Enemy,
        ruleset,
        None,
        armor_impairs_ability(state, ruleset, Ability::Strength),
    )
}

pub(super) fn accumulate_attack_roll_mode(
    mode: Option<crate::RollMode>,
    advantage: &mut bool,
    disadvantage: &mut bool,
) {
    match mode {
        Some(crate::RollMode::Advantage) => *advantage = true,
        Some(crate::RollMode::Disadvantage) => *disadvantage = true,
        Some(crate::RollMode::Normal) | None => {}
    }
}
