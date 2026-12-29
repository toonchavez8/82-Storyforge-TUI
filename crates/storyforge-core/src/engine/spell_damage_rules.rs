//! Calculate spell damage, typed defenses, and recorded effect rolls.

use super::{
    ChaCha8Rng, CombatCondition, CombatTarget, DiceRoll, GameState, RulesetCatalog,
    SpellDamageParameters, SpellEffectApplication, SpellEffectResolutionContext,
    damage_after_typed_adjustments, healing_ability_modifier, roll_concentration_save,
    roll_spell_effect, target_hit_points, validate_target_hp_threshold,
};

pub(super) fn auxiliary_spell_effect_rolls(application: &SpellEffectApplication) -> Vec<DiceRoll> {
    match application {
        SpellEffectApplication::HostileSpellInterruption {
            check_roll,
            condition_application,
            ..
        } => check_roll
            .iter()
            .map(|roll| roll.as_ref().clone())
            .chain(
                condition_application
                    .iter()
                    .flat_map(|application| auxiliary_spell_effect_rolls(application)),
            )
            .collect(),
        SpellEffectApplication::DispelResolved {
            selection_roll,
            check,
            ..
        } => selection_roll.iter().chain(check.iter()).cloned().collect(),
        SpellEffectApplication::AllSpellsDispelled { attempts } => attempts
            .iter()
            .flat_map(auxiliary_spell_effect_rolls)
            .collect(),
        SpellEffectApplication::HeldObjectKnockbackResolved {
            caster_check,
            holder_check,
            ..
        } => vec![caster_check.clone(), holder_check.clone()],
        SpellEffectApplication::ContestedKnockbackResolved {
            caster_check,
            target_check,
            ..
        } => vec![caster_check.clone(), target_check.clone()],
        SpellEffectApplication::Damage {
            concentration_save: Some(save),
            ..
        } => vec![save.roll.clone()],
        _ => Vec::new(),
    }
}

pub(super) fn dispel_check_roll(application: &SpellEffectApplication) -> Option<&DiceRoll> {
    match application {
        SpellEffectApplication::DispelResolved { check, .. } => check.as_ref(),
        SpellEffectApplication::AllSpellsDispelled { attempts } => {
            attempts.iter().find_map(dispel_check_roll)
        }
        _ => None,
    }
}

pub(super) fn resolve_spell_damage(
    state: &GameState,
    context: &SpellEffectResolutionContext<'_>,
    parameters: &SpellDamageParameters<'_>,
    rng: &mut ChaCha8Rng,
) -> Result<(SpellEffectApplication, Option<DiceRoll>), String> {
    let mut dice = parameters.dice.to_vec();
    dice.extend(parameters.bonus_dice.iter().copied());
    let roll = roll_spell_effect(context, "damage", &dice, parameters.modifier, rng)?;
    let application = resolve_spell_damage_from_roll(state, context, parameters, &roll, rng)?;
    Ok((application, Some(roll)))
}

pub(super) fn resolve_spell_damage_from_roll(
    state: &GameState,
    context: &SpellEffectResolutionContext<'_>,
    parameters: &SpellDamageParameters<'_>,
    roll: &DiceRoll,
    rng: &mut ChaCha8Rng,
) -> Result<SpellEffectApplication, String> {
    let (previous_hit_points, _) =
        target_hit_points(state, context.ruleset_catalog, context.target)?;
    let defenses = spell_damage_adjustments(
        state,
        context.ruleset_catalog,
        context.target,
        parameters.damage_type,
        parameters.double_damage_to_magic_resistance,
    );
    let spell_immune = condition_grants_spell_damage_immunity(
        state,
        context.ruleset_catalog,
        context.target,
        &context.resolution.spell,
        parameters.damage_type,
    );
    let damage_immune = defenses.immune || spell_immune;
    let damage_multiplier = if damage_immune {
        0
    } else {
        parameters
            .damage_multiplier_override
            .unwrap_or(defenses.multiplier)
    };
    let damage = damage_after_typed_adjustments(
        i32::from(roll.total),
        damage_multiplier,
        parameters.half_damage,
        defenses.resisted,
        damage_immune,
    );
    let current_hit_points = previous_hit_points.saturating_sub(damage).max(0);
    let concentration_save = roll_concentration_save(
        state,
        context.ruleset_catalog,
        context.target,
        damage,
        current_hit_points,
        rng,
    )?;
    Ok(SpellEffectApplication::Damage {
        target: context.target,
        damage_type: parameters.damage_type.clone(),
        roll: roll.clone(),
        bonus_dice: parameters.bonus_dice.clone(),
        damage_multiplier,
        half_damage: parameters.half_damage,
        damage_resisted: defenses.resisted,
        damage_vulnerable: defenses.vulnerable,
        damage_immune,
        previous_hit_points,
        current_hit_points,
        concentration_save,
    })
}

/// Matches the shared SRD damage types across ruleset namespaces.
///
/// Packs namespace their identifiers, but the standard damage names still
/// describe the same physical or magical type. This keeps core actions such
/// as unarmed strikes compatible with pack-authored defenses.
pub(super) fn damage_types_match(left: &crate::ContentId, right: &crate::ContentId) -> bool {
    if left == right {
        return true;
    }

    match (
        standard_damage_type_name(left),
        standard_damage_type_name(right),
    ) {
        (Some(left), Some(right)) => left == right,
        _ => false,
    }
}

pub(super) fn standard_damage_type_name(damage_type: &crate::ContentId) -> Option<&str> {
    let mut parts = damage_type.as_str().rsplit('.');
    let name = parts.next()?;
    if parts.next()? != "damage" {
        return None;
    }

    matches!(
        name,
        "acid"
            | "bludgeoning"
            | "cold"
            | "fire"
            | "force"
            | "lightning"
            | "necrotic"
            | "piercing"
            | "poison"
            | "psychic"
            | "radiant"
            | "slashing"
            | "thunder"
    )
    .then_some(name)
}

pub(super) fn spell_damage_adjustments(
    state: &GameState,
    ruleset_catalog: &RulesetCatalog,
    target: CombatTarget,
    damage_type: &crate::ContentId,
    double_damage_to_magic_resistance: bool,
) -> TypedDamageAdjustment {
    typed_damage_adjustments(
        state,
        ruleset_catalog,
        target,
        damage_type,
        true,
        double_damage_to_magic_resistance,
    )
}

pub(super) fn typed_damage_adjustments(
    state: &GameState,
    ruleset_catalog: &RulesetCatalog,
    target: CombatTarget,
    damage_type: &crate::ContentId,
    magical: bool,
    double_damage_to_magic_resistance: bool,
) -> TypedDamageAdjustment {
    let immune = target_is_immune_to_damage_type(state, ruleset_catalog, target, damage_type);
    if immune {
        return TypedDamageAdjustment {
            multiplier: 0,
            resisted: false,
            vulnerable: false,
            immune: true,
        };
    }

    let resisted = match target {
        CombatTarget::Player => {
            player_resists_damage_type(state, ruleset_catalog, damage_type, magical)
        }
        CombatTarget::Enemy => {
            state.combat.as_ref().is_some_and(|combat| {
                combat
                    .setup
                    .enemy_damage_resistances
                    .iter()
                    .any(|resistance| damage_types_match(resistance, damage_type))
            }) || condition_resists_damage_type(
                state,
                ruleset_catalog,
                CombatTarget::Enemy,
                damage_type,
                magical,
            )
        }
        CombatTarget::AdditionalOpponent(_) => {
            condition_resists_damage_type(state, ruleset_catalog, target, damage_type, magical)
        }
        // Ally condition and damage-defense profiles are not authored yet.
        CombatTarget::Ally(_) => false,
    };
    let configured_vulnerability = match target {
        CombatTarget::Player => {
            player_is_vulnerable_to_damage_type(state, ruleset_catalog, damage_type)
        }
        CombatTarget::Enemy => {
            state.combat.as_ref().is_some_and(|combat| {
                combat
                    .setup
                    .enemy_damage_vulnerabilities
                    .iter()
                    .any(|vulnerability| damage_types_match(vulnerability, damage_type))
            }) || condition_vulnerable_to_damage_type(
                state,
                ruleset_catalog,
                CombatTarget::Enemy,
                damage_type,
            )
        }
        CombatTarget::AdditionalOpponent(_) => {
            condition_vulnerable_to_damage_type(state, ruleset_catalog, target, damage_type)
        }
        CombatTarget::Ally(_) => false,
    };
    let magical_vulnerability = double_damage_to_magic_resistance
        && target == CombatTarget::Enemy
        && state.combat.as_ref().is_some_and(|combat| {
            combat
                .setup
                .opponent
                .is_some_and(|opponent| opponent.magical_resistance)
        });

    let vulnerable = configured_vulnerability || magical_vulnerability;
    TypedDamageAdjustment {
        multiplier: if vulnerable { 2 } else { 1 },
        resisted,
        vulnerable,
        immune: false,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct TypedDamageAdjustment {
    pub(super) multiplier: u8,
    pub(super) resisted: bool,
    pub(super) vulnerable: bool,
    pub(super) immune: bool,
}

pub(super) fn target_is_immune_to_damage_type(
    state: &GameState,
    ruleset_catalog: &RulesetCatalog,
    target: CombatTarget,
    damage_type: &crate::ContentId,
) -> bool {
    match target {
        CombatTarget::Player => {
            player_is_immune_to_damage_type(state, ruleset_catalog, damage_type)
                || condition_grants_damage_immunity(
                    state,
                    ruleset_catalog,
                    CombatTarget::Player,
                    damage_type,
                )
        }
        CombatTarget::Enemy => {
            state.combat.as_ref().is_some_and(|combat| {
                combat
                    .setup
                    .enemy_damage_immunities
                    .iter()
                    .any(|immunity| damage_types_match(immunity, damage_type))
            }) || condition_grants_damage_immunity(
                state,
                ruleset_catalog,
                CombatTarget::Enemy,
                damage_type,
            )
        }
        CombatTarget::AdditionalOpponent(_) => {
            condition_grants_damage_immunity(state, ruleset_catalog, target, damage_type)
        }
        CombatTarget::Ally(_) => false,
    }
}

pub(super) fn player_is_immune_to_damage_type(
    state: &GameState,
    ruleset_catalog: &RulesetCatalog,
    damage_type: &crate::ContentId,
) -> bool {
    state.character.as_ref().is_some_and(|character| {
        ruleset_catalog
            .features
            .iter()
            .filter(|feature| character.features.contains(&feature.id))
            .flat_map(|feature| &feature.effects)
            .any(|effect| {
                matches!(
                    effect,
                    crate::AtomicEffect::ImmuneToDamageType {
                        damage_type: immunity,
                    } if damage_types_match(immunity, damage_type)
                )
            })
    })
}

pub(super) fn condition_grants_damage_immunity(
    state: &GameState,
    ruleset_catalog: &RulesetCatalog,
    target: CombatTarget,
    damage_type: &crate::ContentId,
) -> bool {
    active_timeline_conditions(state).iter().any(|active| {
        active.target == target
            && active.rounds_remaining > 0
            && ruleset_catalog
                .condition_damage_immunities
                .iter()
                .any(|immunity| {
                    immunity.spell.is_none()
                        && immunity.condition == active.condition
                        && damage_types_match(&immunity.damage_type, damage_type)
                })
    })
}

pub(super) fn condition_grants_spell_damage_immunity(
    state: &GameState,
    ruleset_catalog: &RulesetCatalog,
    target: CombatTarget,
    spell: &crate::ContentId,
    damage_type: &crate::ContentId,
) -> bool {
    active_timeline_conditions(state).iter().any(|active| {
        active.target == target
            && active.rounds_remaining > 0
            && ruleset_catalog
                .condition_damage_immunities
                .iter()
                .any(|immunity| {
                    immunity.condition == active.condition
                        && immunity.spell.as_ref() == Some(spell)
                        && damage_types_match(&immunity.damage_type, damage_type)
                })
    })
}

pub(super) fn active_timeline_conditions(state: &GameState) -> &[CombatCondition] {
    state.combat.as_ref().map_or_else(
        || {
            state
                .world
                .as_ref()
                .map_or(&[][..], |world| world.timed_conditions.as_slice())
        },
        |combat| combat.conditions.as_slice(),
    )
}

pub(super) fn player_resists_damage_type(
    state: &GameState,
    ruleset_catalog: &RulesetCatalog,
    damage_type: &crate::ContentId,
    magical: bool,
) -> bool {
    let feature_resistance = state.character.as_ref().is_some_and(|character| {
        ruleset_catalog
            .features
            .iter()
            .filter(|feature| character.features.contains(&feature.id))
            .flat_map(|feature| &feature.effects)
            .any(|effect| {
                matches!(
                    effect,
                    crate::AtomicEffect::ResistDamageType {
                        damage_type: resistance,
                    } if damage_types_match(resistance, damage_type)
                )
            })
    });
    feature_resistance
        || condition_resists_damage_type(
            state,
            ruleset_catalog,
            CombatTarget::Player,
            damage_type,
            magical,
        )
}

pub(super) fn player_is_vulnerable_to_damage_type(
    state: &GameState,
    ruleset_catalog: &RulesetCatalog,
    damage_type: &crate::ContentId,
) -> bool {
    let feature_vulnerability = state.character.as_ref().is_some_and(|character| {
        ruleset_catalog
            .features
            .iter()
            .filter(|feature| character.features.contains(&feature.id))
            .flat_map(|feature| &feature.effects)
            .any(|effect| {
                matches!(
                    effect,
                    crate::AtomicEffect::VulnerableToDamageType {
                        damage_type: vulnerability,
                    } if damage_types_match(vulnerability, damage_type)
                )
            })
    });
    feature_vulnerability
        || condition_vulnerable_to_damage_type(
            state,
            ruleset_catalog,
            CombatTarget::Player,
            damage_type,
        )
}

pub(super) fn condition_resists_damage_type(
    state: &GameState,
    ruleset_catalog: &RulesetCatalog,
    target: CombatTarget,
    damage_type: &crate::ContentId,
    magical: bool,
) -> bool {
    active_timeline_conditions(state).iter().any(|active| {
        active.target == target
            && active.rounds_remaining > 0
            && ruleset_catalog
                .condition_damage_resistances
                .iter()
                .any(|resistance| {
                    resistance.condition == active.condition
                        && damage_types_match(&resistance.damage_type, damage_type)
                        && !(resistance.nonmagical_only && magical)
                })
    })
}

pub(super) fn condition_vulnerable_to_damage_type(
    state: &GameState,
    ruleset_catalog: &RulesetCatalog,
    target: CombatTarget,
    damage_type: &crate::ContentId,
) -> bool {
    active_timeline_conditions(state).iter().any(|active| {
        active.target == target
            && active.rounds_remaining > 0
            && ruleset_catalog
                .condition_damage_vulnerabilities
                .iter()
                .any(|vulnerability| {
                    vulnerability.condition == active.condition
                        && damage_types_match(&vulnerability.damage_type, damage_type)
                })
    })
}

pub(super) fn resolve_spell_healing(
    state: &GameState,
    context: &SpellEffectResolutionContext<'_>,
    dice: &[crate::DiceGroup],
    modifier: i16,
    rng: &mut ChaCha8Rng,
) -> Result<(SpellEffectApplication, Option<DiceRoll>), String> {
    let roll = roll_spell_effect(context, "healing", dice, modifier, rng)?;
    let (previous_hit_points, maximum_hit_points) =
        target_hit_points(state, context.ruleset_catalog, context.target)?;
    let current_hit_points = previous_hit_points
        .saturating_add(i32::from(roll.total.max(0)))
        .min(maximum_hit_points);
    Ok((
        SpellEffectApplication::Healing {
            target: context.target,
            roll: roll.clone(),
            previous_hit_points,
            current_hit_points,
        },
        Some(roll),
    ))
}

pub(super) fn resolve_casting_ability_healing(
    state: &GameState,
    context: &SpellEffectResolutionContext<'_>,
    dice: &[crate::DiceGroup],
    modifier_multiplier: u8,
    target_hp_at_most_percent: Option<u8>,
    rng: &mut ChaCha8Rng,
) -> Result<(SpellEffectApplication, Option<DiceRoll>), String> {
    let (current, maximum) = target_hit_points(state, context.ruleset_catalog, context.target)?;
    validate_target_hp_threshold(current, maximum, target_hp_at_most_percent)?;
    let modifier = healing_ability_modifier(state, context.ruleset_catalog)?
        .checked_mul(i16::from(modifier_multiplier))
        .ok_or_else(|| "spell healing modifier exceeds the supported range".to_owned())?;
    let feature_bonus = spell_healing_feature_bonus(
        state,
        context.ruleset_catalog,
        context.resolution.effective_spell_level(),
    )?;
    let modifier = modifier
        .checked_add(feature_bonus)
        .ok_or_else(|| "spell healing modifier exceeds the supported range".to_owned())?;
    resolve_spell_healing(state, context, dice, modifier, rng)
}

pub(super) fn spell_damage_feature_dice(
    state: &GameState,
    ruleset_catalog: &RulesetCatalog,
) -> Vec<crate::DiceGroup> {
    let Some(character) = state.character.as_ref() else {
        return Vec::new();
    };
    ruleset_catalog
        .features
        .iter()
        .filter(|feature| character.features.contains(&feature.id))
        .flat_map(|feature| &feature.effects)
        .filter_map(|effect| match effect {
            crate::AtomicEffect::BonusSpellDamageDice { dice } => Some(dice),
            _ => None,
        })
        .flatten()
        .copied()
        .collect()
}

pub(super) fn take_spell_damage_bonus_dice(
    context: &SpellEffectResolutionContext<'_>,
) -> Vec<crate::DiceGroup> {
    if context.forceful_magic_bonus_pending.replace(false) {
        context.forceful_magic_bonus_dice.to_vec()
    } else {
        Vec::new()
    }
}

pub(super) fn spell_healing_feature_bonus(
    state: &GameState,
    ruleset_catalog: &RulesetCatalog,
    effective_spell_level: u8,
) -> Result<i16, String> {
    let Some(character) = state.character.as_ref() else {
        return Ok(0);
    };
    let bonus = ruleset_catalog
        .features
        .iter()
        .filter(|feature| character.features.contains(&feature.id))
        .flat_map(|feature| &feature.effects)
        .filter_map(|effect| match effect {
            crate::AtomicEffect::BonusSpellHealing {
                minimum_spell_level,
                base_bonus,
                bonus_per_spell_level,
            } if effective_spell_level >= *minimum_spell_level => Some(
                i32::from(*base_bonus)
                    + i32::from(*bonus_per_spell_level) * i32::from(effective_spell_level),
            ),
            _ => None,
        })
        .try_fold(0_i32, i32::checked_add)
        .ok_or_else(|| "spell healing feature bonus exceeds the supported range".to_owned())?;
    i16::try_from(bonus)
        .map_err(|_| "spell healing feature bonus exceeds the supported range".to_owned())
}
