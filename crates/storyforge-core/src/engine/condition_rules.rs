//! Apply condition durations, armor, and saving-throw modifiers.

use super::{
    CombatCondition, CombatState, CombatTarget, ContentId, GameState, RulesetCatalog,
    active_condition_definitions, armor_impairs_ability, condition_has_tag, cover_bonus,
    exhaustion_effects_for_target, saving_throw_ability,
};

/// Restores saved conditions after their timed suppressor leaves the active timeline.
pub(super) fn restore_expired_condition_suppressions(state: &mut GameState) {
    if state.condition_suppressions.is_empty() {
        return;
    }

    let active_conditions = state
        .combat
        .as_ref()
        .filter(|combat| combat.outcome.is_none())
        .map(|combat| &combat.conditions)
        .or_else(|| state.world.as_ref().map(|world| &world.timed_conditions));
    let Some(active_conditions) = active_conditions else {
        return;
    };
    let mut pending = Vec::new();
    let mut resumed = Vec::new();
    for suppression in std::mem::take(&mut state.condition_suppressions) {
        let suppressor_active = active_conditions.iter().any(|active| {
            active.target == CombatTarget::Player
                && active.condition == suppression.suppressor
                && active.rounds_remaining > 0
        });
        if suppressor_active {
            pending.push(suppression);
        } else {
            resumed.push(suppression.condition);
        }
    }

    if let Some(combat) = state
        .combat
        .as_mut()
        .filter(|combat| combat.outcome.is_none())
    {
        restore_conditions(&mut combat.conditions, resumed);
    } else if let Some(world) = state.world.as_mut() {
        restore_conditions(&mut world.timed_conditions, resumed);
    }
    state.condition_suppressions = pending;
}

fn restore_conditions(conditions: &mut Vec<CombatCondition>, resumed: Vec<CombatCondition>) {
    for condition in resumed {
        if !conditions.contains(&condition) {
            conditions.push(condition);
        }
    }
}

pub(super) fn decrement_timed_conditions(
    conditions: &mut Vec<CombatCondition>,
    elapsed_rounds: u16,
    ruleset: &RulesetCatalog,
) {
    for condition in conditions.iter_mut() {
        if !condition_has_tag(
            ruleset,
            &condition.condition,
            crate::ConditionTag::UntilDispelled,
        ) && !condition_has_tag(
            ruleset,
            &condition.condition,
            crate::ConditionTag::UntilHarmed,
        ) && !condition_has_tag(
            ruleset,
            &condition.condition,
            crate::ConditionTag::PersistentForm,
        ) {
            condition.rounds_remaining = condition.rounds_remaining.saturating_sub(elapsed_rounds);
        }
    }
    conditions.retain(|condition| condition.rounds_remaining > 0);
}

pub(super) fn clear_harm_bound_conditions(
    conditions: &mut Vec<CombatCondition>,
    ruleset: &RulesetCatalog,
    target: CombatTarget,
    except: Option<&ContentId>,
) {
    conditions.retain(|active| {
        active.target != target
            || except == Some(&active.condition)
            || !condition_has_tag(ruleset, &active.condition, crate::ConditionTag::UntilHarmed)
    });
}

/// Clears player-harmed conditions on a target and Beast Whisperer calm on its identical beasts.
pub(super) fn clear_player_harmed_conditions(
    conditions: &mut Vec<CombatCondition>,
    ruleset: &RulesetCatalog,
    setup: &crate::DuelSetup,
    target: CombatTarget,
    except: Option<&ContentId>,
) {
    clear_harm_bound_conditions(conditions, ruleset, target, except);
    conditions.retain(|active| {
        except == Some(&active.condition)
            || !is_beast_whisperer_condition(ruleset, &active.condition)
            || !setup.are_identical_beasts(active.target, target)
    });
}

/// Returns combat conditions after a companion's positive damage to a target.
///
/// Current companion strikes do not impose conditions, so this transition only
/// ends Beast Whisperer calm on the harmed beast and its explicitly linked
/// identical-beast group.
pub(super) fn conditions_after_companion_harm(
    previous: &[CombatCondition],
    ruleset: &RulesetCatalog,
    setup: &crate::DuelSetup,
    target: CombatTarget,
) -> Vec<CombatCondition> {
    let mut current = previous.to_vec();
    current.retain(|active| {
        !is_beast_whisperer_condition(ruleset, &active.condition)
            || !setup.are_identical_beasts(active.target, target)
    });
    current
}

/// Clears conditions whose authored rules end when the player harms this target.
///
/// Spell damage is nested inside a targeted cast event, so its replay applies
/// this transition while validating the damage snapshot rather than emitting a
/// separate top-level damage event.
pub(super) fn clear_conditions_ended_by_player_harm(
    conditions: &mut Vec<CombatCondition>,
    ruleset: &RulesetCatalog,
    setup: &crate::DuelSetup,
    target: CombatTarget,
) {
    clear_player_harmed_conditions(conditions, ruleset, setup, target, None);
    conditions.retain(|active| {
        active.target != target
            || !ruleset.conditions.iter().any(|definition| {
                definition.id == active.condition && definition.ends_when_harmed_by_player
            })
    });
}

pub(super) fn conditions_after_player_harm(
    previous: &[CombatCondition],
    ruleset: &RulesetCatalog,
    setup: &crate::DuelSetup,
    target: CombatTarget,
) -> Vec<CombatCondition> {
    let mut current = previous.to_vec();
    clear_conditions_ended_by_player_harm(&mut current, ruleset, setup, target);
    current
}

fn is_beast_whisperer_condition(ruleset: &RulesetCatalog, condition: &ContentId) -> bool {
    ruleset.features.iter().any(|feature| {
        feature.effects.iter().any(|effect| {
            matches!(
                effect,
                crate::AtomicEffect::CalmBeast {
                    condition: calm_condition,
                    ..
                } if calm_condition == condition
            )
        })
    })
}

pub(super) fn condition_armor_class_modifier(
    conditions: &[CombatCondition],
    ruleset: &RulesetCatalog,
    target: CombatTarget,
) -> Result<i16, String> {
    active_condition_definitions(conditions, ruleset, target)
        .filter_map(|condition| condition.armor_class_modifier)
        .try_fold(0_i16, |total, modifier| {
            total.checked_add(i16::from(modifier)).ok_or_else(|| {
                "condition armor class modifiers exceed the supported range".to_owned()
            })
        })
}

pub(super) fn armor_class_with_conditions(
    base: u8,
    conditions: &[CombatCondition],
    ruleset: &RulesetCatalog,
    target: CombatTarget,
) -> Result<u8, String> {
    let adjusted = i16::from(base)
        .checked_add(condition_armor_class_modifier(conditions, ruleset, target)?)
        .ok_or_else(|| "condition-adjusted armor class exceeds the supported range".to_owned())?;
    adjusted
        .try_into()
        .map_err(|_| "condition-adjusted armor class exceeds the supported range".to_owned())
}

pub(super) fn duel_cover(combat: &CombatState, target: CombatTarget) -> crate::Cover {
    combat.cover_against(target)
}

/// Returns physical cover from a named attacker, including directional barriers.
/// Spell attack calculations use geometric cover and check barriers by level.
pub(super) fn duel_attack_cover(
    combat: &CombatState,
    source: CombatTarget,
    target: CombatTarget,
) -> crate::Cover {
    if combat.barrier_blocks_effect_from(source, target, None) {
        crate::Cover::Full
    } else {
        combat.cover_between_actors(&source.into(), &target.into())
    }
}

pub(super) fn duel_armor_class(
    base: u8,
    combat: &CombatState,
    ruleset: &RulesetCatalog,
    target: CombatTarget,
) -> Result<u8, String> {
    duel_armor_class_with_cover(base, combat, ruleset, target, duel_cover(combat, target))
}

pub(super) fn duel_armor_class_with_cover(
    base: u8,
    combat: &CombatState,
    ruleset: &RulesetCatalog,
    target: CombatTarget,
    cover: crate::Cover,
) -> Result<u8, String> {
    let base = armor_class_with_conditions(base, &combat.conditions, ruleset, target)?;
    let bonus = cover_bonus(cover, ruleset)?;
    base.checked_add(bonus)
        .ok_or_else(|| "cover-adjusted armor class exceeds the supported range".to_owned())
}

pub(super) fn condition_save_roll_factors(
    conditions: &[CombatCondition],
    ruleset: &RulesetCatalog,
    target: CombatTarget,
    ability: &crate::ContentId,
) -> (bool, bool) {
    condition_save_roll_factors_excluding(conditions, ruleset, target, ability, None)
}

pub(super) fn condition_save_roll_factors_excluding(
    conditions: &[CombatCondition],
    ruleset: &RulesetCatalog,
    target: CombatTarget,
    ability: &crate::ContentId,
    excluded_condition: Option<&crate::ContentId>,
) -> (bool, bool) {
    let has_advantage = conditions.iter().any(|active| {
        active.target == target
            && active.rounds_remaining > 0
            && excluded_condition.is_none_or(|excluded| &active.condition != excluded)
            && ruleset.conditions.iter().any(|condition| {
                condition.id == active.condition
                    && condition
                        .tags
                        .contains(&crate::ConditionTag::AdvantageOnSavingThrows)
            })
    });
    let has_disadvantage = conditions.iter().any(|active| {
        active.target == target
            && active.rounds_remaining > 0
            && excluded_condition.is_none_or(|excluded| &active.condition != excluded)
            && ruleset.conditions.iter().any(|condition| {
                condition.id == active.condition
                    && condition.disadvantage_on_saves.contains(ability)
            })
    });
    (has_advantage, has_disadvantage)
}

pub(super) fn save_roll_mode(advantage: bool, disadvantage: bool) -> crate::RollMode {
    match (advantage, disadvantage) {
        (true, false) => crate::RollMode::Advantage,
        (false, true) => crate::RollMode::Disadvantage,
        _ => crate::RollMode::Normal,
    }
}

pub(super) fn combat_save_roll_mode_excluding(
    state: &GameState,
    conditions: &[CombatCondition],
    ruleset: &RulesetCatalog,
    target: CombatTarget,
    ability: &crate::ContentId,
    excluded_condition: Option<&crate::ContentId>,
) -> crate::RollMode {
    let (advantage, condition_disadvantage) = condition_save_roll_factors_excluding(
        conditions,
        ruleset,
        target,
        ability,
        excluded_condition,
    );
    save_roll_mode(
        advantage,
        condition_disadvantage
            || exhaustion_effects_for_target(state, ruleset, target).attack_and_save_disadvantage
            || lunar_save_disadvantage(state, ruleset, target, ability)
            || (target == CombatTarget::Player
                && saving_throw_ability(ability)
                    .is_some_and(|ability| armor_impairs_ability(state, ruleset, ability))),
    )
}

pub(super) fn combat_save_roll_mode(
    state: &GameState,
    conditions: &[CombatCondition],
    ruleset: &RulesetCatalog,
    target: CombatTarget,
    ability: &crate::ContentId,
) -> crate::RollMode {
    let (advantage, condition_disadvantage) =
        condition_save_roll_factors(conditions, ruleset, target, ability);
    save_roll_mode(
        advantage,
        condition_disadvantage
            || exhaustion_effects_for_target(state, ruleset, target).attack_and_save_disadvantage
            || lunar_save_disadvantage(state, ruleset, target, ability)
            || (target == CombatTarget::Player
                && saving_throw_ability(ability)
                    .is_some_and(|ability| armor_impairs_ability(state, ruleset, ability))),
    )
}

pub(super) fn lunar_save_disadvantage(
    state: &GameState,
    ruleset: &RulesetCatalog,
    target: CombatTarget,
    ability: &ContentId,
) -> bool {
    target == CombatTarget::Player
        && state.character.as_ref().is_some_and(|character| {
            crate::lunar_recovery_effects(character, ruleset, state.world.as_ref())
                .ability_penalties
                .contains_key(ability)
        })
}

pub(super) fn apply_save_disadvantage(
    mode: crate::RollMode,
    disadvantage: bool,
) -> crate::RollMode {
    match (mode, disadvantage) {
        (crate::RollMode::Advantage, true) => crate::RollMode::Normal,
        (crate::RollMode::Normal | crate::RollMode::Disadvantage, true) => {
            crate::RollMode::Disadvantage
        }
        (mode, false) => mode,
    }
}
