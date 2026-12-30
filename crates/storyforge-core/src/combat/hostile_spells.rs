//! Check whether authored hostile spell plans fit the duel resolver.

/// Reports whether the current duel model can resolve an enemy spell plan.
///
/// This compatibility check excludes ranged spell attacks because it has no
/// encounter action from which to read the required spell attack bonus.
#[must_use]
pub fn hostile_spell_effects_supported(effects: &[crate::SpellEffect]) -> bool {
    hostile_spell_effects_supported_with_attack_bonus(effects, None)
}

/// Reports whether a hostile spell plan can resolve with its authored attack bonus.
///
/// Ranged spell attacks need the enemy's explicit bonus. Other effects must
/// fit the duel's existing typed resolver and caster-stat model.
#[must_use]
pub fn hostile_spell_effects_supported_with_attack_bonus(
    effects: &[crate::SpellEffect],
    spell_attack_bonus: Option<i8>,
) -> bool {
    hostile_spell_effects_supported_with_caster_stats(effects, spell_attack_bonus, None)
}

/// Reports whether a hostile spell plan fits the duel and supplied caster stats.
#[must_use]
pub fn hostile_spell_effects_supported_with_caster_stats(
    effects: &[crate::SpellEffect],
    spell_attack_bonus: Option<i8>,
    spellcasting_ability_modifier: Option<i8>,
) -> bool {
    let area_effects = effects
        .iter()
        .filter(|effect| matches!(effect, crate::SpellEffect::Area { .. }))
        .count();
    area_effects <= 1
        && effects.iter().all(|effect| {
            hostile_spell_effect_supported(
                effect,
                spell_attack_bonus.is_some(),
                spellcasting_ability_modifier.is_some(),
            )
        })
}

/// Reports whether the typed hostile-spell plan needs a ranged attack bonus.
#[must_use]
pub fn hostile_spell_effects_need_attack_bonus(effects: &[crate::SpellEffect]) -> bool {
    effects.iter().any(|effect| match effect {
        crate::SpellEffect::RangedSpellAttack { .. } => true,
        crate::SpellEffect::SavingThrow {
            on_success,
            on_failure,
            ..
        } => {
            hostile_spell_effects_need_attack_bonus(on_success)
                || hostile_spell_effects_need_attack_bonus(on_failure)
        }
        crate::SpellEffect::Area { effects, .. } => {
            hostile_spell_effects_need_attack_bonus(effects)
        }
        crate::SpellEffect::ApplyConditionOnSaveFailureBy { effect, .. } => {
            hostile_spell_effects_need_attack_bonus(std::slice::from_ref(effect.as_ref()))
        }
        crate::SpellEffect::ConditionalConditionByTargetHitPoints {
            at_or_below, above, ..
        } => {
            hostile_spell_effects_need_attack_bonus(std::slice::from_ref(at_or_below.as_ref()))
                || hostile_spell_effects_need_attack_bonus(std::slice::from_ref(above.as_ref()))
        }
        _ => false,
    })
}

/// Reports whether the active hostile spell plan needs an authored casting modifier.
#[must_use]
pub fn hostile_spell_effects_need_casting_ability_modifier(effects: &[crate::SpellEffect]) -> bool {
    effects.iter().any(|effect| match effect {
        crate::SpellEffect::CastingAbilityDamage { .. }
        | crate::SpellEffect::CastingAbilityHealing { .. }
        | crate::SpellEffect::Knockback { .. } => true,
        crate::SpellEffect::SavingThrow {
            on_success,
            on_failure,
            ..
        } => {
            hostile_spell_effects_need_casting_ability_modifier(on_success)
                || hostile_spell_effects_need_casting_ability_modifier(on_failure)
        }
        crate::SpellEffect::Area { effects, .. } => {
            hostile_spell_effects_need_casting_ability_modifier(effects)
        }
        crate::SpellEffect::RangedSpellAttack { on_hit, .. } => {
            hostile_spell_effects_need_casting_ability_modifier(on_hit)
        }
        crate::SpellEffect::ApplyConditionOnSaveFailureBy { effect, .. } => {
            hostile_spell_effects_need_casting_ability_modifier(std::slice::from_ref(
                effect.as_ref(),
            ))
        }
        crate::SpellEffect::ConditionalConditionByTargetHitPoints {
            at_or_below, above, ..
        } => {
            hostile_spell_effects_need_casting_ability_modifier(std::slice::from_ref(
                at_or_below.as_ref(),
            )) || hostile_spell_effects_need_casting_ability_modifier(std::slice::from_ref(
                above.as_ref(),
            ))
        }
        _ => false,
    })
}

fn hostile_spell_effect_supported(
    effect: &crate::SpellEffect,
    has_attack_bonus: bool,
    has_casting_modifier: bool,
) -> bool {
    match effect {
        crate::SpellEffect::Damage { .. } | crate::SpellEffect::ApplyCondition { .. } => true,
        crate::SpellEffect::SavingThrow {
            on_success,
            on_failure,
            ..
        } => on_success
            .iter()
            .chain(on_failure)
            .all(|effect| hostile_spell_save_branch_effect_supported(effect, has_casting_modifier)),
        crate::SpellEffect::Area {
            radius_feet,
            effects,
            ..
        } => {
            if *radius_feet == 0 {
                return false;
            }
            let [
                crate::SpellEffect::SavingThrow {
                    on_success,
                    on_failure,
                    half_damage_on_success: true,
                    ..
                },
            ] = effects.as_slice()
            else {
                return false;
            };
            let [
                crate::SpellEffect::Damage {
                    dice: success_dice, ..
                },
            ] = on_success.as_slice()
            else {
                return false;
            };
            matches!(
                on_failure.as_slice(),
                [crate::SpellEffect::Damage { dice: failure_dice, .. }]
                    if failure_dice == success_dice
            )
        }
        crate::SpellEffect::RangedSpellAttack { on_hit, .. } => {
            has_attack_bonus
                && on_hit.iter().all(|effect| {
                    hostile_spell_attack_hit_effect_supported(effect, has_casting_modifier)
                })
        }
        crate::SpellEffect::ConditionalConditionByTargetHitPoints {
            at_or_below, above, ..
        }
        | crate::SpellEffect::ConditionalByTargetHitPoints {
            at_or_below, above, ..
        } => {
            hostile_spell_effect_supported(at_or_below, has_attack_bonus, has_casting_modifier)
                && hostile_spell_effect_supported(above, has_attack_bonus, has_casting_modifier)
        }
        crate::SpellEffect::CastingAbilityDamage { .. } | crate::SpellEffect::Knockback { .. }
            if has_casting_modifier =>
        {
            true
        }
        crate::SpellEffect::CastingAbilityDamage { .. }
        | crate::SpellEffect::Healing { .. }
        | crate::SpellEffect::Stabilize
        | crate::SpellEffect::CastingAbilityHealing { .. }
        | crate::SpellEffect::HitPointBudgetAreaCondition { .. }
        | crate::SpellEffect::ApplyConditionOnSaveFailureBy { .. }
        | crate::SpellEffect::ApplyTemporaryExhaustionCondition { .. }
        | crate::SpellEffect::KillTarget
        | crate::SpellEffect::AddExhaustion { .. }
        | crate::SpellEffect::RemoveCondition { .. }
        | crate::SpellEffect::RemoveOneCondition { .. }
        | crate::SpellEffect::DispelSpell { .. }
        | crate::SpellEffect::DispelAllSpells
        | crate::SpellEffect::DispelSpellsByConditionTag { .. }
        | crate::SpellEffect::DispelCombatAreasBySpellTag { .. }
        | crate::SpellEffect::Knockback { .. }
        | crate::SpellEffect::PullTogether { .. }
        | crate::SpellEffect::DropHeldObject { .. }
        | crate::SpellEffect::ProtectHeldObjectAgainstDisarm { .. }
        | crate::SpellEffect::RestoreResource { .. }
        | crate::SpellEffect::SceneFlag { .. }
        | crate::SpellEffect::CreateCombatArea { .. }
        | crate::SpellEffect::PointWandNorth
        | crate::SpellEffect::InterruptHostileSpell { .. }
        | crate::SpellEffect::PriorIncantato => false,
    }
}

fn hostile_spell_attack_hit_effect_supported(
    effect: &crate::SpellEffect,
    has_casting_modifier: bool,
) -> bool {
    match effect {
        crate::SpellEffect::Damage { .. } | crate::SpellEffect::ApplyCondition { .. } => true,
        crate::SpellEffect::CastingAbilityDamage { .. } | crate::SpellEffect::Knockback { .. } => {
            has_casting_modifier
        }
        crate::SpellEffect::SavingThrow {
            on_success,
            on_failure,
            ..
        } => on_success
            .iter()
            .chain(on_failure)
            .all(|effect| hostile_spell_save_branch_effect_supported(effect, has_casting_modifier)),
        crate::SpellEffect::ApplyConditionOnSaveFailureBy { effect, .. } => {
            matches!(effect.as_ref(), crate::SpellEffect::ApplyCondition { .. })
        }
        crate::SpellEffect::ConditionalConditionByTargetHitPoints {
            at_or_below, above, ..
        } => {
            hostile_spell_attack_hit_effect_supported(at_or_below, has_casting_modifier)
                && hostile_spell_attack_hit_effect_supported(above, has_casting_modifier)
        }
        _ => false,
    }
}

fn hostile_spell_save_branch_effect_supported(
    effect: &crate::SpellEffect,
    has_casting_modifier: bool,
) -> bool {
    match effect {
        crate::SpellEffect::Damage { .. } | crate::SpellEffect::ApplyCondition { .. } => true,
        crate::SpellEffect::CastingAbilityDamage { .. } | crate::SpellEffect::Knockback { .. } => {
            has_casting_modifier
        }
        crate::SpellEffect::ApplyConditionOnSaveFailureBy { effect, .. } => {
            matches!(effect.as_ref(), crate::SpellEffect::ApplyCondition { .. })
        }
        crate::SpellEffect::ConditionalConditionByTargetHitPoints {
            at_or_below, above, ..
        } => {
            hostile_spell_save_branch_effect_supported(at_or_below, has_casting_modifier)
                && hostile_spell_save_branch_effect_supported(above, has_casting_modifier)
        }
        _ => false,
    }
}
