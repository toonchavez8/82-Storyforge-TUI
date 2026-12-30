//! Descriptions of typed spell effects for the spellbook.

use super::{ContentId, DiceGroup, SpellEffect};

/// Summarizes one declarative spell effect for the cast confirmation screen.
#[expect(
    clippy::too_many_lines,
    reason = "spellbook preview keeps typed effect labels together"
)]
pub(super) fn spell_effect_preview(effect: &SpellEffect) -> String {
    match effect {
        SpellEffect::Damage {
            dice,
            damage_type,
            double_damage_to_magic_resistance,
        } => damage_spell_effect_preview(dice, damage_type, *double_damage_to_magic_resistance),
        SpellEffect::AddExhaustion { levels, maximum } => {
            format!("Add {levels} exhaustion level(s), maximum {maximum}")
        }
        SpellEffect::CastingAbilityDamage {
            dice,
            damage_type,
            ability_modifier_multiplier,
            double_damage_to_magic_resistance,
        } => format!(
            "{} + {}× spellcasting ability modifier",
            damage_spell_effect_preview(dice, damage_type, *double_damage_to_magic_resistance),
            ability_modifier_multiplier
        ),
        SpellEffect::RangedSpellAttack { on_hit, .. } => format!(
            "Make a ranged spell attack; on hit: {}",
            on_hit
                .iter()
                .map(spell_effect_preview)
                .collect::<Vec<_>>()
                .join(", ")
        ),
        SpellEffect::SavingThrow {
            ability,
            on_success,
            on_failure,
            half_damage_on_success,
            ..
        } => saving_throw_spell_effect_preview(
            ability,
            on_success,
            on_failure,
            *half_damage_on_success,
        ),
        SpellEffect::Area {
            radius_feet,
            push_non_center_on_failure_feet,
            effects,
            ..
        } => area_spell_effect_preview(*radius_feet, *push_non_center_on_failure_feet, effects),
        SpellEffect::CreateCombatArea {
            kind,
            radius_feet,
            duration_rounds,
            range_feet,
            disperses_at_wind_speed_mph,
            ..
        } => format!(
            "Create a {kind:?} area with a {radius_feet}-ft radius within {range_feet} ft; lasts {duration_rounds} combat rounds{}",
            disperses_at_wind_speed_mph.map_or_else(String::new, |speed| format!(
                "; disperses at {speed} mph wind"
            ))
        ),
        SpellEffect::HitPointBudgetAreaCondition {
            radius_feet,
            include_caster,
            dice,
            dice_per_slot_above_base,
            condition,
            rounds,
            rounds_per_two_slots_above_base,
        } => {
            let dice = dice_per_slot_above_base.map_or_else(
                || dice_expression(dice),
                |extra| {
                    format!(
                        "{} + {}d{} per slot above base",
                        dice_expression(dice),
                        extra.count,
                        extra.sides
                    )
                },
            );
            let rounds = if *rounds_per_two_slots_above_base == 0 {
                format!("{rounds} round(s)")
            } else {
                format!(
                    "{rounds} round(s), +{rounds_per_two_slots_above_base} per two slot levels above base"
                )
            };
            let caster_scope = if *include_caster {
                "including the caster"
            } else {
                "in front of the caster"
            };
            format!(
                "Roll {dice} as a shared hit-point budget in a {radius_feet}-ft area {caster_scope}, nearest first; apply {condition} for {rounds} when current HP fits. Extra creatures and objects are not modeled"
            )
        }
        SpellEffect::Healing { dice } => format!("Restore {} hit points", dice_expression(dice)),
        SpellEffect::Stabilize => "Stabilize the living target at 0 hit points".to_owned(),
        SpellEffect::CastingAbilityHealing {
            dice,
            ability_modifier_multiplier,
            target_hp_at_most_percent,
            ..
        } => casting_ability_healing_preview(
            dice,
            *ability_modifier_multiplier,
            *target_hp_at_most_percent,
        ),
        SpellEffect::ApplyCondition {
            condition,
            rounds,
            ends_on_save,
            save_timing,
            damage_at_target_turn_end,
            target_duration_overrides,
        } => condition_spell_effect_preview(
            condition,
            *rounds,
            ends_on_save.as_ref(),
            *save_timing,
            damage_at_target_turn_end.as_ref(),
            target_duration_overrides,
            false,
        ),
        SpellEffect::ConditionalConditionByTargetHitPoints {
            target_hit_points_at_most,
            at_or_below,
            above,
        } => format!(
            "If the target has {target_hit_points_at_most} HP or fewer: {}; if it has more: {}",
            spell_effect_preview(at_or_below),
            spell_effect_preview(above)
        ),
        SpellEffect::ApplyTemporaryExhaustionCondition {
            condition,
            rounds,
            ends_on_save,
            save_timing,
            levels,
            upcast,
        } => {
            let upcast = upcast
                .iter()
                .map(|step| format!("slot {}+: {} level(s)", step.slot_level, step.levels))
                .collect::<Vec<_>>();
            let upcast = if upcast.is_empty() {
                String::new()
            } else {
                format!("; higher slots: {}", upcast.join(", "))
            };
            format!(
                "{}; temporarily impose at least {levels} exhaustion level(s){upcast}; the ending save ignores exhaustion's disadvantage, and exhaustion gained during the curse remains after it ends",
                condition_spell_effect_preview(
                    condition,
                    *rounds,
                    Some(ends_on_save),
                    *save_timing,
                    None,
                    &[],
                    false,
                )
            )
        }
        SpellEffect::ApplyConditionOnSaveFailureBy {
            minimum_failure_by,
            effect,
        } => format!(
            "If the target fails its save by {minimum_failure_by} or more: {}",
            spell_effect_preview(effect)
        ),
        SpellEffect::RemoveCondition { condition } => format!("Remove {condition}"),
        SpellEffect::RemoveOneCondition { .. } => {
            "Optionally remove one eligible condition from the target".to_owned()
        }
        SpellEffect::DispelSpell {
            automatic_spell_level,
            excludes_transfiguration,
            required_school,
            automatic_success_feature,
        } => dispel_spell_effect_preview(
            *automatic_spell_level,
            *excludes_transfiguration,
            required_school.as_deref(),
            automatic_success_feature.is_some(),
        ),
        SpellEffect::DispelAllSpells => {
            "End each ongoing spell on the target at or below this cast's level. Check separately for each higher-level spell.".to_owned()
        }
        SpellEffect::DispelSpellsByConditionTag { tag } => {
            format!("Dispel all active spells tagged {tag:?}")
        }
        SpellEffect::Knockback {
            base_feet,
            casting_modifier_multiplier,
            feet_per_spell_level_above_base,
            allow_held_object_target,
            contest_strength_modifier,
        } => {
            let preview = knockback_spell_effect_preview(
                *base_feet,
                *casting_modifier_multiplier,
                *feet_per_spell_level_above_base,
            );
            let preview = contest_strength_modifier.map_or(preview.clone(), |modifier| {
                format!(
                    "{preview}; Strength {modifier:+} contested by the opponent's Strength (Athletics); Advantage if the target is Medium or smaller; a win pushes it, a tie or loss leaves it in place"
                )
            });
            if *allow_held_object_target {
                format!("{preview}; can target a selected opponent-held object")
            } else {
                preview
            }
        }
        SpellEffect::PullTogether {
            base_feet_per_actor,
            feet_per_slot_above_base,
            mode,
        } => match mode {
            storyforge_core::PullMode::BothOrAvailable => format!(
                "Pull both combatants {base_feet_per_actor} ft toward each other; add {feet_per_slot_above_base} ft per actor per slot above the spell's base level"
            ),
            storyforge_core::PullMode::CasterOnly => format!(
                "Pull the caster {base_feet_per_actor} ft toward the target; add {feet_per_slot_above_base} ft per slot above the spell's base level"
            ),
        },
        SpellEffect::DropHeldObject {
            base_distance_feet,
            distance_feet_per_slot_above_base,
        } => format!(
            "Drop one held object {base_distance_feet} ft away in a random direction; add {distance_feet_per_slot_above_base} ft per slot above the spell's base level"
        ),
        SpellEffect::ProtectHeldObjectAgainstDisarm { rounds } => format!(
            "Protect one held object: its holder has Advantage against nonmagical Disarm for {rounds} duel rounds"
        ),
        SpellEffect::InterruptHostileSpell {
            ability_check_dc_base,
            condition,
            rounds,
        } => format!(
            "Interrupt a verbal spell at or below the slot level; above that, check against DC {ability_check_dc_base} + spell level; apply {condition} for {rounds} round(s) when the source permits"
        ),
        SpellEffect::RestoreResource { resource, amount } => {
            format!("Restore {amount} of {resource}")
        }
        SpellEffect::SceneFlag { key, value, add } => {
            if *add {
                format!("Add {value} to story flag `{key}`")
            } else {
                format!("Set story flag `{key}` to {value}")
            }
        }
        SpellEffect::PointWandNorth => "Point the wand north".to_owned(),
        SpellEffect::PriorIncantato => {
            "Reveal the recent spells cast by the currently used wand".to_owned()
        }
    }
}

pub(super) fn spell_effect_contains_held_object_drop(effect: &SpellEffect) -> bool {
    match effect {
        SpellEffect::DropHeldObject { .. } => true,
        SpellEffect::RangedSpellAttack { on_hit, .. } => {
            on_hit.iter().any(spell_effect_contains_held_object_drop)
        }
        SpellEffect::SavingThrow {
            on_success,
            on_failure,
            upcast,
            ..
        } => {
            on_success
                .iter()
                .chain(on_failure)
                .any(spell_effect_contains_held_object_drop)
                || upcast.iter().any(|step| {
                    step.additional_effects
                        .iter()
                        .any(spell_effect_contains_held_object_drop)
                })
        }
        SpellEffect::Area { effects, .. } => {
            effects.iter().any(spell_effect_contains_held_object_drop)
        }
        SpellEffect::ApplyConditionOnSaveFailureBy { effect, .. } => {
            spell_effect_contains_held_object_drop(effect)
        }
        _ => false,
    }
}

pub(super) fn spell_effect_requires_held_object_target(effect: &SpellEffect) -> bool {
    match effect {
        SpellEffect::DropHeldObject { .. }
        | SpellEffect::ProtectHeldObjectAgainstDisarm { .. }
        | SpellEffect::Knockback {
            allow_held_object_target: true,
            ..
        } => true,
        SpellEffect::RangedSpellAttack { on_hit, .. } => {
            on_hit.iter().any(spell_effect_requires_held_object_target)
        }
        SpellEffect::SavingThrow {
            on_success,
            on_failure,
            upcast,
            ..
        } => {
            on_success
                .iter()
                .chain(on_failure)
                .any(spell_effect_requires_held_object_target)
                || upcast.iter().any(|step| {
                    step.additional_effects
                        .iter()
                        .any(spell_effect_requires_held_object_target)
                })
        }
        SpellEffect::Area { effects, .. } => {
            effects.iter().any(spell_effect_requires_held_object_target)
        }
        SpellEffect::ApplyConditionOnSaveFailureBy { effect, .. } => {
            spell_effect_requires_held_object_target(effect)
        }
        _ => false,
    }
}

pub(super) fn spell_effect_allows_optional_held_object_target(effect: &SpellEffect) -> bool {
    match effect {
        SpellEffect::Knockback {
            allow_held_object_target: true,
            ..
        } => true,
        SpellEffect::RangedSpellAttack { on_hit, .. } => on_hit
            .iter()
            .any(spell_effect_allows_optional_held_object_target),
        SpellEffect::SavingThrow {
            on_success,
            on_failure,
            upcast,
            ..
        } => {
            on_success
                .iter()
                .chain(on_failure)
                .any(spell_effect_allows_optional_held_object_target)
                || upcast.iter().any(|step| {
                    step.additional_effects
                        .iter()
                        .any(spell_effect_allows_optional_held_object_target)
                })
        }
        SpellEffect::Area { effects, .. } => effects
            .iter()
            .any(spell_effect_allows_optional_held_object_target),
        SpellEffect::ApplyConditionOnSaveFailureBy { effect, .. } => {
            spell_effect_allows_optional_held_object_target(effect)
        }
        _ => false,
    }
}

pub(super) fn spell_effect_drop_distance(effect: &SpellEffect) -> Option<(u16, u16)> {
    match effect {
        SpellEffect::DropHeldObject {
            base_distance_feet,
            distance_feet_per_slot_above_base,
        } => Some((*base_distance_feet, *distance_feet_per_slot_above_base)),
        SpellEffect::RangedSpellAttack { on_hit, .. } => {
            on_hit.iter().find_map(spell_effect_drop_distance)
        }
        _ => None,
    }
}

pub(super) fn knockback_spell_effect_preview(
    base_feet: u16,
    casting_modifier_multiplier: u8,
    feet_per_spell_level_above_base: u16,
) -> String {
    let base = format!(
        "Push the duel opponent {base_feet} ft + {casting_modifier_multiplier} ft × spellcasting modifier"
    );
    if feet_per_spell_level_above_base == 0 {
        base
    } else {
        format!("{base}; add {feet_per_spell_level_above_base} ft per spell level above base")
    }
}

pub(super) fn area_spell_effect_preview(
    radius_feet: u16,
    push_non_center_on_failure_feet: Option<u16>,
    effects: &[SpellEffect],
) -> String {
    format!(
        "Choose a combatant as the center of a {radius_feet}-ft radius; each modeled creature in the area saves separately against one shared damage roll{}: {}",
        push_non_center_on_failure_feet.map_or_else(String::new, |feet| format!(
            "; a failed save pushes non-center creatures {feet} ft away"
        )),
        effects
            .iter()
            .map(spell_effect_preview)
            .collect::<Vec<_>>()
            .join(", ")
    )
}

pub(super) fn dispel_spell_effect_preview(
    automatic_spell_level: u8,
    excludes_transfiguration: bool,
    required_school: Option<&str>,
    may_guarantee_success: bool,
) -> String {
    format!(
        "End one active spell of level {automatic_spell_level} or lower automatically; higher spells require a spellcasting check{}{}",
        if let Some(school) = required_school {
            format!(" (only {school})")
        } else if excludes_transfiguration {
            " (Transfiguration excluded)".to_owned()
        } else {
            String::new()
        },
        if may_guarantee_success {
            "; a configured character feature may guarantee success".to_owned()
        } else {
            String::new()
        }
    )
}

pub(super) fn saving_throw_spell_effect_preview(
    ability: &ContentId,
    on_success: &[SpellEffect],
    on_failure: &[SpellEffect],
    half_damage_on_success: bool,
) -> String {
    let ability = ability
        .as_str()
        .rsplit('.')
        .next()
        .unwrap_or(ability.as_str());
    let success = on_success
        .iter()
        .map(|effect| saving_throw_success_effect_preview(effect, half_damage_on_success))
        .collect::<Vec<_>>()
        .join(", ");
    let failure = on_failure
        .iter()
        .map(spell_effect_preview)
        .collect::<Vec<_>>()
        .join(", ");
    let success = if success.is_empty() {
        "no effect".to_owned()
    } else {
        success
    };
    let failure = if failure.is_empty() {
        "no effect".to_owned()
    } else {
        failure
    };
    format!(
        "Target makes a {ability} save against spell save DC; on failure: {failure}; on success: {success}"
    )
}

pub(super) fn saving_throw_success_effect_preview(
    effect: &SpellEffect,
    half_damage: bool,
) -> String {
    if !half_damage {
        return spell_effect_preview(effect);
    }
    match effect {
        SpellEffect::Damage {
            dice, damage_type, ..
        } => format!("Half of {} {damage_type} damage", dice_expression(dice)),
        SpellEffect::CastingAbilityDamage { .. } => {
            let damage = spell_effect_preview(effect);
            format!(
                "Half of ({})",
                damage.strip_prefix("Deal ").unwrap_or(&damage)
            )
        }
        SpellEffect::ApplyCondition {
            condition,
            rounds,
            ends_on_save,
            save_timing,
            damage_at_target_turn_end,
            target_duration_overrides,
        } => condition_spell_effect_preview(
            condition,
            *rounds,
            ends_on_save.as_ref(),
            *save_timing,
            damage_at_target_turn_end.as_ref(),
            target_duration_overrides,
            true,
        ),
        _ => spell_effect_preview(effect),
    }
}

pub(super) fn damage_spell_effect_preview(
    dice: &[DiceGroup],
    damage_type: &ContentId,
    double_damage_to_magic_resistance: bool,
) -> String {
    let vulnerability = if double_damage_to_magic_resistance {
        "; double this damage against opponents with magical resistance"
    } else {
        ""
    };
    format!(
        "Deal {} {damage_type} damage{vulnerability}",
        dice_expression(dice)
    )
}

pub(super) fn spell_effect_preview_with_catalog(
    effect: &SpellEffect,
    ruleset_catalog: &storyforge_core::RulesetCatalog,
) -> String {
    match effect {
        SpellEffect::ConditionalConditionByTargetHitPoints {
            target_hit_points_at_most,
            at_or_below,
            above,
        } => format!(
            "If the target has {target_hit_points_at_most} HP or fewer: {}; if it has more: {}",
            spell_effect_preview_with_catalog(at_or_below, ruleset_catalog),
            spell_effect_preview_with_catalog(above, ruleset_catalog)
        ),
        SpellEffect::ApplyCondition { condition, .. } => {
            let preview = spell_effect_preview(effect);
            let Some(title) = ruleset_catalog
                .conditions
                .iter()
                .find(|definition| &definition.id == condition)
                .map(|definition| definition.title.as_str())
            else {
                return preview;
            };
            preview.replace(condition.as_str(), title)
        }
        _ => spell_effect_preview(effect),
    }
}

pub(super) fn condition_spell_effect_preview(
    condition: &ContentId,
    rounds: u16,
    ends_on_save: Option<&ContentId>,
    save_timing: storyforge_core::ConditionSaveTiming,
    damage_at_target_turn_end: Option<&storyforge_core::SpellDelayedDamage>,
    target_duration_overrides: &[storyforge_core::SpellConditionDurationOverride],
    half_delayed_damage: bool,
) -> String {
    use std::fmt::Write as _;

    let ending = ends_on_save.map_or_else(String::new, |ability| {
        let ability = ability.as_str().rsplit('.').next().unwrap_or(ability.as_str());
        let turn_phase = match save_timing {
            storyforge_core::ConditionSaveTiming::StartOfTurn => "start",
            storyforge_core::ConditionSaveTiming::EndOfTurn => "end",
            storyforge_core::ConditionSaveTiming::SpendAction => "by spending an action",
        };
        if save_timing == storyforge_core::ConditionSaveTiming::SpendAction {
            format!("; the target can end it with a {ability} save against spell save DC {turn_phase}")
        } else {
            format!(
                "; the target can end it with a {ability} save against spell save DC at the {turn_phase} of its turn"
            )
        }
    });
    let delayed_damage = damage_at_target_turn_end.map_or_else(String::new, |damage| {
        let damage_type = damage
            .damage_type
            .as_str()
            .rsplit('.')
            .next()
            .unwrap_or(damage.damage_type.as_str());
        let amount = dice_expression(&damage.dice);
        let amount = if half_delayed_damage {
            format!("half of {amount}")
        } else {
            amount
        };
        format!("; deal {amount} {damage_type} damage at the end of the target's next turn")
    });
    let mut target_durations = String::new();
    for duration in target_duration_overrides {
        let target = match duration.target_kind {
            storyforge_core::DuelCreatureKind::Living => "beings",
            storyforge_core::DuelCreatureKind::Humanoid => "humanoids",
            storyforge_core::DuelCreatureKind::Beast => "beasts",
            storyforge_core::DuelCreatureKind::Undead => "undead targets",
            storyforge_core::DuelCreatureKind::Construct => "constructs",
            storyforge_core::DuelCreatureKind::Ooze => "oozes",
            storyforge_core::DuelCreatureKind::Boggart => "boggarts",
        };
        write!(
            target_durations,
            "; against {target}: {} rounds",
            duration.rounds
        )
        .expect("writing to a String cannot fail");
    }
    // Save-ended effects use the largest round count as a storage sentinel;
    // presenting it as a literal duration would mislead the player.
    let duration = if rounds == u16::MAX && ends_on_save.is_some() {
        String::new()
    } else {
        format!(" for {rounds} rounds")
    };
    format!("Apply {condition}{duration}{ending}{delayed_damage}{target_durations}")
}

pub(super) fn casting_ability_healing_preview(
    dice: &[DiceGroup],
    ability_modifier_multiplier: u8,
    target_hp_at_most_percent: Option<u8>,
) -> String {
    let modifier_description = match ability_modifier_multiplier {
        1 => "casting ability modifier".to_owned(),
        2 => "twice the casting ability modifier".to_owned(),
        multiplier => format!("{multiplier} times the casting ability modifier"),
    };
    let healing = if dice.is_empty() {
        modifier_description
    } else if ability_modifier_multiplier == 1 {
        format!("{} + casting ability modifier", dice_expression(dice))
    } else {
        format!("{} + {modifier_description}", dice_expression(dice))
    };
    let threshold = target_hp_at_most_percent.map_or_else(String::new, |percent| {
        format!("; target must have at most {percent}% of max HP")
    });
    format!("Restore {healing} hit points{threshold}")
}

pub(super) fn dice_expression(dice: &[DiceGroup]) -> String {
    dice.iter()
        .map(|group| format!("{}d{}", group.count, group.sides))
        .collect::<Vec<_>>()
        .join(" + ")
}
