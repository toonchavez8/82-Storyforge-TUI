//! Resolve spell saves and their typed roll factors.

use super::{
    Ability, Cell, ChaCha8Rng, CombatCondition, CombatTarget, ContentId, DiceRoll, GameState,
    ResolvedSpellSavingThrow, RulesetCatalog, SpellCastSource, SpellDamageApplication,
    SpellDamageParameters, SpellEffect, SpellEffectApplication, SpellEffectResolutionContext,
    SpellSavingThrow, ability_name, active_condition_definitions, active_timeline_conditions,
    apply_spell_effect_application_with_damage_override, armor_impairs_ability,
    auxiliary_spell_effect_rolls, combat_conditions, combat_save_roll_mode_excluding,
    combine_roll_modes, condition_save_roll_factors, consume_saving_throw_penalty,
    effects_apply_condition_tag_filter, exhaustion_effects_for_target, foresight_combat,
    lunar_save_disadvantage, pending_saving_throw_penalty, resolve_spell_damage_from_roll,
    resolve_spell_effect_application_with_damage_override, roll_saving_throw_penalty,
    saving_throw_damage_outcome, spell_save_dc_for_resolution, spell_saving_throw_state,
};

#[expect(
    clippy::too_many_lines,
    reason = "save outcomes, conditional effects, and replay snapshots resolve as one ordered state transition"
)]
pub(super) fn resolve_saving_throw(
    state: &GameState,
    context: &SpellEffectResolutionContext<'_>,
    save: SpellSavingThrow<'_>,
    rng: &mut ChaCha8Rng,
) -> Result<(SpellEffectApplication, Vec<DiceRoll>), String> {
    let SpellSavingThrow {
        ability,
        on_success,
        on_failure,
        half_damage_on_success,
        shared_damage_rolls,
        shared_damage_bonus_dice,
    } = save;
    let ResolvedSpellSavingThrow {
        roll: saving_throw_roll,
        dc,
        auto_failed,
        automatically_succeeded,
        roll_mode,
        penalty_condition,
        penalty_roll,
        success,
        damage_outcome,
    } = resolve_spell_saving_throw_roll(
        state,
        context,
        ability,
        on_failure,
        half_damage_on_success,
        rng,
    )?;
    let branch = if success { on_success } else { on_failure };
    let save_damage = SpellDamageApplication {
        half_damage: damage_outcome == crate::SaveDamageOutcome::Half,
        damage_multiplier_override: (damage_outcome == crate::SaveDamageOutcome::Prevented)
            .then_some(0),
    };
    let mut applications = Vec::with_capacity(branch.len());
    let mut rolls = penalty_roll
        .as_deref()
        .cloned()
        .into_iter()
        .collect::<Vec<_>>();
    rolls.extend(saving_throw_roll.iter().cloned());
    let mut projected_state = state.clone();
    if let Some((condition, _)) = &penalty_condition {
        consume_saving_throw_penalty(&mut projected_state, context.target, condition);
    }
    let mut damage_index = 0;
    for effect in branch {
        let effect_damage = save_damage.for_effect(effect);
        let (shared_damage_roll, damage_bonus) = if matches!(effect, SpellEffect::Damage { .. }) {
            let roll = shared_damage_rolls
                .map(|rolls| {
                    rolls
                        .get(damage_index)
                        .ok_or_else(|| "area save is missing a shared damage roll".to_owned())
                })
                .transpose()?;
            let bonus = (damage_index == 0)
                .then_some(shared_damage_bonus_dice)
                .flatten();
            damage_index += 1;
            (roll, bonus)
        } else {
            (None, None)
        };
        let (application, effect_roll) = match effect {
            SpellEffect::ApplyConditionOnSaveFailureBy {
                minimum_failure_by,
                effect,
            } if !success => {
                let total = saving_throw_roll
                    .as_ref()
                    .ok_or_else(|| "failed saving throw is missing its roll".to_owned())?
                    .total;
                let margin = save_failure_margin(total, dc);
                let SpellEffect::ApplyCondition { condition, .. } = effect.as_ref() else {
                    return Err("save-margin effects must wrap a condition effect".to_owned());
                };
                if margin < i16::from(*minimum_failure_by) {
                    (
                        SpellEffectApplication::ConditionSkippedBySaveMargin {
                            target: context.target,
                            condition: condition.clone(),
                            failure_by: margin,
                            minimum_failure_by: *minimum_failure_by,
                        },
                        None,
                    )
                } else {
                    resolve_saving_throw_effect(
                        &projected_state,
                        context,
                        effect,
                        effect_damage,
                        shared_damage_roll,
                        damage_bonus,
                        rng,
                    )?
                }
            }
            SpellEffect::ApplyConditionOnSaveFailureBy { .. } => {
                return Err("save-margin effects require a failed saving throw".to_owned());
            }
            _ => resolve_saving_throw_effect(
                &projected_state,
                context,
                effect,
                effect_damage,
                shared_damage_roll,
                damage_bonus,
                rng,
            )?,
        };
        if let Some(roll) = effect_roll {
            rolls.push(roll);
        }
        rolls.extend(auxiliary_spell_effect_rolls(&application));
        let apply_effect = if let SpellEffect::ApplyConditionOnSaveFailureBy {
            minimum_failure_by,
            effect: inner_effect,
        } = effect
        {
            let total = saving_throw_roll
                .as_ref()
                .ok_or_else(|| "save-margin effect is missing its saving throw roll".to_owned())?
                .total;
            let margin = save_failure_margin(total, dc);
            if margin < i16::from(*minimum_failure_by) {
                if !matches!(
                    &application,
                    SpellEffectApplication::ConditionSkippedBySaveMargin {
                        target,
                        condition: actual_condition,
                        failure_by,
                        minimum_failure_by: actual_minimum,
                        ..
                    } if *target == context.target
                        && actual_condition == match inner_effect.as_ref() {
                            SpellEffect::ApplyCondition { condition, .. } => condition,
                            _ => unreachable!("save-margin wrapper was validated above"),
                        }
                        && *failure_by == margin
                        && actual_minimum == minimum_failure_by
                ) {
                    return Err(
                        "save-margin condition snapshot does not match its failed save".to_owned(),
                    );
                }
                applications.push(application);
                continue;
            }
            if matches!(
                application,
                SpellEffectApplication::ConditionSkippedBySaveMargin { .. }
            ) {
                return Err(
                    "save-margin condition was skipped despite meeting its threshold".to_owned(),
                );
            }
            inner_effect.as_ref()
        } else {
            effect
        };
        apply_spell_effect_application_with_damage_override(
            &mut projected_state,
            context.ruleset_catalog,
            context.target,
            apply_effect,
            &application,
            effect_damage,
            SpellCastSource {
                spell: &context.resolution.spell,
                caster: context.caster,
                level: context.resolution.effective_spell_level(),
                slot_level: context.resolution.slot_level,
                resistant_level: context.resolution.resistant_spell_level(),
                save_dc_override: context.save_dc_override,
                spell_attack_bonus_override: context.spell_attack_bonus_override,
                casting_ability_modifier_override: context.casting_ability_modifier_override,
                automatic_success_target: context.automatic_success_target,
                use_player_casting_features: context.use_player_casting_features,
                foresight_roll_used: false,
            },
        )?;
        applications.push(application);
    }
    let application = if automatically_succeeded {
        SpellEffectApplication::SavingThrowAutomaticallySucceeded {
            dc,
            effects: applications,
        }
    } else {
        SpellEffectApplication::SavingThrow {
            roll: saving_throw_roll
                .ok_or_else(|| "rolled saving throw is missing its roll".to_owned())?,
            dc,
            auto_failed,
            roll_mode,
            penalty_condition: penalty_condition
                .as_ref()
                .map(|(condition, _)| condition.clone()),
            penalty_roll,
            success,
            effects: applications,
        }
    };
    Ok((application, rolls))
}

pub(super) fn save_failure_margin(total: i16, dc: u8) -> i16 {
    (i16::from(dc) - total).max(0)
}

pub(super) fn resolve_spell_saving_throw_roll(
    state: &GameState,
    context: &SpellEffectResolutionContext<'_>,
    ability: &crate::ContentId,
    on_failure: &[SpellEffect],
    half_damage_on_success: bool,
    rng: &mut ChaCha8Rng,
) -> Result<ResolvedSpellSavingThrow, String> {
    if context.automatic_success_target == Some(context.target) {
        let Some(override_dc) = context.save_dc_override else {
            return Err(
                "automatic saving throw success requires an explicit caster save DC".to_owned(),
            );
        };
        let dc = spell_save_dc_for_resolution(state, context.ruleset_catalog, Some(override_dc))?;
        return Ok(ResolvedSpellSavingThrow {
            roll: None,
            dc,
            auto_failed: false,
            automatically_succeeded: true,
            roll_mode: crate::RollMode::Normal,
            penalty_condition: None,
            penalty_roll: None,
            success: true,
            damage_outcome: saving_throw_damage_outcome(
                state,
                context.ruleset_catalog,
                context.target,
                ability,
                true,
                half_damage_on_success,
            ),
        });
    }
    let (base_modifier, auto_failed) = spell_saving_throw_state(
        state,
        context.ruleset_catalog,
        context.target,
        ability,
        context.use_player_casting_features,
    )?;
    let penalty_condition = pending_saving_throw_penalty(
        combat_conditions(state),
        context.ruleset_catalog,
        context.target,
    );
    let dc =
        spell_save_dc_for_resolution(state, context.ruleset_catalog, context.save_dc_override)?;
    let spell_name = context
        .ruleset_catalog
        .spells
        .iter()
        .find(|spell| spell.id == context.resolution.spell)
        .map_or(context.resolution.spell.as_str(), |spell| {
            spell.title.as_str()
        });
    let penalty_roll = penalty_condition
        .as_ref()
        .map(|(_, sides)| {
            roll_saving_throw_penalty(rng, &format!("{spell_name}: saving throw penalty"), *sides)
                .map(Box::new)
        })
        .transpose()?;
    let penalty_total = penalty_roll.as_ref().map_or(0, |roll| roll.total);
    let modifier = base_modifier
        .checked_sub(penalty_total)
        .ok_or_else(|| "saving throw penalty exceeds the supported modifier".to_owned())?;
    let label = format!(
        "{spell_name}: {} save",
        ability_name(context.ruleset_catalog, ability)
    );
    let roll_mode = spell_saving_throw_roll_mode(state, context, ability, on_failure);
    let foresight = if context.use_player_casting_features && context.target != CombatTarget::Player
    {
        context.foresight_roll.and_then(Cell::take)
    } else {
        None
    };
    let (roll, _) = foresight_combat::roll(rng, &label, modifier, roll_mode, foresight)
        .ok_or_else(|| "the saving throw dice could not be rolled".to_owned())?;
    let roll_mode = roll.request.mode;
    let success = !auto_failed && roll.total >= i16::from(dc);
    let damage_outcome = saving_throw_damage_outcome(
        state,
        context.ruleset_catalog,
        context.target,
        ability,
        success,
        half_damage_on_success,
    );
    Ok(ResolvedSpellSavingThrow {
        roll: Some(roll),
        dc,
        auto_failed,
        automatically_succeeded: false,
        roll_mode,
        penalty_condition,
        penalty_roll,
        success,
        damage_outcome,
    })
}

pub(super) fn resolve_saving_throw_effect(
    state: &GameState,
    context: &SpellEffectResolutionContext<'_>,
    effect: &SpellEffect,
    damage_application: SpellDamageApplication,
    shared_damage_roll: Option<&DiceRoll>,
    shared_damage_bonus_dice: Option<&[crate::DiceGroup]>,
    rng: &mut ChaCha8Rng,
) -> Result<(SpellEffectApplication, Option<DiceRoll>), String> {
    if let (
        Some(shared_roll),
        SpellEffect::Damage {
            dice,
            damage_type,
            double_damage_to_magic_resistance,
        },
    ) = (shared_damage_roll, effect)
    {
        let parameters = SpellDamageParameters {
            dice,
            bonus_dice: shared_damage_bonus_dice.unwrap_or_default().to_vec(),
            damage_type,
            double_damage_to_magic_resistance: *double_damage_to_magic_resistance,
            modifier: 0,
            half_damage: damage_application.half_damage,
            damage_multiplier_override: damage_application.damage_multiplier_override,
        };
        return Ok((
            resolve_spell_damage_from_roll(state, context, &parameters, shared_roll, rng)?,
            None,
        ));
    }

    resolve_spell_effect_application_with_damage_override(
        state,
        context,
        effect,
        damage_application,
        rng,
    )
}

pub(super) fn saving_throw_halves_effect(effect: &SpellEffect, half_damage: bool) -> bool {
    half_damage
        && matches!(
            effect,
            SpellEffect::Damage { .. }
                | SpellEffect::CastingAbilityDamage { .. }
                | SpellEffect::ApplyCondition {
                    damage_at_target_turn_end: Some(_),
                    ..
                }
        )
}

pub(super) fn spell_saving_throw_roll_mode(
    state: &GameState,
    context: &SpellEffectResolutionContext<'_>,
    ability: &ContentId,
    failure_effects: &[SpellEffect],
) -> crate::RollMode {
    let mut factors = saving_throw_roll_factors(
        state,
        context.ruleset_catalog,
        context.target,
        ability,
        context.heightened_target,
        context.heightened_save_pending,
        failure_effects,
    );
    factors.advantage |= spell_tag_save_advantage(
        state,
        context.ruleset_catalog,
        context.target,
        Some(&context.resolution.spell),
    );
    factors.advantage |= spell_save_advantage_if_target_fighting_caster(
        state,
        context.ruleset_catalog,
        &context.resolution.spell,
        context.target,
    );
    factors.mode(spell_save_disadvantage_for_target(
        state,
        context.ruleset_catalog,
        &context.resolution.spell,
        context.target,
    ))
}

#[cfg(test)]
pub(super) fn saving_throw_roll_mode(
    state: &GameState,
    ruleset_catalog: &RulesetCatalog,
    target: CombatTarget,
    ability: &crate::ContentId,
    heightened_target: CombatTarget,
    heightened_save_pending: &Cell<bool>,
    failure_effects: &[SpellEffect],
) -> crate::RollMode {
    saving_throw_roll_factors(
        state,
        ruleset_catalog,
        target,
        ability,
        heightened_target,
        heightened_save_pending,
        failure_effects,
    )
    .mode(false)
}

pub(super) fn spell_tag_save_advantage(
    state: &GameState,
    catalog: &RulesetCatalog,
    target: CombatTarget,
    source_spell: Option<&ContentId>,
) -> bool {
    if target != CombatTarget::Player {
        return false;
    }
    let Some(spell) =
        source_spell.and_then(|id| catalog.spells.iter().find(|spell| &spell.id == id))
    else {
        return false;
    };
    state.character.as_ref().is_some_and(|character| {
        catalog.features.iter().filter(|feature| character.features.contains(&feature.id)).any(|feature| {
            feature.effects.iter().any(|effect| matches!(
                effect,
                crate::AtomicEffect::GrantSaveAdvantageAgainstSpellTag(tag) if spell.tags.contains(tag)
            ))
        })
    })
}

pub(super) fn condition_spell_save_mode(
    state: &GameState,
    conditions: &[CombatCondition],
    catalog: &RulesetCatalog,
    active: &CombatCondition,
    ability: &ContentId,
    exclude_active: bool,
) -> crate::RollMode {
    let mode = combat_save_roll_mode_excluding(
        state,
        conditions,
        catalog,
        active.target,
        ability,
        exclude_active.then_some(&active.condition),
    );
    if spell_tag_save_advantage(state, catalog, active.target, active.source_spell.as_ref()) {
        combine_roll_modes(mode, crate::RollMode::Advantage)
    } else {
        mode
    }
}

pub(super) fn spell_save_disadvantage_for_target(
    state: &GameState,
    catalog: &RulesetCatalog,
    spell: &ContentId,
    target: CombatTarget,
) -> bool {
    let kind = match target {
        CombatTarget::Player => Some(crate::DuelCreatureKind::Living),
        CombatTarget::Enemy => state
            .combat
            .as_ref()
            .and_then(|combat| combat.setup.opponent)
            .map(|opponent| opponent.kind),
        CombatTarget::AdditionalOpponent(id) => state.combat.as_ref().and_then(|combat| {
            combat
                .setup
                .additional_opponents
                .iter()
                .find(|opponent| opponent.id == id)
                .map(|opponent| opponent.targeting.kind)
        }),
        CombatTarget::Ally(_) => None,
    };
    catalog
        .spells
        .iter()
        .find(|definition| &definition.id == spell)
        .is_some_and(|definition| {
            kind.is_some_and(|kind| {
                definition.casting.save_disadvantage_for == Some(kind)
                    || definition
                        .casting
                        .save_disadvantage_for_kinds
                        .contains(&kind)
            })
        })
}

pub(super) fn spell_save_advantage_if_target_fighting_caster(
    state: &GameState,
    catalog: &RulesetCatalog,
    spell: &ContentId,
    target: CombatTarget,
) -> bool {
    if !matches!(
        target,
        CombatTarget::Enemy | CombatTarget::AdditionalOpponent(_)
    ) || state.combat.is_none()
    {
        return false;
    }
    catalog
        .spells
        .iter()
        .find(|definition| &definition.id == spell)
        .is_some_and(|definition| definition.casting.save_advantage_if_target_fighting_caster)
}

pub(super) struct SavingThrowRollFactors {
    pub(super) advantage: bool,
    pub(super) disadvantage: bool,
}

impl SavingThrowRollFactors {
    pub(super) fn mode(self, spell_disadvantage: bool) -> crate::RollMode {
        match (self.advantage, self.disadvantage || spell_disadvantage) {
            (true, false) => crate::RollMode::Advantage,
            (false, true) => crate::RollMode::Disadvantage,
            (true, true) | (false, false) => crate::RollMode::Normal,
        }
    }
}

pub(super) fn saving_throw_roll_factors(
    state: &GameState,
    ruleset_catalog: &RulesetCatalog,
    target: CombatTarget,
    ability: &crate::ContentId,
    heightened_target: CombatTarget,
    heightened_save_pending: &Cell<bool>,
    failure_effects: &[SpellEffect],
) -> SavingThrowRollFactors {
    let feature_advantage = target == CombatTarget::Player
        && state.character.as_ref().is_some_and(|character| {
            character.features.iter().any(|feature_id| {
                ruleset_catalog
                    .features
                    .iter()
                    .find(|feature| &feature.id == feature_id)
                    .is_some_and(|feature| {
                        feature.effects.iter().any(|effect| {
                            matches!(
                                effect,
                                crate::AtomicEffect::GrantSaveAdvantageAgainst(tag)
                                    if effects_apply_condition_tag(failure_effects, *tag, ruleset_catalog)
                            ) || matches!(
                                effect,
                                crate::AtomicEffect::GrantSaveAdvantageAgainstExcept {
                                    condition_tag,
                                    excluded_tag,
                                } if effects_apply_condition_tag_except(
                                    failure_effects,
                                    *condition_tag,
                                    *excluded_tag,
                                    ruleset_catalog,
                                )
                            ) || matches!(
                                effect,
                                crate::AtomicEffect::GrantMagicSavingThrowAdvantage { abilities }
                                    if saving_throw_ability(ability)
                                        .is_some_and(|ability| abilities.contains(&ability))
                            )
                        })
                    })
            })
        });
    let conditions = active_timeline_conditions(state);
    let condition_advantage = active_condition_definitions(conditions, ruleset_catalog, target)
        .any(|condition| {
            condition
                .saving_throw_advantage_against
                .iter()
                .any(|tag| effects_apply_condition_tag(failure_effects, *tag, ruleset_catalog))
                || ruleset_catalog
                    .condition_saving_throw_advantage_excepts
                    .iter()
                    .any(|rule| {
                        rule.condition == condition.id
                            && effects_apply_condition_tag_except(
                                failure_effects,
                                rule.condition_tag,
                                rule.excluded_tag,
                                ruleset_catalog,
                            )
                    })
        });
    let (save_advantage, save_disadvantage) =
        condition_save_roll_factors(conditions, ruleset_catalog, target, ability);
    let advantage = feature_advantage || condition_advantage || save_advantage;
    let heightened = target == heightened_target && heightened_save_pending.replace(false);
    let disadvantage = heightened
        || lunar_save_disadvantage(state, ruleset_catalog, target, ability)
        || (target == CombatTarget::Player
            && saving_throw_ability(ability)
                .is_some_and(|ability| armor_impairs_ability(state, ruleset_catalog, ability)))
        || exhaustion_effects_for_target(state, ruleset_catalog, target)
            .attack_and_save_disadvantage
        || save_disadvantage;
    SavingThrowRollFactors {
        advantage,
        disadvantage,
    }
}

pub(crate) fn saving_throw_ability(id: &crate::ContentId) -> Option<Ability> {
    match id.as_str() {
        "core.ability.strength" => Some(Ability::Strength),
        "core.ability.dexterity" => Some(Ability::Dexterity),
        "core.ability.constitution" => Some(Ability::Constitution),
        "core.ability.intelligence" => Some(Ability::Intelligence),
        "core.ability.wisdom" => Some(Ability::Wisdom),
        "core.ability.charisma" => Some(Ability::Charisma),
        _ => None,
    }
}

pub(super) fn effects_apply_condition_tag(
    effects: &[SpellEffect],
    tag: crate::ConditionTag,
    ruleset_catalog: &RulesetCatalog,
) -> bool {
    effects_apply_condition_tag_filter(effects, tag, None, ruleset_catalog)
}

pub(super) fn effects_apply_condition_tag_except(
    effects: &[SpellEffect],
    condition_tag: crate::ConditionTag,
    excluded_tag: crate::ConditionTag,
    ruleset_catalog: &RulesetCatalog,
) -> bool {
    effects_apply_condition_tag_filter(effects, condition_tag, Some(excluded_tag), ruleset_catalog)
}
