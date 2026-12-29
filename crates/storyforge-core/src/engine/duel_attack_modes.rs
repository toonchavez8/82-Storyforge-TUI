//! Apply attack roll modes and condition consumption.

use super::{
    Ability, CombatState, CombatTarget, GameState, RulesetCatalog, active_character_features,
    active_condition_definitions, armor_impairs_ability, condition_has_tag,
    exhaustion_effects_for_target,
};

pub(super) fn spend_next_attack_conditions_at_target(
    state: &mut GameState,
    ruleset: &RulesetCatalog,
    attacker: CombatTarget,
    attack_target: CombatTarget,
) {
    if let Some(combat) = state.combat.as_mut() {
        let vex_condition = combat.vex_condition.clone();
        let vex_target = combat.vex_target.unwrap_or(CombatTarget::Enemy);
        let mut spent_vex = false;
        combat.conditions.retain(|active| {
            if active.target != attacker || !is_spent_by_next_attack(ruleset, &active.condition) {
                return true;
            }
            let is_vex = active.target == CombatTarget::Player
                && condition_has_tag(
                    ruleset,
                    &active.condition,
                    crate::ConditionTag::AdvantageOnNextAttack,
                )
                && vex_condition
                    .as_ref()
                    .is_none_or(|condition| condition == &active.condition);
            if is_vex && attack_target != vex_target {
                return true;
            }
            spent_vex |= is_vex;
            false
        });
        if spent_vex {
            combat.vex_condition = None;
            combat.vex_target = None;
        }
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
    attack_target: CombatTarget,
) -> Option<GameState> {
    let has_condition = state.combat.as_ref().is_some_and(|combat| {
        let vex_condition = combat.vex_condition.as_ref();
        let vex_target = combat.vex_target.unwrap_or(CombatTarget::Enemy);
        combat.conditions.iter().any(|active| {
            active.target == attacker
                && active.rounds_remaining > 0
                && is_spent_by_next_attack(ruleset, &active.condition)
                && (!(active.target == CombatTarget::Player
                    && condition_has_tag(
                        ruleset,
                        &active.condition,
                        crate::ConditionTag::AdvantageOnNextAttack,
                    )
                    && vex_condition.is_none_or(|condition| condition == &active.condition))
                    || attack_target == vex_target)
        })
    });
    has_condition.then(|| {
        let mut projected = state.clone();
        spend_next_attack_conditions_at_target(&mut projected, ruleset, attacker, attack_target);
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
    attack_target: CombatTarget,
) -> GameState {
    let mut projected = state.clone();
    spend_next_attack_conditions_at_target(
        &mut projected,
        ruleset,
        CombatTarget::Player,
        attack_target,
    );
    if let Some(combat) = projected.combat.as_mut() {
        combat.conditions.retain(|active| {
            active.target != CombatTarget::Player || active.condition != condition.condition
        });
        combat.conditions.push(condition.clone());
        combat.vex_condition = Some(condition.condition.clone());
        combat.vex_target = Some(attack_target);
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
            let target_bound_vex = attacker == CombatTarget::Player
                && definition
                    .tags
                    .contains(&crate::ConditionTag::AdvantageOnNextAttack)
                && combat
                    .vex_condition
                    .as_ref()
                    .is_none_or(|condition| condition == &active.condition)
                && combat.vex_target.unwrap_or(CombatTarget::Enemy) != target;
            if target_bound_vex {
                continue;
            }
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
                    let target_distance = match target {
                        CombatTarget::Enemy => {
                            combat.setup.opponent.map(|opponent| opponent.distance_feet)
                        }
                        CombatTarget::AdditionalOpponent(id) => combat
                            .setup
                            .additional_opponents
                            .iter()
                            .find(|opponent| opponent.id == id)
                            .map(|opponent| opponent.targeting.distance_feet),
                        CombatTarget::Player | CombatTarget::Ally(_) => None,
                    };
                    target_distance.map_or(definition.attack_rolls_against, |distance| {
                        Some(if distance <= 5 {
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
    weapon_strike_attack_mode_at_target(state, profile, ruleset, CombatTarget::Enemy)
}

pub(super) fn weapon_strike_attack_mode_at_target(
    state: &GameState,
    profile: &crate::WeaponProfile,
    ruleset: &RulesetCatalog,
    target: CombatTarget,
) -> crate::RollMode {
    weapon_attack_mode_at_range(state, profile, ruleset, profile.normal_range_feet, target)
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
        CombatTarget::Enemy,
    )
}

fn weapon_attack_mode_at_range(
    state: &GameState,
    profile: &crate::WeaponProfile,
    ruleset: &RulesetCatalog,
    normal_range: Option<u16>,
    target: CombatTarget,
) -> crate::RollMode {
    let combat = state.combat.as_ref();
    let ranged_disadvantage = normal_range.map(|normal_range| {
        combat.is_some_and(|combat| {
            let distance = match target {
                CombatTarget::Player | CombatTarget::Ally(_) => None,
                CombatTarget::Enemy => combat
                    .setup
                    .opponent
                    .map(|opponent| (opponent.distance_feet, opponent.hostile)),
                CombatTarget::AdditionalOpponent(id) => combat
                    .setup
                    .additional_opponents
                    .iter()
                    .find(|opponent| opponent.id == id)
                    .map(|opponent| (opponent.targeting.distance_feet, opponent.targeting.hostile)),
            };
            distance.is_some_and(|(distance, hostile)| {
                distance > normal_range
                    || (distance <= 5
                        && hostile
                        && !active_condition_definitions(&combat.conditions, ruleset, target).any(
                            |condition| {
                                condition.prevents_actions
                                    || condition.tags.contains(&crate::ConditionTag::Blinded)
                            },
                        )
                        && !combat.area_blocks_sight_between(target, CombatTarget::Player))
            })
        })
    });
    combat_attack_roll_mode_with_range(
        state,
        combat,
        CombatTarget::Player,
        target,
        ruleset,
        ranged_disadvantage,
        armor_impairs_ability(state, ruleset, profile.attack_ability),
    )
}

#[cfg(test)]
pub(super) fn unarmed_strike_attack_mode(
    state: &GameState,
    ruleset: &RulesetCatalog,
) -> crate::RollMode {
    unarmed_strike_attack_mode_at_target(state, ruleset, CombatTarget::Enemy)
}

pub(super) fn unarmed_strike_attack_mode_at_target(
    state: &GameState,
    ruleset: &RulesetCatalog,
    target: CombatTarget,
) -> crate::RollMode {
    combat_attack_roll_mode_with_range(
        state,
        state.combat.as_ref(),
        CombatTarget::Player,
        target,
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
