//! Spell definitions and validation of their effect plans.

use super::{
    CantripScale, ContentId, Deserialize, DiceGroup, Serialize, SpellAttackUpcastStep,
    SpellCasting, SpellCastingTime, SpellConditionDurationOverride, SpellDelayedDamage,
    SpellEffect, SpellReactionTrigger, SpellTargets, SpellUpcastStep, TemporaryExhaustionUpcast,
};

/// A source-defined classification used by typed spell features.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum SpellTag {
    /// A spell classified as Dark magic by its source.
    Dark,
    /// A spell classified as defensive by its source.
    Defensive,
}

/// One spell or magical technique supplied by a ruleset pack.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpellDefinition {
    /// Stable spell identifier.
    pub id: ContentId,
    /// Display name.
    pub title: String,
    /// Spell level, where zero represents a cantrip.
    pub level: u8,
    /// School or tradition used by the ruleset.
    pub school: String,
    /// Source classifications used by feature effects.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<SpellTag>,
    /// Player-facing rules summary.
    pub description: String,
    /// Whether the ruleset permits this spell to be cast as a ritual.
    ///
    /// A ritual cast uses the spell's base level, spends no slot, and takes
    /// additional time according to the active feature.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub ritual: bool,
    /// Action timing and optional target restrictions.
    #[serde(default)]
    pub casting: SpellCasting,
    /// Declarative effects applied by the spell at its base level.
    #[serde(default)]
    pub effects: Vec<SpellEffect>,
    /// Additional effects gained by a cantrip at a character-level threshold.
    /// For a single saving-throw effect, damage scales within its outcome branches.
    #[serde(default)]
    pub cantrip_scaling: Vec<CantripScale>,
    /// Additional effects gained when a leveled spell uses a higher slot.
    #[serde(default)]
    pub upcast: Vec<SpellUpcastStep>,
}

impl SpellDefinition {
    /// Whether the spell's base, scaled, and upcast effects are well formed.
    #[must_use]
    pub fn has_valid_effects(&self) -> bool {
        if self
            .tags
            .iter()
            .enumerate()
            .any(|(index, tag)| self.tags[..index].contains(tag))
        {
            return false;
        }
        if self.ritual && self.level == 0 {
            return false;
        }
        if self.casting.touch_range && !self.casting.targets.supports_touch_range() {
            return false;
        }
        if (self.casting.save_disadvantage_for.is_some()
            || !self.casting.save_disadvantage_for_kinds.is_empty()
            || self.casting.save_advantage_if_target_fighting_caster)
            && !crate::magic::spell_effects_contain_saving_throw(&self.effects)
        {
            return false;
        }
        if self
            .casting
            .save_disadvantage_for_kinds
            .iter()
            .enumerate()
            .any(|(index, kind)| {
                Some(*kind) == self.casting.save_disadvantage_for
                    || self.casting.save_disadvantage_for_kinds[..index].contains(kind)
            })
        {
            return false;
        }
        if self.casting != SpellCasting::default()
            && !self.effects.iter().any(SpellEffect::requires_target)
            && self.casting.targets != SpellTargets::SelfOnly
        {
            return false;
        }
        let hostile_spell_interruption_count = self
            .effects
            .iter()
            .filter(|effect| matches!(effect, SpellEffect::InterruptHostileSpell { .. }))
            .count();
        if hostile_spell_interruption_count > 0
            && (hostile_spell_interruption_count != 1
                || self.level == 0
                || self.casting.time != SpellCastingTime::Action
                || self.casting.reaction_trigger
                    != Some(SpellReactionTrigger::WhenOpponentCastsSpell))
        {
            return false;
        }
        if (self.casting.reaction_trigger == Some(SpellReactionTrigger::WhenOpponentCastsSpell))
            != (hostile_spell_interruption_count == 1)
        {
            return false;
        }
        if self.casting.targeted_spell_reaction.is_some()
            && (self.level == 0
                || self.casting.reaction_trigger != Some(SpellReactionTrigger::WhenHitByAttack)
                || self.casting.targets != SpellTargets::SelfOnly
                || !self
                    .effects
                    .iter()
                    .any(|effect| matches!(effect, SpellEffect::ApplyCondition { .. })))
        {
            return false;
        }
        self.effects
            .iter()
            .chain(
                self.cantrip_scaling
                    .iter()
                    .flat_map(|scale| &scale.additional_effects),
            )
            .all(|effect| valid_spell_effect(effect, self.level))
            && valid_upcast_steps(&self.upcast, self.level, false)
    }
}

#[expect(
    clippy::too_many_lines,
    reason = "the exhaustive declarative spell validator stays in one auditable match"
)]
pub(super) fn valid_spell_effect(effect: &SpellEffect, spell_level: u8) -> bool {
    match effect {
        SpellEffect::CastingAbilityDamage {
            dice,
            ability_modifier_multiplier,
            ..
        } => *ability_modifier_multiplier > 0 && valid_spell_dice(dice),
        SpellEffect::Damage { dice, .. } | SpellEffect::Healing { dice } => valid_spell_dice(dice),
        SpellEffect::CastingAbilityHealing {
            dice,
            extra_die_per_slot,
            ability_modifier_multiplier,
            target_hp_at_most_percent,
        } => {
            *ability_modifier_multiplier > 0
                && (valid_spell_dice(dice) || (dice.is_empty() && extra_die_per_slot.is_none()))
                && extra_die_per_slot.is_none_or(|sides| spell_level > 0 && sides > 0)
                && target_hp_at_most_percent.is_none_or(|percent| (1..=100).contains(&percent))
        }
        SpellEffect::HitPointBudgetAreaCondition {
            radius_feet,
            dice,
            dice_per_slot_above_base,
            rounds,
            rounds_per_two_slots_above_base,
            ..
        } => {
            let maximum_higher_levels = 9_u8.saturating_sub(spell_level);
            let maximum_extra_rounds =
                u16::from(maximum_higher_levels / 2).checked_mul(*rounds_per_two_slots_above_base);
            *radius_feet > 0
                && valid_spell_dice(dice)
                && dice_per_slot_above_base
                    .is_none_or(|extra| spell_level > 0 && extra.count > 0 && extra.sides > 0)
                && *rounds > 0
                && *rounds < u16::MAX
                && (spell_level > 0 || *rounds_per_two_slots_above_base == 0)
                && maximum_extra_rounds
                    .and_then(|extra| (*rounds).checked_add(extra))
                    .is_some()
        }
        SpellEffect::RangedSpellAttack { .. } => valid_ranged_spell_effect(effect, spell_level),
        SpellEffect::SavingThrow {
            on_success,
            on_failure,
            half_damage_on_success,
            upcast,
            ..
        } => valid_saving_throw_spell_effect(
            on_success,
            on_failure,
            *half_damage_on_success,
            upcast,
            spell_level,
        ),
        SpellEffect::InterruptHostileSpell {
            ability_check_dc_base,
            condition,
            rounds,
        } => {
            spell_level > 0
                && *ability_check_dc_base > 0
                && *rounds > 0
                && *rounds < u16::MAX
                && !condition.as_str().trim().is_empty()
        }
        SpellEffect::Area {
            radius_feet,
            radius_feet_per_slot_above,
            push_non_center_on_failure_feet,
            effects,
        } => valid_area_spell_effect(
            *radius_feet,
            *radius_feet_per_slot_above,
            *push_non_center_on_failure_feet,
            effects,
            spell_level,
        ),
        SpellEffect::CreateCombatArea {
            kind,
            radius_feet,
            radius_feet_per_slot_above,
            duration_rounds,
            disperses_at_wind_speed_mph,
            range_feet,
            allow_unattended_object_target,
            dispel_light_up_to_spell_level,
            blocks_spell_levels_through,
            blocks_spell_levels_per_slot_above_base,
            ..
        } => {
            let maximum_higher_levels = u16::from(9_u8.saturating_sub(spell_level));
            let maximum_radius = radius_feet_per_slot_above
                .checked_mul(maximum_higher_levels)
                .and_then(|extra| radius_feet.checked_add(extra));
            *radius_feet > 0
                && maximum_radius.is_some()
                && *duration_rounds > 0
                && (*range_feet > 0
                    || matches!(
                        kind,
                        crate::CombatAreaKind::SpellBarrier
                            | crate::CombatAreaKind::FlameDousingCone
                    ))
                && (!*allow_unattended_object_target
                    || *kind == crate::CombatAreaKind::HeavyObscurement)
                && disperses_at_wind_speed_mph.is_none_or(|speed| speed > 0)
                && (*dispel_light_up_to_spell_level).is_none_or(|level| level <= 9)
                && match (
                    kind,
                    blocks_spell_levels_through,
                    blocks_spell_levels_per_slot_above_base,
                ) {
                    (crate::CombatAreaKind::SpellBarrier, Some(base), Some(per_slot)) => {
                        spell_level > 0
                            && *base <= 9
                            && *per_slot > 0
                            && base
                                .checked_add(
                                    per_slot.saturating_mul(9_u8.saturating_sub(spell_level)),
                                )
                                .is_some_and(|maximum| maximum <= 9)
                    }
                    (crate::CombatAreaKind::SpellBarrier, _, _) => false,
                    (_, None, None) => true,
                    _ => false,
                }
        }
        SpellEffect::ApplyCondition {
            rounds,
            damage_at_target_turn_end,
            target_duration_overrides,
            ..
        } => valid_condition_effect(
            *rounds,
            damage_at_target_turn_end.as_ref(),
            target_duration_overrides,
            spell_level,
        ),
        SpellEffect::ConditionalConditionByTargetHitPoints {
            target_hit_points_at_most,
            at_or_below,
            above,
        } => {
            *target_hit_points_at_most > 0
                && matches!(at_or_below.as_ref(), SpellEffect::ApplyCondition { .. })
                && matches!(above.as_ref(), SpellEffect::ApplyCondition { .. })
                && valid_spell_effect(at_or_below, spell_level)
                && valid_spell_effect(above, spell_level)
        }
        SpellEffect::ConditionalByTargetHitPoints {
            target_hit_points_at_most,
            at_or_below,
            above,
        } => {
            *target_hit_points_at_most > 0
                && valid_spell_effect(at_or_below, spell_level)
                && valid_spell_effect(above, spell_level)
        }
        SpellEffect::ApplyTemporaryExhaustionCondition {
            rounds,
            levels,
            upcast,
            ..
        } => {
            valid_condition_effect(*rounds, None, &[], spell_level)
                && *levels > 0
                && *levels <= 5
                && valid_temporary_exhaustion_upcast(upcast, spell_level, *levels)
        }
        SpellEffect::ApplyConditionOnSaveFailureBy { .. } => false,
        SpellEffect::AddExhaustion { .. } => valid_exhaustion_effect(effect),
        SpellEffect::Knockback {
            base_feet,
            casting_modifier_multiplier,
            feet_per_spell_level_above_base,
            allow_held_object_target,
            contest_strength_modifier,
            ..
        } => {
            (*base_feet > 0
                || *casting_modifier_multiplier > 0
                || *feet_per_spell_level_above_base > 0)
                && (!*allow_held_object_target || contest_strength_modifier.is_some())
        }
        SpellEffect::PullTogether {
            base_feet_per_actor,
            feet_per_slot_above_base,
            ..
        } => {
            let maximum_each = u32::from(*base_feet_per_actor)
                + u32::from(*feet_per_slot_above_base)
                    * u32::from(9_u8.saturating_sub(spell_level));
            *base_feet_per_actor > 0
                && *feet_per_slot_above_base > 0
                && spell_level <= 9
                && maximum_each <= u32::from(u16::MAX / 2)
        }
        SpellEffect::DropHeldObject {
            base_distance_feet, ..
        } => spell_level > 0 && *base_distance_feet > 0,
        SpellEffect::ProtectHeldObjectAgainstDisarm { rounds } => *rounds > 0,
        SpellEffect::RestoreResource { amount, .. } => *amount > 0,
        SpellEffect::SceneFlag { key, .. } => !key.trim().is_empty(),
        SpellEffect::RemoveCondition { .. }
        | SpellEffect::DispelSpellsByConditionTag { .. }
        | SpellEffect::DispelCombatAreasBySpellTag { .. }
        | SpellEffect::Stabilize
        | SpellEffect::KillTarget
        | SpellEffect::PointWandNorth
        | SpellEffect::PriorIncantato => true,
        SpellEffect::RemoveOneCondition { conditions, .. } => {
            !conditions.is_empty()
                && conditions
                    .iter()
                    .enumerate()
                    .all(|(index, condition)| !conditions[..index].contains(condition))
        }
        SpellEffect::DispelSpell {
            automatic_spell_level,
            excludes_transfiguration,
            required_school,
            ..
        } => valid_dispel_spell_effect(
            *automatic_spell_level,
            *excludes_transfiguration,
            required_school.as_deref(),
        ),
        SpellEffect::DispelAllSpells => spell_level > 0,
    }
}

fn valid_exhaustion_effect(effect: &SpellEffect) -> bool {
    let SpellEffect::AddExhaustion { levels, maximum } = effect else {
        return false;
    };
    *levels > 0 && *maximum > 0 && *maximum >= *levels
}

fn valid_temporary_exhaustion_upcast(
    upcast: &[TemporaryExhaustionUpcast],
    spell_level: u8,
    base_levels: u8,
) -> bool {
    let mut previous_slot_level = spell_level;
    let mut previous_levels = base_levels;
    for step in upcast {
        if step.slot_level <= previous_slot_level
            || step.slot_level > 9
            || step.levels < previous_levels
            || step.levels > 5
        {
            return false;
        }
        previous_slot_level = step.slot_level;
        previous_levels = step.levels;
    }
    true
}

fn valid_condition_effect(
    rounds: u16,
    damage_at_target_turn_end: Option<&SpellDelayedDamage>,
    target_duration_overrides: &[SpellConditionDurationOverride],
    spell_level: u8,
) -> bool {
    rounds > 0
        && target_duration_overrides
            .iter()
            .all(|duration| duration.rounds > 0)
        && target_duration_overrides
            .iter()
            .enumerate()
            .all(|(index, duration)| {
                !target_duration_overrides[..index]
                    .iter()
                    .any(|previous| previous.target_kind == duration.target_kind)
            })
        && damage_at_target_turn_end.is_none_or(|damage| {
            rounds == 1
                && (valid_spell_dice(&damage.dice)
                    || (damage.dice.is_empty() && damage.extra_die_per_slot.is_some()))
                && damage.extra_die_per_slot.is_none_or(|sides| {
                    spell_level > 0
                        && sides > 0
                        && damage.dice.iter().all(|group| {
                            group
                                .count
                                .checked_add(9_u8.saturating_sub(spell_level))
                                .is_some()
                        })
                })
        })
}

fn valid_dispel_spell_effect(
    automatic_spell_level: u8,
    excludes_transfiguration: bool,
    required_school: Option<&str>,
) -> bool {
    (1..=9).contains(&automatic_spell_level)
        && required_school.is_none_or(|school| !school.trim().is_empty())
        && !(excludes_transfiguration
            && required_school.is_some_and(|school| school.eq_ignore_ascii_case("transfiguration")))
}

fn valid_ranged_spell_effect(effect: &SpellEffect, spell_level: u8) -> bool {
    let SpellEffect::RangedSpellAttack {
        on_hit,
        on_miss,
        half_damage_on_miss,
        merge_upcast_damage_with_base,
        on_hit_cantrip_scaling,
        on_hit_upcast,
        on_miss_upcast,
        additional_attacks_upcast,
    } = effect
    else {
        return false;
    };
    !on_hit.is_empty()
        && on_hit.iter().all(|effect| {
            !matches!(
                effect,
                SpellEffect::RangedSpellAttack { .. }
                    | SpellEffect::Area { .. }
                    | SpellEffect::CreateCombatArea { .. }
            ) && valid_spell_effect(effect, spell_level)
        })
        && on_miss.iter().all(|effect| {
            matches!(effect, SpellEffect::Damage { .. }) && valid_spell_effect(effect, spell_level)
        })
        && (!half_damage_on_miss
            || on_miss
                .iter()
                .any(|effect| matches!(effect, SpellEffect::Damage { .. }))
            || on_miss_upcast.iter().any(|step| {
                step.additional_effects
                    .iter()
                    .any(|effect| matches!(effect, SpellEffect::Damage { .. }))
            }))
        && valid_on_hit_cantrip_scaling(on_hit_cantrip_scaling, spell_level)
        && valid_upcast_steps(on_hit_upcast, spell_level, true)
        && valid_miss_upcast_steps(on_miss_upcast, spell_level)
        && (!merge_upcast_damage_with_base
            || (on_hit_upcast
                .iter()
                .chain(on_miss_upcast)
                .flat_map(|step| &step.additional_effects)
                .any(|effect| matches!(effect, SpellEffect::Damage { .. }))
                && valid_merged_damage_upcast(on_hit, on_hit_upcast)
                && valid_merged_damage_upcast(on_miss, on_miss_upcast)))
        && valid_attack_upcast_steps(additional_attacks_upcast, spell_level)
}

fn valid_merged_damage_upcast(branch: &[SpellEffect], steps: &[SpellUpcastStep]) -> bool {
    steps.iter().all(|step| {
        step.additional_effects.iter().all(|additional| {
            let SpellEffect::Damage {
                damage_type,
                double_damage_to_magic_resistance,
                ..
            } = additional
            else {
                return false;
            };
            branch.iter().any(|base| {
                matches!(
                    base,
                    SpellEffect::Damage {
                        damage_type: base_type,
                        double_damage_to_magic_resistance: base_double,
                        ..
                    } if base_type == damage_type
                        && base_double == double_damage_to_magic_resistance
                )
            })
        })
    })
}

fn valid_miss_upcast_steps(steps: &[SpellUpcastStep], spell_level: u8) -> bool {
    let mut previous_slot_level = spell_level;
    for step in steps {
        if step.slot_level <= previous_slot_level
            || step.slot_level > 9
            || step.additional_effects.is_empty()
            || !step.additional_effects.iter().all(|effect| {
                matches!(effect, SpellEffect::Damage { .. })
                    && valid_spell_effect(effect, spell_level)
            })
        {
            return false;
        }
        previous_slot_level = step.slot_level;
    }
    true
}

fn valid_saving_throw_spell_effect(
    on_success: &[SpellEffect],
    on_failure: &[SpellEffect],
    half_damage_on_success: bool,
    upcast: &[SpellUpcastStep],
    spell_level: u8,
) -> bool {
    (!on_success.is_empty() || !on_failure.is_empty())
        && (!half_damage_on_success
            || on_success.iter().any(|effect| {
                matches!(
                    effect,
                    SpellEffect::Damage { .. } | SpellEffect::CastingAbilityDamage { .. }
                )
            }))
        && on_success.iter().all(|effect| {
            !matches!(
                effect,
                SpellEffect::RangedSpellAttack { .. }
                    | SpellEffect::SavingThrow { .. }
                    | SpellEffect::Area { .. }
                    | SpellEffect::CreateCombatArea { .. }
                    | SpellEffect::ApplyConditionOnSaveFailureBy { .. }
            ) && valid_spell_effect(effect, spell_level)
        })
        && on_failure.iter().all(|effect| {
            if let SpellEffect::ApplyConditionOnSaveFailureBy {
                minimum_failure_by,
                effect,
            } = effect
            {
                *minimum_failure_by > 0
                    && matches!(effect.as_ref(), SpellEffect::ApplyCondition { .. })
                    && valid_spell_effect(effect, spell_level)
            } else {
                !matches!(
                    effect,
                    SpellEffect::RangedSpellAttack { .. }
                        | SpellEffect::SavingThrow { .. }
                        | SpellEffect::Area { .. }
                        | SpellEffect::CreateCombatArea { .. }
                ) && valid_spell_effect(effect, spell_level)
            }
        })
        && valid_save_upcast_steps(upcast, spell_level)
}

pub(crate) fn area_save_shares_damage(
    on_success: &[SpellEffect],
    on_failure: &[SpellEffect],
) -> bool {
    !on_success.is_empty()
        && on_success
            .iter()
            .all(|effect| matches!(effect, SpellEffect::Damage { .. }))
        && on_failure.starts_with(on_success)
        && on_failure[on_success.len()..]
            .iter()
            .all(|effect| matches!(effect, SpellEffect::ApplyCondition { .. }))
}

fn valid_area_spell_effect(
    radius_feet: u16,
    radius_feet_per_slot_above: u16,
    push_non_center_on_failure_feet: Option<u16>,
    effects: &[SpellEffect],
    spell_level: u8,
) -> bool {
    if radius_feet == 0
        || push_non_center_on_failure_feet.is_some_and(|feet| feet == 0)
        || radius_feet
            .checked_add(
                radius_feet_per_slot_above
                    .saturating_mul(u16::from(9_u8.saturating_sub(spell_level))),
            )
            .is_none()
    {
        return false;
    }
    let [
        SpellEffect::SavingThrow {
            on_success,
            on_failure,
            half_damage_on_success,
            upcast,
            ..
        },
    ] = effects
    else {
        return false;
    };
    // Grease-style area saves apply a condition on failure and need no damage roll.
    let condition_only_save = on_success.is_empty()
        && !on_failure.is_empty()
        && on_failure
            .iter()
            .all(|effect| matches!(effect, SpellEffect::ApplyCondition { .. }));
    (*half_damage_on_success && area_save_shares_damage(on_success, on_failure)
        || condition_only_save)
        && valid_spell_effect(&effects[0], spell_level)
        && upcast.iter().all(|step| {
            matches!(
                step.additional_effects.as_slice(),
                [SpellEffect::Damage { damage_type, double_damage_to_magic_resistance, .. }]
                    if on_success.iter().any(|effect| matches!(effect,
                        SpellEffect::Damage { damage_type: existing_type, double_damage_to_magic_resistance: existing_resistance, .. }
                            if existing_type == damage_type && existing_resistance == double_damage_to_magic_resistance))
            )
        })
}

fn valid_save_upcast_steps(steps: &[SpellUpcastStep], spell_level: u8) -> bool {
    let mut previous_slot_level = spell_level;
    for step in steps {
        if step.slot_level <= previous_slot_level
            || step.slot_level > 9
            || step.additional_effects.is_empty()
            || !step.additional_effects.iter().all(|effect| {
                !matches!(
                    effect,
                    SpellEffect::RangedSpellAttack { .. }
                        | SpellEffect::SavingThrow { .. }
                        | SpellEffect::Area { .. }
                        | SpellEffect::CreateCombatArea { .. }
                ) && valid_spell_effect(effect, spell_level)
            })
        {
            return false;
        }
        previous_slot_level = step.slot_level;
    }
    true
}

fn valid_on_hit_cantrip_scaling(scales: &[CantripScale], spell_level: u8) -> bool {
    if scales.is_empty() {
        return true;
    }
    if spell_level != 0 {
        return false;
    }

    let mut previous_level = 0;
    for scale in scales {
        if scale.character_level <= previous_level
            || scale.character_level > 20
            || scale.additional_effects.is_empty()
            || !scale.additional_effects.iter().all(|effect| {
                !matches!(
                    effect,
                    SpellEffect::RangedSpellAttack { .. }
                        | SpellEffect::Area { .. }
                        | SpellEffect::CreateCombatArea { .. }
                ) && valid_spell_effect(effect, spell_level)
            })
        {
            return false;
        }
        previous_level = scale.character_level;
    }
    true
}

fn valid_upcast_steps(steps: &[SpellUpcastStep], spell_level: u8, on_hit: bool) -> bool {
    let mut previous_slot_level = spell_level;
    for step in steps {
        if step.slot_level <= previous_slot_level
            || step.slot_level > 9
            || step.additional_effects.is_empty()
            || !step.additional_effects.iter().all(|effect| {
                (!on_hit
                    || !matches!(
                        effect,
                        SpellEffect::RangedSpellAttack { .. }
                            | SpellEffect::Area { .. }
                            | SpellEffect::CreateCombatArea { .. }
                    ))
                    && valid_spell_effect(effect, spell_level)
            })
        {
            return false;
        }
        previous_slot_level = step.slot_level;
    }
    true
}

fn valid_attack_upcast_steps(steps: &[SpellAttackUpcastStep], spell_level: u8) -> bool {
    if spell_level == 0 && !steps.is_empty() {
        return false;
    }
    let mut previous_slot_level = spell_level;
    let mut attack_count = 1_u16;
    for step in steps {
        if step.slot_level <= previous_slot_level
            || step.slot_level > 9
            || step.additional_attacks == 0
        {
            return false;
        }
        attack_count += u16::from(step.additional_attacks);
        if attack_count > 20 {
            return false;
        }
        previous_slot_level = step.slot_level;
    }
    true
}

fn valid_spell_dice(dice: &[DiceGroup]) -> bool {
    !dice.is_empty() && dice.iter().all(|group| group.count > 0 && group.sides > 0)
}
