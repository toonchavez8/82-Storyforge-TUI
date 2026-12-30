//! Apply ability, armor, exhaustion, and saving-throw modifiers.

use super::{
    Ability, CombatCondition, CombatTarget, ContentId, GameState, ProficiencyDomain,
    RulesetCatalog, SpellEffect, active_condition_definitions, active_timeline_conditions,
    combat_conditions, derive_current_character, duel_cover, effective_exhaustion_levels,
    saving_throw_ability,
};

pub(super) fn effects_apply_condition_tag_filter(
    effects: &[SpellEffect],
    condition_tag: crate::ConditionTag,
    excluded_tag: Option<crate::ConditionTag>,
    ruleset_catalog: &RulesetCatalog,
) -> bool {
    effects.iter().any(|effect| match effect {
        SpellEffect::ApplyCondition { condition, .. }
        | SpellEffect::ApplyTemporaryExhaustionCondition { condition, .. }
        | SpellEffect::HitPointBudgetAreaCondition { condition, .. } => ruleset_catalog
            .conditions
            .iter()
            .find(|definition| definition.id == *condition)
            .is_some_and(|definition| {
                definition.tags.contains(&condition_tag)
                    && excluded_tag.is_none_or(|tag| !definition.tags.contains(&tag))
            }),
        SpellEffect::RangedSpellAttack { on_hit, .. } => {
            effects_apply_condition_tag_filter(on_hit, condition_tag, excluded_tag, ruleset_catalog)
        }
        SpellEffect::ApplyConditionOnSaveFailureBy { effect, .. } => {
            effects_apply_condition_tag_filter(
                std::slice::from_ref(effect.as_ref()),
                condition_tag,
                excluded_tag,
                ruleset_catalog,
            )
        }
        SpellEffect::ConditionalConditionByTargetHitPoints {
            at_or_below, above, ..
        }
        | SpellEffect::ConditionalByTargetHitPoints {
            at_or_below, above, ..
        } => {
            effects_apply_condition_tag_filter(
                std::slice::from_ref(at_or_below.as_ref()),
                condition_tag,
                excluded_tag,
                ruleset_catalog,
            ) || effects_apply_condition_tag_filter(
                std::slice::from_ref(above.as_ref()),
                condition_tag,
                excluded_tag,
                ruleset_catalog,
            )
        }
        SpellEffect::SavingThrow {
            on_success,
            on_failure,
            upcast,
            ..
        } => {
            effects_apply_condition_tag_filter(
                on_success,
                condition_tag,
                excluded_tag,
                ruleset_catalog,
            ) || effects_apply_condition_tag_filter(
                on_failure,
                condition_tag,
                excluded_tag,
                ruleset_catalog,
            ) || upcast.iter().any(|step| {
                effects_apply_condition_tag_filter(
                    &step.additional_effects,
                    condition_tag,
                    excluded_tag,
                    ruleset_catalog,
                )
            })
        }
        SpellEffect::Area { effects, .. } => effects_apply_condition_tag_filter(
            effects,
            condition_tag,
            excluded_tag,
            ruleset_catalog,
        ),
        SpellEffect::Damage { .. }
        | SpellEffect::CastingAbilityDamage { .. }
        | SpellEffect::Healing { .. }
        | SpellEffect::CastingAbilityHealing { .. }
        | SpellEffect::AddExhaustion { .. }
        | SpellEffect::RemoveCondition { .. }
        | SpellEffect::RemoveOneCondition { .. }
        | SpellEffect::DispelSpell { .. }
        | SpellEffect::DispelAllSpells
        | SpellEffect::DispelSpellsByConditionTag { .. }
        | SpellEffect::DispelCombatAreasBySpellTag { .. }
        | SpellEffect::Knockback { .. }
        | SpellEffect::PullTogether { .. }
        | SpellEffect::DropHeldObject { .. }
        | SpellEffect::ProtectHeldObjectAgainstDisarm { .. }
        | SpellEffect::Stabilize
        | SpellEffect::RestoreResource { .. }
        | SpellEffect::SceneFlag { .. }
        | SpellEffect::CreateCombatArea { .. }
        | SpellEffect::PointWandNorth
        | SpellEffect::InterruptHostileSpell { .. }
        | SpellEffect::KillTarget
        | SpellEffect::PriorIncantato => false,
    })
}
pub(super) fn target_saving_throw_modifier(
    state: &GameState,
    ruleset: &RulesetCatalog,
    target: CombatTarget,
    ability: &crate::ContentId,
    conditions: &[CombatCondition],
) -> Result<i16, String> {
    let value = match target {
        CombatTarget::Enemy => state
            .combat
            .as_ref()
            .and_then(|combat| combat.setup.enemy_saving_throw_modifiers.get(ability))
            .copied()
            .map(i16::from)
            .ok_or_else(|| {
                format!("the duel opponent has no configured save modifier for `{ability}`")
            })?,
        CombatTarget::AdditionalOpponent(id) => state
            .combat
            .as_ref()
            .and_then(|combat| {
                combat
                    .setup
                    .additional_opponents
                    .iter()
                    .find(|opponent| opponent.id == id)
                    .and_then(|opponent| opponent.saving_throw_modifiers.get(ability))
            })
            .copied()
            .map(i16::from)
            .ok_or_else(|| {
                format!("the selected opponent has no configured save modifier for `{ability}`")
            })?,
        CombatTarget::Player => derive_current_character(state, ruleset)?
            .and_then(|derived| derived.saving_throw_modifiers.get(ability).copied())
            .ok_or_else(|| {
                format!("the character has no configured save modifier for `{ability}`")
            })?
            .try_into()
            .map_err(|_| format!("save modifier for `{ability}` exceeds the supported range"))?,
        CombatTarget::Ally(_) => {
            return Err("the ally has no configured saving throw modifiers".to_owned());
        }
    };
    let condition_modifier = active_condition_definitions(conditions, ruleset, target)
        .filter_map(|condition| condition.saving_throw_modifiers.get(ability))
        .try_fold(0_i16, |total, modifier| {
            total.checked_add(i16::from(*modifier)).ok_or_else(|| {
                "condition saving throw modifiers exceed the supported range".to_owned()
            })
        })?;
    let exhaustion_penalty = exhaustion_effects_for_target(state, ruleset, target).d20_test_penalty;
    value
        .checked_add(condition_modifier)
        .and_then(|modifier| modifier.checked_sub(i16::try_from(exhaustion_penalty).ok()?))
        .ok_or_else(|| {
            "condition-adjusted saving throw modifier exceeds the supported range".to_owned()
        })
}

pub(super) fn exhaustion_effects_for_target(
    state: &GameState,
    ruleset: &RulesetCatalog,
    target: CombatTarget,
) -> crate::ExhaustionEffects {
    let Some(rules) = ruleset.exhaustion.as_ref() else {
        return crate::ExhaustionEffects::default();
    };
    let levels = match target {
        CombatTarget::Player => state.character.as_ref().map_or(0, |character| {
            effective_exhaustion_levels(character, ruleset, state.world.as_ref())
        }),
        CombatTarget::Enemy => state
            .combat
            .as_ref()
            .map_or(0, |combat| combat.enemy_exhaustion_levels),
        // Added opponents do not yet persist exhaustion levels. Exhaustion
        // effects against them are rejected by the effect planner.
        CombatTarget::AdditionalOpponent(_) | CombatTarget::Ally(_) => 0,
    };
    rules.effects_at_level(levels)
}

pub(super) fn apply_exhaustion_roll_mode(
    mode: crate::RollMode,
    effects: crate::ExhaustionEffects,
    applies_to_check: bool,
) -> crate::RollMode {
    let disadvantage = effects.attack_and_save_disadvantage
        || (applies_to_check && effects.ability_check_disadvantage);
    match (mode, disadvantage) {
        (crate::RollMode::Advantage, true) => crate::RollMode::Normal,
        (crate::RollMode::Normal | crate::RollMode::Disadvantage, true) => {
            crate::RollMode::Disadvantage
        }
        (mode, false) => mode,
    }
}

pub(super) fn wears_nonproficient_armor(state: &GameState, ruleset: &RulesetCatalog) -> bool {
    let proficiencies = state
        .character
        .as_ref()
        .and_then(|character| character.proficiencies.get(&ProficiencyDomain::Armor));
    state.equipment.equipped_instances().any(|instance_id| {
        state
            .inventory
            .unique_items()
            .get(&instance_id)
            .is_some_and(|instance| {
                ruleset
                    .items
                    .iter()
                    .find(|item| item.id == instance.definition_id)
                    .and_then(|item| item.armor_proficiency.as_ref())
                    .is_some_and(|required| {
                        proficiencies.is_none_or(|known| !known.contains(required))
                    })
            })
    })
}

pub(super) fn armor_impairs_ability(
    state: &GameState,
    ruleset: &RulesetCatalog,
    ability: Ability,
) -> bool {
    matches!(ability, Ability::Strength | Ability::Dexterity)
        && wears_nonproficient_armor(state, ruleset)
}

pub(super) fn equipped_skill_disadvantage(
    state: &GameState,
    ruleset: &RulesetCatalog,
    skill: Option<&ContentId>,
) -> bool {
    let Some(skill) = skill else { return false };
    state.equipment.equipped_instances().any(|instance_id| {
        state
            .inventory
            .unique_items()
            .get(&instance_id)
            .is_some_and(|instance| {
                ruleset
                    .items
                    .iter()
                    .find(|item| item.id == instance.definition_id)
                    .and_then(|item| item.equipped_skill_disadvantage.as_ref())
                    == Some(skill)
            })
    })
}

pub(super) fn player_check_disadvantage(
    state: &GameState,
    ruleset: &RulesetCatalog,
    check: &crate::AbilityCheckDefinition,
    exhaustion: crate::ExhaustionEffects,
) -> bool {
    exhaustion.attack_and_save_disadvantage
        || exhaustion.ability_check_disadvantage
        || condition_check_disadvantage(state, ruleset, check.ability)
        || condition_skill_check_disadvantage(state, ruleset, check.ability, check.skill.as_ref())
        || armor_impairs_ability(state, ruleset, check.ability)
        || equipped_skill_disadvantage(state, ruleset, check.skill.as_ref())
}

pub(super) fn player_condition_active(state: &GameState, condition: &ContentId) -> bool {
    active_timeline_conditions(state).iter().any(|active| {
        active.target == CombatTarget::Player
            && active.rounds_remaining > 0
            && active.condition == *condition
    })
}

pub(super) fn condition_skill_check_disadvantage(
    state: &GameState,
    ruleset: &RulesetCatalog,
    ability: Ability,
    skill: Option<&ContentId>,
) -> bool {
    ruleset
        .condition_skill_check_disadvantages
        .iter()
        .any(|rule| {
            rule.ability == ability
                && skill == Some(&rule.skill)
                && player_condition_active(state, &rule.condition)
        })
}

pub(super) fn condition_check_advantage(
    state: &GameState,
    ruleset: &RulesetCatalog,
    ability: Ability,
) -> bool {
    ruleset
        .condition_ability_check_advantages
        .iter()
        .any(|rule| rule.ability == ability && player_condition_active(state, &rule.condition))
}

/// Combine a check's configured mode with active conditions and other penalties.
/// Multiple sources of either mode count once, and opposite modes cancel.
pub(crate) fn condition_check_mode(
    state: &GameState,
    ruleset: &RulesetCatalog,
    ability: Ability,
    mode: crate::RollMode,
    disadvantage: bool,
) -> crate::RollMode {
    let advantage =
        mode == crate::RollMode::Advantage || condition_check_advantage(state, ruleset, ability);
    let disadvantage = disadvantage
        || mode == crate::RollMode::Disadvantage
        || condition_check_disadvantage(state, ruleset, ability);
    match (advantage, disadvantage) {
        (true, false) => crate::RollMode::Advantage,
        (false, true) => crate::RollMode::Disadvantage,
        _ => crate::RollMode::Normal,
    }
}

pub(crate) fn condition_check_disadvantage(
    state: &GameState,
    ruleset: &RulesetCatalog,
    ability: Ability,
) -> bool {
    ruleset
        .condition_ability_check_disadvantages
        .iter()
        .any(|rule| rule.ability == ability && player_condition_active(state, &rule.condition))
}

pub(super) fn apply_exhaustion_d20_penalty(
    modifier: i16,
    effects: crate::ExhaustionEffects,
) -> Result<i16, String> {
    let penalty = i16::try_from(effects.d20_test_penalty)
        .map_err(|_| "exhaustion d20 penalty exceeds the supported range".to_owned())?;
    modifier
        .checked_sub(penalty)
        .ok_or_else(|| "exhaustion d20 penalty exceeds the supported range".to_owned())
}

pub(super) fn apply_exhaustion_speed(base: u16, effects: crate::ExhaustionEffects) -> u16 {
    let adjusted = if effects.speed_zero {
        0
    } else if effects.speed_halved {
        base / 2
    } else {
        base
    };
    adjusted.saturating_sub(effects.speed_reduction_feet)
}

pub(super) fn ability_name<'a>(
    ruleset: &'a RulesetCatalog,
    ability: &'a crate::ContentId,
) -> &'a str {
    ruleset
        .abilities
        .iter()
        .find(|definition| definition.id == *ability)
        .map_or(ability.as_str(), |definition| definition.title.as_str())
}

pub(super) fn target_saving_throw_state(
    state: &GameState,
    ruleset: &RulesetCatalog,
    target: CombatTarget,
    ability: &crate::ContentId,
) -> Result<(i16, bool), String> {
    target_saving_throw_state_with_conditions(
        state,
        ruleset,
        target,
        ability,
        combat_conditions(state),
    )
}

pub(super) fn spell_saving_throw_state(
    state: &GameState,
    ruleset: &RulesetCatalog,
    target: CombatTarget,
    ability: &crate::ContentId,
    player_cast: bool,
) -> Result<(i16, bool), String> {
    let (modifier, auto_failed) = target_saving_throw_state(state, ruleset, target, ability)?;
    let opposing_target = matches!(
        (player_cast, target),
        (true, CombatTarget::Enemy) | (false, CombatTarget::Player)
    );
    if !opposing_target || saving_throw_ability(ability) != Some(Ability::Dexterity) {
        return Ok((modifier, auto_failed));
    }
    let cover = state
        .combat
        .as_ref()
        .map_or(crate::Cover::None, |combat| duel_cover(combat, target));
    let bonus = cover_bonus(cover, ruleset)?;
    let modifier = modifier
        .checked_add(i16::from(bonus))
        .ok_or_else(|| "cover-adjusted saving throw exceeds the supported range".to_owned())?;
    Ok((modifier, auto_failed))
}

pub(super) fn cover_bonus(cover: crate::Cover, ruleset: &RulesetCatalog) -> Result<u8, String> {
    if matches!(cover, crate::Cover::None | crate::Cover::Full) {
        return Ok(0);
    }
    let bonus = ruleset
        .cover
        .as_ref()
        .filter(|rules| rules.is_valid())
        .and_then(|rules| rules.bonus_for(cover))
        .ok_or_else(|| "the ruleset does not define this degree of cover".to_owned())?;
    Ok(bonus)
}

pub(super) fn target_saving_throw_state_with_conditions(
    state: &GameState,
    ruleset: &RulesetCatalog,
    target: CombatTarget,
    ability: &crate::ContentId,
    conditions: &[CombatCondition],
) -> Result<(i16, bool), String> {
    if active_condition_definitions(conditions, ruleset, target)
        .any(|condition| condition.auto_fail_saves.contains(ability))
    {
        Ok((0, true))
    } else {
        target_saving_throw_modifier(state, ruleset, target, ability, conditions)
            .map(|modifier| (modifier, false))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        ConditionAbilityCheckAdvantage, ConditionAbilityCheckDisadvantage, RollMode, WorldState,
    };

    fn id(value: &str) -> ContentId {
        ContentId::new(value).unwrap()
    }

    #[test]
    fn ability_advantage_follows_the_active_player_and_cancels_disadvantage() {
        let condition = id("test.condition.elixir");
        let penalty = id("test.condition.fatigue");
        let catalog = RulesetCatalog {
            condition_ability_check_advantages: vec![ConditionAbilityCheckAdvantage {
                condition: condition.clone(),
                ability: Ability::Intelligence,
            }],
            condition_ability_check_disadvantages: vec![ConditionAbilityCheckDisadvantage {
                condition: penalty.clone(),
                ability: Ability::Intelligence,
            }],
            ..RulesetCatalog::default()
        };
        let mut world = WorldState::new(id("test.location.start"), true, Vec::new());
        world.timed_conditions.push(CombatCondition {
            appearance_description: None,
            target: CombatTarget::Player,
            condition,
            source_spell: None,
            source_spell_level: None,
            concentration_slot_level: None,
            rounds_remaining: 10,
            ends_on_save: None,
            save_timing: crate::ConditionSaveTiming::EndOfTurn,
            save_dc: None,
            pending_damage: None,
            sustained_cast: None,
        });
        let mut state = GameState::new(id("test.scene.start"));
        state.world = Some(world);
        let mode = |state: &GameState, ability, base, disadvantage| {
            condition_check_mode(state, &catalog, ability, base, disadvantage)
        };
        assert_eq!(
            mode(&state, Ability::Intelligence, RollMode::Normal, false),
            RollMode::Advantage
        );
        assert_eq!(
            mode(&state, Ability::Wisdom, RollMode::Normal, false),
            RollMode::Normal
        );
        assert_eq!(
            mode(&state, Ability::Intelligence, RollMode::Disadvantage, false),
            RollMode::Normal
        );
        let conditions = &mut state.world.as_mut().unwrap().timed_conditions;
        let mut active_penalty = conditions[0].clone();
        active_penalty.condition = penalty;
        conditions.push(active_penalty);
        assert_eq!(
            mode(&state, Ability::Intelligence, RollMode::Advantage, true),
            RollMode::Normal
        );
        state.world.as_mut().unwrap().timed_conditions[0].target = CombatTarget::Enemy;
        assert_eq!(
            mode(&state, Ability::Intelligence, RollMode::Normal, false),
            RollMode::Disadvantage
        );
        state.world.as_mut().unwrap().timed_conditions[1].rounds_remaining = 0;
        assert_eq!(
            mode(&state, Ability::Intelligence, RollMode::Normal, false),
            RollMode::Normal
        );
    }
}
