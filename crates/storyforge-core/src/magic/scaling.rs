//! Spell scaling and typed Metamagic transformations.

use super::{MagicError, MetamagicTransformation, SpellDefinition, SpellEffect};

pub(super) fn apply_metamagic_transformation(
    transformation: MetamagicTransformation,
    effects: &mut [SpellEffect],
    heightened_first_save: &mut bool,
    quickened_spell: &mut bool,
) -> bool {
    match transformation {
        MetamagicTransformation::DoubleConditionDuration {
            minimum_rounds,
            maximum_rounds,
        } => {
            let mut applied = false;
            for effect in effects {
                match effect {
                    SpellEffect::ApplyCondition {
                        rounds,
                        target_duration_overrides,
                        ..
                    } if *rounds >= minimum_rounds => {
                        *rounds = rounds.saturating_mul(2).min(maximum_rounds);
                        for duration in target_duration_overrides {
                            duration.rounds = duration.rounds.saturating_mul(2).min(maximum_rounds);
                        }
                        applied = true;
                    }
                    SpellEffect::ApplyTemporaryExhaustionCondition { rounds, .. }
                        if *rounds >= minimum_rounds =>
                    {
                        *rounds = rounds.saturating_mul(2).min(maximum_rounds);
                        applied = true;
                    }
                    SpellEffect::RangedSpellAttack { on_hit, .. } => {
                        applied |= apply_metamagic_transformation(
                            transformation,
                            on_hit,
                            heightened_first_save,
                            quickened_spell,
                        );
                    }
                    _ => {}
                }
            }
            applied
        }
        MetamagicTransformation::DisadvantageOnFirstSavingThrow => {
            let applies = spell_effects_contain_saving_throw(effects);
            *heightened_first_save |= applies;
            applies
        }
        MetamagicTransformation::QuickenedSpell => {
            *quickened_spell = true;
            true
        }
    }
}

pub(crate) fn spell_effects_contain_saving_throw(effects: &[SpellEffect]) -> bool {
    effects.iter().any(|effect| match effect {
        SpellEffect::SavingThrow { .. } => true,
        SpellEffect::RangedSpellAttack { on_hit, .. } => spell_effects_contain_saving_throw(on_hit),
        SpellEffect::Area { effects, .. } => spell_effects_contain_saving_throw(effects),
        _ => false,
    })
}

/// Builds the typed spell effects at the selected cast and caster levels.
///
/// The caller supplies a spell from a validated catalog. This expands slot
/// upcasting for leveled spells and character-level scaling for cantrips,
/// including nested on-hit effects. It checks the selected levels but leaves
/// content-shape validation to the pack loader. Player casts resolve through
/// [`crate::MagicRules`].
///
/// # Errors
///
/// Returns a [`MagicError`] when the slot or caster level is invalid for the
/// spell.
pub fn spell_effects_for_cast_level(
    spell: &SpellDefinition,
    cast_level: u8,
    caster_level: u8,
) -> Result<Vec<SpellEffect>, MagicError> {
    if spell.level > 9 {
        return Err(MagicError::InvalidSpellDefinition(spell.id.clone()));
    }
    if spell.level == 0 {
        if cast_level > 9 || (cast_level > 0 && !spell.casting.cantrip_slot_upcast) {
            return Err(MagicError::CantripDoesNotUseSlots);
        }
        if !(1..=20).contains(&caster_level) {
            return Err(MagicError::InvalidCharacterLevel);
        }
        let mut effects = spell.effects.clone();
        apply_cantrip_scaling(spell, &mut effects, caster_level);
        if cast_level > 0 {
            apply_slot_upcast(spell, cast_level, &mut effects);
        }
        return Ok(effects);
    }
    if cast_level < spell.level || cast_level > 9 {
        return Err(MagicError::InvalidSlotLevel {
            spell_level: spell.level,
            slot_level: cast_level,
            maximum: 9,
        });
    }
    let mut effects = spell.effects.clone();
    apply_slot_upcast(spell, cast_level, &mut effects);
    Ok(effects)
}

pub(super) fn apply_slot_upcast(
    spell: &SpellDefinition,
    effective_level: u8,
    effects: &mut Vec<SpellEffect>,
) {
    for effect in effects.iter_mut() {
        apply_effect_slot_upcast(effect, effective_level, spell.level);
    }
    for step in &spell.upcast {
        if step.slot_level <= effective_level {
            effects.extend(step.additional_effects.iter().cloned());
        }
    }
    let mut expanded_effects = Vec::with_capacity(effects.len());
    for mut effect in std::mem::take(effects) {
        let additional_attacks = if let SpellEffect::RangedSpellAttack {
            additional_attacks_upcast,
            ..
        } = &mut effect
        {
            let additional = additional_attacks_upcast
                .iter()
                .filter(|step| step.slot_level <= effective_level)
                .map(|step| usize::from(step.additional_attacks))
                .sum();
            additional_attacks_upcast.clear();
            additional
        } else {
            0
        };
        expanded_effects.extend(std::iter::repeat_n(effect.clone(), additional_attacks));
        expanded_effects.push(effect);
    }
    *effects = expanded_effects;
    let higher_levels = effective_level - spell.level;
    for effect in effects {
        if let SpellEffect::CastingAbilityHealing {
            dice,
            extra_die_per_slot,
            ..
        } = effect
            && let Some(sides) = extra_die_per_slot.take()
            && higher_levels > 0
        {
            if let Some(group) = dice.last_mut()
                && group.sides == sides
                && let Some(count) = group.count.checked_add(higher_levels)
            {
                group.count = count;
            } else {
                dice.push(crate::DiceGroup {
                    count: higher_levels,
                    sides,
                });
            }
        }
    }
}

#[expect(
    clippy::too_many_lines,
    reason = "slot scaling handles every spell effect in one exhaustive match"
)]
fn apply_effect_slot_upcast(effect: &mut SpellEffect, effective_level: u8, spell_level: u8) {
    match effect {
        SpellEffect::RangedSpellAttack {
            on_hit,
            on_hit_upcast,
            on_miss,
            on_miss_upcast,
            merge_upcast_damage_with_base,
            ..
        } => {
            for step in on_hit_upcast.iter() {
                if step.slot_level <= effective_level {
                    if *merge_upcast_damage_with_base {
                        append_upcast_effects(on_hit, &step.additional_effects);
                    } else {
                        on_hit.extend(step.additional_effects.iter().cloned());
                    }
                }
            }
            on_hit_upcast.clear();
            for step in on_miss_upcast.iter() {
                if step.slot_level <= effective_level {
                    if *merge_upcast_damage_with_base {
                        append_upcast_effects(on_miss, &step.additional_effects);
                    } else {
                        on_miss.extend(step.additional_effects.iter().cloned());
                    }
                }
            }
            on_miss_upcast.clear();
            for effect in on_hit.iter_mut().chain(on_miss) {
                apply_effect_slot_upcast(effect, effective_level, spell_level);
            }
        }
        SpellEffect::SavingThrow {
            on_success,
            on_failure,
            upcast,
            ..
        } => {
            for step in upcast.iter() {
                if step.slot_level <= effective_level {
                    append_upcast_effects(on_success, &step.additional_effects);
                    append_upcast_effects(on_failure, &step.additional_effects);
                }
            }
            upcast.clear();
            for effect in on_success.iter_mut().chain(on_failure) {
                apply_effect_slot_upcast(effect, effective_level, spell_level);
            }
        }
        SpellEffect::Area {
            radius_feet,
            radius_feet_per_slot_above,
            effects,
            ..
        } => {
            let higher_levels = effective_level.saturating_sub(spell_level);
            *radius_feet = radius_feet.saturating_add(
                radius_feet_per_slot_above.saturating_mul(u16::from(higher_levels)),
            );
            *radius_feet_per_slot_above = 0;
            for effect in effects {
                apply_effect_slot_upcast(effect, effective_level, spell_level);
            }
        }
        SpellEffect::CreateCombatArea {
            radius_feet,
            radius_feet_per_slot_above,
            blocks_spell_levels_through,
            blocks_spell_levels_per_slot_above_base,
            ..
        } => {
            let higher_levels = effective_level.saturating_sub(spell_level);
            *radius_feet = radius_feet.saturating_add(
                radius_feet_per_slot_above.saturating_mul(u16::from(higher_levels)),
            );
            *radius_feet_per_slot_above = 0;
            if let (Some(maximum), Some(per_slot)) = (
                blocks_spell_levels_through.as_mut(),
                blocks_spell_levels_per_slot_above_base.take(),
            ) {
                *maximum = maximum.saturating_add(per_slot.saturating_mul(higher_levels));
            }
        }
        SpellEffect::HitPointBudgetAreaCondition {
            dice,
            dice_per_slot_above_base,
            rounds,
            rounds_per_two_slots_above_base,
            ..
        } => {
            let higher_levels = effective_level.saturating_sub(spell_level);
            if let Some(extra_dice) = dice_per_slot_above_base.take() {
                dice.extend(std::iter::repeat_n(extra_dice, usize::from(higher_levels)));
            }
            let extra_rounds =
                u16::from(higher_levels / 2).saturating_mul(*rounds_per_two_slots_above_base);
            *rounds = rounds.saturating_add(extra_rounds);
            *rounds_per_two_slots_above_base = 0;
        }
        SpellEffect::ApplyConditionOnSaveFailureBy { effect, .. } => {
            apply_effect_slot_upcast(effect, effective_level, spell_level);
        }
        SpellEffect::ConditionalConditionByTargetHitPoints {
            at_or_below, above, ..
        }
        | SpellEffect::ConditionalByTargetHitPoints {
            at_or_below, above, ..
        } => {
            apply_effect_slot_upcast(at_or_below, effective_level, spell_level);
            apply_effect_slot_upcast(above, effective_level, spell_level);
        }
        SpellEffect::ApplyCondition {
            damage_at_target_turn_end,
            ..
        } => {
            if let Some(damage) = damage_at_target_turn_end {
                let higher_levels = effective_level.saturating_sub(spell_level);
                if let Some(sides) = damage.extra_die_per_slot.take()
                    && higher_levels > 0
                {
                    if let Some(group) = damage.dice.last_mut()
                        && group.sides == sides
                        && let Some(count) = group.count.checked_add(higher_levels)
                    {
                        group.count = count;
                    } else {
                        damage.dice.push(crate::DiceGroup {
                            count: higher_levels,
                            sides,
                        });
                    }
                }
            }
        }
        SpellEffect::Damage { .. }
        | SpellEffect::CastingAbilityDamage { .. }
        | SpellEffect::Healing { .. }
        | SpellEffect::CastingAbilityHealing { .. }
        | SpellEffect::ApplyTemporaryExhaustionCondition { .. }
        | SpellEffect::RemoveCondition { .. }
        | SpellEffect::RemoveOneCondition { .. }
        | SpellEffect::DispelSpell { .. }
        | SpellEffect::DispelAllSpells
        | SpellEffect::DispelSpellsByConditionTag { .. }
        | SpellEffect::DispelCombatAreasBySpellTag { .. }
        | SpellEffect::Stabilize
        | SpellEffect::Knockback { .. }
        | SpellEffect::PullTogether { .. }
        | SpellEffect::DropHeldObject { .. }
        | SpellEffect::ProtectHeldObjectAgainstDisarm { .. }
        | SpellEffect::AddExhaustion { .. }
        | SpellEffect::RestoreResource { .. }
        | SpellEffect::SceneFlag { .. }
        | SpellEffect::PointWandNorth
        | SpellEffect::PriorIncantato
        | SpellEffect::InterruptHostileSpell { .. }
        | SpellEffect::KillTarget => {}
    }
}

fn append_upcast_effects(branch: &mut Vec<SpellEffect>, additional: &[SpellEffect]) {
    for effect in additional {
        if let SpellEffect::Damage {
            dice,
            damage_type,
            double_damage_to_magic_resistance,
        } = effect
            && let Some(SpellEffect::Damage {
                dice: existing_dice,
                ..
            }) = branch.iter_mut().find(|candidate| {
                matches!(candidate, SpellEffect::Damage { damage_type: current, double_damage_to_magic_resistance: current_trait, .. } if current == damage_type && current_trait == double_damage_to_magic_resistance)
            })
        {
            for group in dice {
                if let Some(existing) = existing_dice.iter_mut().find(|existing| {
                    existing.sides == group.sides
                        && existing.count.checked_add(group.count).is_some()
                }) {
                    existing.count += group.count;
                } else {
                    existing_dice.push(*group);
                }
            }
        } else {
            branch.push(effect.clone());
        }
    }
}

fn apply_on_hit_cantrip_scaling(effects: &mut [SpellEffect], character_level: u8) {
    for effect in effects {
        if let SpellEffect::RangedSpellAttack {
            on_hit,
            on_hit_cantrip_scaling,
            ..
        } = effect
        {
            for scale in on_hit_cantrip_scaling.iter() {
                if scale.character_level <= character_level {
                    on_hit.extend(scale.additional_effects.iter().cloned());
                }
            }
            on_hit_cantrip_scaling.clear();
        }
    }
}

pub(super) fn apply_cantrip_scaling(
    spell: &SpellDefinition,
    effects: &mut Vec<SpellEffect>,
    level: u8,
) {
    apply_on_hit_cantrip_scaling(effects, level);
    for scale in &spell.cantrip_scaling {
        if scale.character_level > level {
            continue;
        }
        if let [
            SpellEffect::SavingThrow {
                on_success,
                on_failure,
                ..
            },
        ] = effects.as_mut_slice()
            && scale
                .additional_effects
                .iter()
                .all(|effect| matches!(effect, SpellEffect::Damage { .. }))
        {
            // Scaling damage remains inside the save branch so a successful
            // save retains its original damage outcome.
            if on_success
                .iter()
                .any(|effect| matches!(effect, SpellEffect::Damage { .. }))
            {
                append_upcast_effects(on_success, &scale.additional_effects);
            }
            append_upcast_effects(on_failure, &scale.additional_effects);
        } else {
            effects.extend(scale.additional_effects.iter().cloned());
        }
    }
}
