//! Resolve hostile spell casting and deflection.

use super::{
    Cell, ChaCha8Rng, CombatTarget, DiceRoll, GameEvent, GameState, RulesetCatalog,
    SpellCastResolution, SpellCastSource, SpellEffect, SpellEffectApplication,
    SpellEffectResolutionContext, SpellSavingThrow, apply_spell_effect_application,
    area_affected_targets, auxiliary_spell_effect_rolls, condition_resistance_for_cast,
    consume_hostile_spellcasting_penalty, delayed_action_spell_minimum, resolve_area_spell_effect,
    resolve_ranged_spell_attack, resolve_saving_throw, resolve_spell_effect_application,
    rng_from_state, roll_attack_with_mode, spell_deflection_options,
    validate_hostile_spellcasting_save,
};

pub(super) fn hostile_spell_was_used_in_current_duel(state: &GameState) -> bool {
    for event in state.event_log.iter().rev() {
        match event {
            GameEvent::CombatStarted { .. } => return false,
            GameEvent::CombatHostileSpellCast(_)
            | GameEvent::CombatHostileSpellDeflected(_)
            | GameEvent::CombatHostileSpellCastingChecked { delayed: true, .. }
            | GameEvent::CombatCounterResolved { success: true, .. } => {
                return true;
            }
            _ => {}
        }
    }
    false
}

pub(super) fn completing_hostile_delayed_spell(
    state: &GameState,
    action: &crate::DuelHostileSpellAction,
) -> bool {
    state.combat.as_ref().is_some_and(|combat| {
        combat
            .pending_hostile_delayed_spell
            .as_ref()
            .is_some_and(|pending| {
                pending.ready_on_round == combat.round && pending.action == *action
            })
    })
}

pub(super) fn apply_hostile_spell_casting_check(
    state: &mut GameState,
    action: &crate::DuelHostileSpellAction,
    roll: &DiceRoll,
    casting_save: Option<&crate::HostileSpellcastingSave>,
    delayed: bool,
    ruleset: &RulesetCatalog,
) -> Result<(), String> {
    let combat = state
        .combat
        .as_ref()
        .ok_or_else(|| "there is no active duel".to_owned())?;
    let minimum = delayed_action_spell_minimum(combat, ruleset, CombatTarget::Enemy)
        .ok_or_else(|| "no condition delays the enemy's action spells".to_owned())?;
    let spell = ruleset
        .spells
        .iter()
        .find(|spell| spell.id == action.spell)
        .ok_or_else(|| "the hostile spell is missing".to_owned())?;
    if combat.outcome.is_some()
        || spell.casting.time != crate::SpellCastingTime::Action
        || hostile_spell_was_used_in_current_duel(state)
        || hostile_spell_cast_resolution(state, action, ruleset).is_err()
        || validate_hostile_spellcasting_save(state, action, casting_save, ruleset)? == Some(false)
    {
        return Err("the hostile spell cannot make a casting delay check".to_owned());
    }
    let expected = roll_attack_with_mode(
        &mut rng_from_state(state),
        "Spell casting delay",
        0,
        crate::RollMode::Normal,
    );
    if expected.as_ref() != Some(roll) || (roll.total >= i16::from(minimum)) != delayed {
        return Err("the hostile spell casting delay roll is invalid".to_owned());
    }
    let ready_on_round = combat.round.saturating_add(1);
    if delayed {
        consume_hostile_spellcasting_penalty(state, casting_save);
        if let Some(combat) = state.combat.as_mut() {
            combat.pending_hostile_delayed_spell =
                Some(Box::new(crate::PendingHostileDelayedSpell {
                    action: action.clone(),
                    ready_on_round,
                }));
        }
    }
    state.rng_counter = state
        .rng_counter
        .saturating_add(u64::try_from(roll.dice.len()).unwrap_or(u64::MAX));
    Ok(())
}

pub(super) fn resolve_hostile_spell_cast(
    state: &GameState,
    action: &crate::DuelHostileSpellAction,
    casting_save: Option<&crate::HostileSpellcastingSave>,
    ruleset_catalog: &RulesetCatalog,
    rng: &mut ChaCha8Rng,
) -> Result<(GameEvent, Vec<DiceRoll>), String> {
    if casting_save.is_some_and(|save| !save.success) {
        return Ok((
            GameEvent::CombatHostileSpellCast(Box::new(crate::HostileSpellCast {
                action: action.clone(),
                casting_save: casting_save.cloned(),
                applications: Vec::new(),
                condition_resistance: None,
            })),
            Vec::new(),
        ));
    }
    let resolution = hostile_spell_cast_resolution(state, action, ruleset_catalog)?;
    let mut cast_state = state.clone();
    consume_hostile_spellcasting_penalty(&mut cast_state, casting_save);
    let (applications, rolls) = resolve_hostile_spell_applications(
        &cast_state,
        action,
        &resolution,
        CombatTarget::Player,
        None,
        ruleset_catalog,
        rng,
    )?;
    Ok((
        GameEvent::CombatHostileSpellCast(Box::new(crate::HostileSpellCast {
            action: action.clone(),
            casting_save: casting_save.cloned(),
            condition_resistance: condition_resistance_for_cast(
                state,
                ruleset_catalog,
                &action.spell,
                &applications,
            ),
            applications,
        })),
        rolls,
    ))
}

pub(super) fn hostile_spell_cast_resolution(
    state: &GameState,
    action: &crate::DuelHostileSpellAction,
    ruleset_catalog: &RulesetCatalog,
) -> Result<SpellCastResolution, String> {
    if !action.has_valid_setup() {
        return Err("the hostile spell action has invalid encounter facts".to_owned());
    }
    let combat = state
        .combat
        .as_ref()
        .ok_or_else(|| "hostile spell casting requires an active duel".to_owned())?;
    if combat.setup.enemy_spell_action.as_deref() != Some(action) {
        return Err("hostile spell action does not match the active encounter".to_owned());
    }
    let spell = ruleset_catalog
        .spells
        .iter()
        .find(|spell| spell.id == action.spell)
        .ok_or_else(|| {
            format!(
                "hostile spell {} is missing from the active ruleset",
                action.spell
            )
        })?;
    let effects =
        crate::spell_effects_for_cast_level(spell, action.cast_level, action.caster_level)
            .map_err(|error| format!("hostile spell cast plan is invalid: {error}"))?;
    if !crate::hostile_spell_effects_supported_with_caster_stats(
        &effects,
        action.spell_attack_bonus,
        action.spellcasting_ability_modifier,
    ) {
        return Err(format!(
            "hostile spell `{}` uses effects that need unmodeled opponent casting statistics",
            action.spell
        ));
    }
    let area = effects.iter().find_map(|effect| match effect {
        SpellEffect::Area { radius_feet, .. } => Some(*radius_feet),
        _ => None,
    });
    if let Some(radius) = area {
        if !action.directly_targeted.is_empty() {
            return Err("hostile area spells cannot also define direct targets".to_owned());
        }
        let expected_area_targets =
            area_affected_targets(state, CombatTarget::Player, radius, None)?;
        if action.area_targets != expected_area_targets {
            return Err("hostile spell area membership does not match duel geometry".to_owned());
        }
    } else if action.directly_targeted != [CombatTarget::Player] || !action.area_targets.is_empty()
    {
        return Err("hostile single-target spells must directly target the player".to_owned());
    }

    Ok(SpellCastResolution {
        spell: action.spell.clone(),
        slot_level: (spell.level > 0).then_some(action.cast_level),
        character_level: action.caster_level,
        free_cast_resource: None,
        metamagic_options: Vec::new(),
        sorcery_point_resource: None,
        sorcery_points_spent: 0,
        fierce_spell_level_increase: 0,
        resistant_spell_level_increase: 0,
        automatic_spell_level_increase: 0,
        heightened_first_save: false,
        quickened_spell: false,
        quickened_spell_action_cantrip_only: true,
        prior_incantato_reveal: None,
        effects,
    })
}

pub(super) fn hostile_spell_cast_source<'a>(
    resolution: &'a SpellCastResolution,
    action: &crate::DuelHostileSpellAction,
    automatic_success_target: Option<CombatTarget>,
) -> SpellCastSource<'a> {
    SpellCastSource {
        spell: &resolution.spell,
        caster: CombatTarget::Enemy,
        level: resolution.effective_spell_level(),
        slot_level: resolution.slot_level,
        resistant_level: resolution.resistant_spell_level(),
        save_dc_override: Some(action.save_dc),
        spell_attack_bonus_override: action.spell_attack_bonus.map(i16::from),
        casting_ability_modifier_override: action.spellcasting_ability_modifier.map(i16::from),
        automatic_success_target,
        use_player_casting_features: false,
        foresight_roll_used: false,
    }
}

pub(super) fn resolve_hostile_spell_applications(
    state: &GameState,
    action: &crate::DuelHostileSpellAction,
    resolution: &SpellCastResolution,
    resolution_target: CombatTarget,
    automatic_success_target: Option<CombatTarget>,
    ruleset_catalog: &RulesetCatalog,
    rng: &mut ChaCha8Rng,
) -> Result<(Vec<SpellEffectApplication>, Vec<DiceRoll>), String> {
    let spell_level = ruleset_catalog
        .spells
        .iter()
        .find(|spell| spell.id == resolution.spell)
        .map(|spell| spell.level)
        .ok_or_else(|| "the hostile spell is missing from its ruleset".to_owned())?;
    if state.combat.as_ref().is_some_and(|combat| {
        combat.barrier_blocks_effect_from(CombatTarget::Enemy, resolution_target, Some(spell_level))
    }) {
        return Ok((Vec::new(), Vec::new()));
    }
    let heightened_save_pending = Cell::new(false);
    let forceful_magic_bonus_dice: Vec<crate::DiceGroup> = Vec::new();
    let forceful_magic_bonus_pending = Cell::new(false);
    let context = SpellEffectResolutionContext {
        ruleset_catalog,
        resolution,
        caster: CombatTarget::Enemy,
        target: resolution_target,
        save_dc_override: Some(action.save_dc),
        spell_attack_bonus_override: action.spell_attack_bonus.map(i16::from),
        casting_ability_modifier_override: action.spellcasting_ability_modifier.map(i16::from),
        automatic_success_target,
        use_player_casting_features: false,
        heightened_target: resolution_target,
        heightened_save_pending: &heightened_save_pending,
        forceful_magic_bonus_dice: &forceful_magic_bonus_dice,
        forceful_magic_bonus_pending: &forceful_magic_bonus_pending,
        foresight_roll: None,
        condition_to_remove: None,
        held_object_target: None,
        object_drop_direction: None,
    };
    let cast_source = hostile_spell_cast_source(resolution, action, automatic_success_target);
    let mut projected = state.clone();
    let mut applications = Vec::with_capacity(resolution.effects.len());
    let mut rolls = Vec::new();
    for effect in &resolution.effects {
        let (application, mut effect_rolls) =
            resolve_hostile_spell_effect(&projected, &context, effect, rng)?;
        rolls.append(&mut effect_rolls);
        apply_spell_effect_application(
            &mut projected,
            ruleset_catalog,
            resolution_target,
            effect,
            &application,
            false,
            cast_source,
        )?;
        applications.push(application);
    }
    Ok((applications, rolls))
}

pub(super) fn resolve_hostile_spell_deflection(
    state: &GameState,
    redirect_target: Option<CombatTarget>,
    ruleset_catalog: &RulesetCatalog,
    rng: &mut ChaCha8Rng,
) -> Result<(GameEvent, Vec<DiceRoll>), String> {
    let options = spell_deflection_options(state, ruleset_catalog)
        .ok_or_else(|| "Spell Deflection is not available for the pending spell".to_owned())?;
    if redirect_target.is_some_and(|target| !options.redirect_targets.contains(&target)) {
        return Err("the selected creature cannot receive this deflected spell".to_owned());
    }
    let pending = state
        .combat
        .as_ref()
        .and_then(|combat| combat.pending_enemy_spell.as_deref())
        .ok_or_else(|| "there is no pending hostile spell to deflect".to_owned())?;
    let casting_save_success = validate_hostile_spellcasting_save(
        state,
        &pending.action,
        pending.casting_save.as_ref(),
        ruleset_catalog,
    )?;
    if casting_save_success == Some(false) {
        return Err("a failed verbal-spell save cannot be deflected".to_owned());
    }
    let action = pending.action.clone();
    let casting_save = pending.casting_save.clone();
    let mut deflection_state = state.clone();
    consume_hostile_spellcasting_penalty(&mut deflection_state, casting_save.as_ref());
    let resolution = hostile_spell_cast_resolution(&deflection_state, &action, ruleset_catalog)?;
    let (applications, rolls) = if !options.has_saving_throw && redirect_target.is_none() {
        (Vec::new(), Vec::new())
    } else {
        resolve_hostile_spell_applications(
            &deflection_state,
            &action,
            &resolution,
            redirect_target.unwrap_or(CombatTarget::Player),
            Some(CombatTarget::Player),
            ruleset_catalog,
            rng,
        )?
    };
    let character = state
        .character
        .as_ref()
        .ok_or_else(|| "Spell Deflection requires an installed character".to_owned())?;
    let previous_points = *character
        .resources
        .get(&options.resource)
        .ok_or_else(|| "the Sorcery Point pool is unavailable".to_owned())?;
    let current_points = crate::CharacterResource {
        current: previous_points
            .current
            .checked_sub(i32::from(options.cost))
            .ok_or_else(|| "the Sorcery Point cost exceeds the available pool".to_owned())?,
        maximum: previous_points.maximum,
    };
    Ok((
        GameEvent::CombatHostileSpellDeflected(Box::new(crate::HostileSpellDeflection {
            action,
            casting_save,
            resource: options.resource,
            previous_points,
            current_points,
            redirect_target,
            applications,
        })),
        rolls,
    ))
}

pub(super) fn apply_hostile_spell_deflection_event(
    state: &mut GameState,
    deflection: &crate::HostileSpellDeflection,
    ruleset_catalog: &RulesetCatalog,
) -> Result<(), String> {
    if hostile_spell_was_used_in_current_duel(state)
        && !completing_hostile_delayed_spell(state, &deflection.action)
    {
        return Err("the encounter spell was already used in this duel".to_owned());
    }
    let options = spell_deflection_options(state, ruleset_catalog)
        .ok_or_else(|| "Spell Deflection is not available for the pending spell".to_owned())?;
    let pending = state
        .combat
        .as_ref()
        .and_then(|combat| combat.pending_enemy_spell.as_deref())
        .ok_or_else(|| "there is no pending hostile spell to deflect".to_owned())?;
    if pending.action != deflection.action
        || pending.casting_save != deflection.casting_save
        || deflection.resource != options.resource
        || deflection
            .redirect_target
            .is_some_and(|target| !options.redirect_targets.contains(&target))
    {
        return Err("the deflection does not match the pending spell options".to_owned());
    }
    if validate_hostile_spellcasting_save(
        state,
        &deflection.action,
        deflection.casting_save.as_ref(),
        ruleset_catalog,
    )? == Some(false)
    {
        return Err("a failed verbal-spell save cannot be deflected".to_owned());
    }
    let character = state
        .character
        .as_ref()
        .ok_or_else(|| "Spell Deflection requires an installed character".to_owned())?;
    let previous_points = character
        .resources
        .get(&options.resource)
        .copied()
        .ok_or_else(|| "the Sorcery Point pool is unavailable".to_owned())?;
    let current_points = crate::CharacterResource {
        current: previous_points
            .current
            .checked_sub(i32::from(options.cost))
            .ok_or_else(|| "the Sorcery Point cost exceeds the available pool".to_owned())?,
        maximum: previous_points.maximum,
    };
    if previous_points != deflection.previous_points || current_points != deflection.current_points
    {
        return Err("the deflection Sorcery Point snapshot is invalid".to_owned());
    }
    let resolution = hostile_spell_cast_resolution(state, &deflection.action, ruleset_catalog)?;
    let applies_spell_effects = options.has_saving_throw || deflection.redirect_target.is_some();
    if applies_spell_effects == deflection.applications.is_empty()
        || (applies_spell_effects && resolution.effects.len() != deflection.applications.len())
    {
        return Err("the deflection applications do not match the hostile spell".to_owned());
    }

    let mut projected = state.clone();
    consume_hostile_spellcasting_penalty(&mut projected, deflection.casting_save.as_ref());
    let projected_character = projected
        .character
        .as_mut()
        .ok_or_else(|| "Spell Deflection requires an installed character".to_owned())?;
    projected_character
        .resources
        .insert(options.resource, current_points);
    let target = deflection.redirect_target.unwrap_or(CombatTarget::Player);
    let source =
        hostile_spell_cast_source(&resolution, &deflection.action, Some(CombatTarget::Player));
    for (effect, application) in resolution.effects.iter().zip(&deflection.applications) {
        apply_spell_effect_application(
            &mut projected,
            ruleset_catalog,
            target,
            effect,
            application,
            false,
            source,
        )?;
    }
    let combat = projected
        .combat
        .as_mut()
        .ok_or_else(|| "the deflected spell lost its active duel".to_owned())?;
    combat.pending_enemy_spell = None;
    combat.pending_hostile_delayed_spell = None;
    combat.player_reaction_used = true;
    *state = projected;
    Ok(())
}

pub(super) fn resolve_hostile_spell_effect(
    state: &GameState,
    context: &SpellEffectResolutionContext<'_>,
    effect: &SpellEffect,
    rng: &mut ChaCha8Rng,
) -> Result<(SpellEffectApplication, Vec<DiceRoll>), String> {
    match effect {
        SpellEffect::RangedSpellAttack {
            on_hit,
            on_miss,
            half_damage_on_miss,
            ..
        } => {
            resolve_ranged_spell_attack(state, context, on_hit, on_miss, *half_damage_on_miss, rng)
        }
        SpellEffect::SavingThrow {
            ability,
            on_success,
            on_failure,
            half_damage_on_success,
            ..
        } => resolve_saving_throw(
            state,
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
        ),
        SpellEffect::Area {
            radius_feet,
            push_non_center_on_failure_feet,
            effects,
            ..
        } => resolve_area_spell_effect(
            state,
            context,
            *radius_feet,
            *push_non_center_on_failure_feet,
            None,
            effects,
            rng,
        ),
        _ => {
            let (application, roll) =
                resolve_spell_effect_application(state, context, effect, false, rng)?;
            let mut rolls = roll.into_iter().collect::<Vec<_>>();
            rolls.extend(auxiliary_spell_effect_rolls(&application));
            Ok((application, rolls))
        }
    }
}
