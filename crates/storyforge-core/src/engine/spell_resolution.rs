//! Applies targeted spell effects in order to a projected state.

use super::{
    Cell, ChaCha8Rng, CombatTarget, DiceRoll, GameState, SpellCastSource, SpellEffect,
    SpellEffectApplication, SpellEffectResolutionContext, SpellSavingThrow,
    TargetedSpellEffectsContext, active_spell_attack_ward, apply_spell_effect_application,
    attack_hits, auxiliary_spell_effect_rolls, break_sustaining_effects_on_cast,
    combat_attack_roll_mode, foresight_combat, player_spell_effects,
    ranged_spell_target_armor_class, resolve_area_spell_effect, resolve_combat_area_creation,
    resolve_hit_point_budget_area_condition, resolve_saving_throw,
    resolve_spell_effect_application, spell_attack_modifier_for_cast, spell_attack_on_hit_effects,
    spell_damage_feature_dice, spend_next_attack_conditions_at_target,
};

#[expect(
    clippy::too_many_lines,
    reason = "the resolver applies every targeted spell effect in one ordered projection"
)]
pub(super) fn apply_targeted_spell_effects(
    state: &GameState,
    context: &TargetedSpellEffectsContext<'_>,
    rng: &mut ChaCha8Rng,
) -> Result<(GameState, Vec<SpellEffectApplication>, Vec<DiceRoll>), String> {
    let mut projected_state = state.clone();
    if let Some(magic_rules) = context.magic_rules {
        break_sustaining_effects_on_cast(
            &mut projected_state,
            context.ruleset_catalog,
            &context.resolution.spell,
            context.resolution.slot_level,
        );
        let character = projected_state.character.as_mut().ok_or_else(|| {
            "targeted spellcasting requires an installed ruleset-aware character".to_owned()
        })?;
        magic_rules
            .apply_events(
                &mut character.spellcasting,
                context.magic_events,
                &context.ruleset_catalog.spells,
            )
            .map_err(|error| error.to_string())?;
    }
    let heightened_save_pending = Cell::new(context.resolution.heightened_first_save);
    let forceful_magic_bonus_dice =
        spell_damage_feature_dice(&projected_state, context.ruleset_catalog);
    let forceful_magic_bonus_pending = Cell::new(!forceful_magic_bonus_dice.is_empty());
    let resolution_context = SpellEffectResolutionContext {
        ruleset_catalog: context.ruleset_catalog,
        resolution: context.resolution,
        caster: CombatTarget::Player,
        target: context.target,
        save_dc_override: None,
        spell_attack_bonus_override: None,
        casting_ability_modifier_override: None,
        automatic_success_target: None,
        use_player_casting_features: true,
        heightened_target: context.target,
        heightened_save_pending: &heightened_save_pending,
        forceful_magic_bonus_dice: &forceful_magic_bonus_dice,
        forceful_magic_bonus_pending: &forceful_magic_bonus_pending,
        foresight_roll: context.foresight_roll,
        condition_to_remove: context.condition_to_remove,
        held_object_target: context.held_object_target,
        object_drop_direction: context.object_drop_direction,
    };
    let mut applications = Vec::with_capacity(context.resolution.effects.len());
    let mut dice_rolls = Vec::new();
    for effect in player_spell_effects(state, context.ruleset_catalog, &context.resolution.effects)
    {
        let foresight_pending = context
            .foresight_roll
            .is_some_and(|cell| cell.get().is_some());
        let (application, mut rolls) = match effect {
            SpellEffect::RangedSpellAttack {
                on_hit,
                on_miss,
                half_damage_on_miss,
                ..
            } => resolve_ranged_spell_attack(
                &projected_state,
                &resolution_context,
                on_hit,
                on_miss,
                *half_damage_on_miss,
                rng,
            )?,
            SpellEffect::SavingThrow {
                ability,
                on_success,
                on_failure,
                half_damage_on_success,
                ..
            } => resolve_saving_throw(
                &projected_state,
                &resolution_context,
                SpellSavingThrow {
                    ability,
                    on_success,
                    on_failure,
                    half_damage_on_success: *half_damage_on_success,
                    shared_damage_rolls: None,
                    shared_damage_bonus_dice: None,
                },
                rng,
            )?,
            SpellEffect::Area {
                radius_feet,
                effects,
                push_non_center_on_failure_feet,
                ..
            } => resolve_area_spell_effect(
                &projected_state,
                &resolution_context,
                *radius_feet,
                *push_non_center_on_failure_feet,
                context.area_center_feet_from_player,
                effects,
                rng,
            )?,
            SpellEffect::CreateCombatArea { .. } => (
                resolve_combat_area_creation(
                    &projected_state,
                    &resolution_context,
                    effect,
                    context.area_center_feet_from_player,
                )?,
                Vec::new(),
            ),
            SpellEffect::HitPointBudgetAreaCondition { .. } => {
                resolve_hit_point_budget_area_condition(
                    &projected_state,
                    &resolution_context,
                    effect,
                    rng,
                )?
            }
            _ => {
                let (application, roll) = resolve_spell_effect_application(
                    &projected_state,
                    &resolution_context,
                    effect,
                    false,
                    rng,
                )?;
                let mut rolls: Vec<_> = roll.into_iter().collect();
                rolls.extend(auxiliary_spell_effect_rolls(&application));
                (application, rolls)
            }
        };
        dice_rolls.append(&mut rolls);
        apply_spell_effect_application(
            &mut projected_state,
            context.ruleset_catalog,
            context.target,
            effect,
            &application,
            false,
            SpellCastSource {
                spell: &context.resolution.spell,
                caster: CombatTarget::Player,
                level: context.resolution.effective_spell_level(),
                slot_level: context.resolution.slot_level,
                resistant_level: context.resolution.resistant_spell_level(),
                save_dc_override: None,
                spell_attack_bonus_override: None,
                casting_ability_modifier_override: None,
                automatic_success_target: None,
                use_player_casting_features: true,
                foresight_roll_used: foresight_pending
                    && context
                        .foresight_roll
                        .is_some_and(|cell| cell.get().is_none()),
            },
        )?;
        applications.push(application);
    }
    Ok((projected_state, applications, dice_rolls))
}

#[expect(
    clippy::too_many_lines,
    reason = "the resolver keeps attack rolls and ordered on-hit applications together"
)]
pub(super) fn resolve_ranged_spell_attack(
    state: &GameState,
    context: &SpellEffectResolutionContext<'_>,
    on_hit: &[SpellEffect],
    on_miss: &[SpellEffect],
    half_damage_on_miss: bool,
    rng: &mut ChaCha8Rng,
) -> Result<(SpellEffectApplication, Vec<DiceRoll>), String> {
    if !context.use_player_casting_features
        && let Some((condition, proficiency_bonus)) = active_spell_attack_ward(
            state,
            context.ruleset_catalog,
            context.target,
            context.resolution.effective_spell_level(),
        )?
    {
        return Ok((
            SpellEffectApplication::SpellAttackWardPrevented {
                target: context.target,
                condition,
                spell_level: context.resolution.effective_spell_level(),
                proficiency_bonus,
            },
            Vec::new(),
        ));
    }

    let attacker = if context.spell_attack_bonus_override.is_some() {
        CombatTarget::Enemy
    } else {
        CombatTarget::Player
    };
    let modifier = spell_attack_modifier_for_cast(
        state,
        context.ruleset_catalog,
        context.spell_attack_bonus_override,
        attacker,
    )?;
    let mode = combat_attack_roll_mode(
        state,
        state.combat.as_ref(),
        attacker,
        context.target,
        context.ruleset_catalog,
    );
    let spell_name = context
        .ruleset_catalog
        .spells
        .iter()
        .find(|spell| spell.id == context.resolution.spell)
        .map_or_else(
            || context.resolution.spell.to_string(),
            |spell| spell.title.clone(),
        );
    let foresight = if context.use_player_casting_features && context.target != CombatTarget::Player
    {
        context.foresight_roll.and_then(Cell::take)
    } else {
        None
    };
    let (roll, _) = foresight_combat::roll(
        rng,
        &format!("{spell_name} attack"),
        modifier,
        mode,
        foresight,
    )
    .ok_or_else(|| "the spell attack dice could not be rolled".to_owned())?;
    let target_ac = ranged_spell_target_armor_class(
        state,
        context.ruleset_catalog,
        context.target,
        context.use_player_casting_features,
    )?;
    let hit = attack_hits(&roll, target_ac);
    let mut dice_rolls = vec![roll.clone()];
    let mut on_hit_applications = Vec::new();
    let mut on_miss_applications = Vec::new();
    if hit {
        let mut projected_state = state.clone();
        spend_next_attack_conditions_at_target(
            &mut projected_state,
            context.ruleset_catalog,
            attacker,
            context.target,
        );
        let on_hit_effects = spell_attack_on_hit_effects(on_hit, &roll);
        on_hit_applications.reserve(on_hit_effects.len());
        for effect in &on_hit_effects {
            let (application, mut effect_rolls) = if let SpellEffect::SavingThrow {
                ability,
                on_success,
                on_failure,
                half_damage_on_success,
                ..
            } = effect
            {
                resolve_saving_throw(
                    &projected_state,
                    context,
                    SpellSavingThrow {
                        ability,
                        on_success,
                        on_failure,
                        half_damage_on_success: *half_damage_on_success,
                        shared_damage_rolls: None,
                        shared_damage_bonus_dice: None,
                    },
                    rng,
                )?
            } else {
                let (application, roll) = resolve_spell_effect_application(
                    &projected_state,
                    context,
                    effect,
                    false,
                    rng,
                )?;
                let mut rolls: Vec<_> = roll.into_iter().collect();
                rolls.extend(auxiliary_spell_effect_rolls(&application));
                (application, rolls)
            };
            dice_rolls.append(&mut effect_rolls);
            apply_spell_effect_application(
                &mut projected_state,
                context.ruleset_catalog,
                context.target,
                effect,
                &application,
                false,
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
            on_hit_applications.push(application);
        }
    } else {
        on_miss_applications.reserve(on_miss.len());
        let mut projected_state = state.clone();
        for effect in on_miss {
            let (application, roll) = resolve_spell_effect_application(
                &projected_state,
                context,
                effect,
                half_damage_on_miss,
                rng,
            )?;
            if let Some(roll) = roll {
                dice_rolls.push(roll);
            }
            dice_rolls.extend(auxiliary_spell_effect_rolls(&application));
            apply_spell_effect_application(
                &mut projected_state,
                context.ruleset_catalog,
                context.target,
                effect,
                &application,
                half_damage_on_miss,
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
            on_miss_applications.push(application);
        }
    }
    Ok((
        SpellEffectApplication::RangedSpellAttack {
            roll,
            target_ac,
            hit,
            on_hit: on_hit_applications,
            on_miss: on_miss_applications,
        },
        dice_rolls,
    ))
}
