//! Resolve grapples, disarming, and related combat checks.

use super::{
    Ability, ChaCha8Rng, CombatCondition, CombatState, CombatTarget, ContentId, DiceGroup,
    DiceRoll, DiceRollRequest, DuelSetup, GameEvent, GameState, InventoryRules, RulesetCatalog,
    ability_modifier, active_character_features, apply_exhaustion_d20_penalty,
    apply_exhaustion_roll_mode, apply_save_disadvantage, armor_impairs_ability,
    condition_check_disadvantage, condition_has_tag, condition_prevents_actions,
    condition_skill_check_disadvantage, configured_ability_modifier, derive_current_character,
    duel_attack_cover, equipped_skill_disadvantage, exhaustion_effects_for_target,
    foresight_combat, player_has_condition_tag, proficient_ability_check_d20_floor, roll_dice,
    scene_check_advantage, scene_check_feature_modifier, scene_check_skill_modifier,
    within_melee_duel_range,
};

pub(super) fn combat_conditions(state: &GameState) -> &[CombatCondition] {
    state
        .combat
        .as_ref()
        .map_or(&[], |combat| combat.conditions.as_slice())
}

pub(super) fn grapple_condition_definition(
    ruleset: &RulesetCatalog,
) -> Option<&crate::ConditionDefinition> {
    ruleset.conditions.iter().find(|condition| {
        condition.tags.contains(&crate::ConditionTag::Grappled)
            && condition
                .tags
                .contains(&crate::ConditionTag::GrappleContest)
            && condition
                .tags
                .contains(&crate::ConditionTag::ActionRemovable)
            && condition
                .tags
                .contains(&crate::ConditionTag::UntilDispelled)
            && condition.action_escape_ability.is_some()
            && condition.movement_restriction == Some(crate::MovementRestriction::Stopped)
    })
}

pub(super) fn opponent_strength_or_dexterity_check<'a>(
    setup: &DuelSetup,
    ruleset: &'a RulesetCatalog,
) -> Option<(&'a crate::ContentId, i8)> {
    let strength = ruleset
        .abilities
        .iter()
        .find(|ability| ability.id.as_str() == "core.ability.strength")?;
    let dexterity = ruleset
        .abilities
        .iter()
        .find(|ability| ability.id.as_str() == "core.ability.dexterity")?;
    let strength_modifier = setup
        .enemy_ability_check_modifiers
        .get(&strength.id)
        .copied();
    let dexterity_modifier = setup
        .enemy_ability_check_modifiers
        .get(&dexterity.id)
        .copied();
    match (strength_modifier, dexterity_modifier) {
        (Some(strength_modifier), Some(dexterity_modifier))
            if dexterity_modifier > strength_modifier =>
        {
            Some((&dexterity.id, dexterity_modifier))
        }
        (Some(strength_modifier), _) => Some((&strength.id, strength_modifier)),
        (None, Some(dexterity_modifier)) => Some((&dexterity.id, dexterity_modifier)),
        (None, None) => None,
    }
}

pub(super) fn grapple_action_available(state: &GameState, ruleset: &RulesetCatalog) -> bool {
    let Some(combat) = state.combat.as_ref() else {
        return false;
    };
    let Some(opponent) = combat.setup.opponent else {
        return false;
    };
    let Ok(player_size) = state
        .character
        .as_ref()
        .map_or(Ok(crate::CreatureSize::Medium), |character| {
            crate::physical::character_size(character, ruleset)
        })
    else {
        return false;
    };
    combat.outcome.is_none()
        && combat.enemy_hp > 0
        && combat.pending_enemy_attack.is_none()
        && combat.pending_enemy_spell.is_none()
        && within_melee_duel_range(combat)
        && opponent
            .size
            .is_some_and(|size| size <= player_size.increased_by(1))
        && !combat.conditions.iter().any(|active| {
            active.target == CombatTarget::Enemy
                && active.rounds_remaining > 0
                && condition_has_tag(ruleset, &active.condition, crate::ConditionTag::Grappled)
        })
        && grapple_condition_definition(ruleset).is_some()
        && opponent_strength_or_dexterity_check(&combat.setup, ruleset).is_some()
        && state
            .player_character
            .as_ref()
            .is_some_and(|character| character.hp > 0)
        && !condition_prevents_actions(combat, CombatTarget::Player, ruleset)
}

pub(super) fn martial_grapple_available(state: &GameState, ruleset: &RulesetCatalog) -> bool {
    state.combat.as_ref().is_some_and(|combat| {
        !combat.bonus_action_used
            && !player_has_condition_tag(combat, ruleset, crate::ConditionTag::ActionOrBonusAction)
            && duel_attack_cover(combat, CombatTarget::Player, CombatTarget::Enemy)
                != crate::Cover::Full
    }) && grapple_action_available(state, ruleset)
        && active_character_features(state, ruleset)
            .flat_map(|feature| &feature.effects)
            .any(|effect| {
                matches!(
                    effect,
                    crate::AtomicEffect::GrantBonusGrappleAfterUnarmedHit
                )
            })
}

pub(super) fn owned_grapple<'a>(
    combat: &'a CombatState,
    ruleset: &RulesetCatalog,
) -> Option<&'a CombatCondition> {
    combat.conditions.iter().find(|active| {
        active.target == CombatTarget::Enemy
            && active.rounds_remaining > 0
            && active.source_spell.is_none()
            && condition_has_tag(
                ruleset,
                &active.condition,
                crate::ConditionTag::GrappleContest,
            )
    })
}

pub(super) fn grapple_pin_definition(
    ruleset: &RulesetCatalog,
) -> Option<&crate::ConditionDefinition> {
    ruleset.conditions.iter().find(|definition| {
        definition.tags.contains(&crate::ConditionTag::GrapplePin)
            && definition
                .tags
                .contains(&crate::ConditionTag::UntilDispelled)
            && definition.movement_restriction == Some(crate::MovementRestriction::Stopped)
            && definition.attack_rolls_against == Some(crate::RollMode::Advantage)
            && definition.attack_rolls_by == Some(crate::RollMode::Disadvantage)
    })
}

pub(super) fn martial_pin_available(state: &GameState, ruleset: &RulesetCatalog) -> bool {
    state.combat.as_ref().is_some_and(|combat| {
        combat.outcome.is_none()
            && combat.enemy_hp > 0
            && combat.pending_enemy_attack.is_none()
            && combat.pending_enemy_spell.is_none()
            && duel_attack_cover(combat, CombatTarget::Player, CombatTarget::Enemy)
                != crate::Cover::Full
            && owned_grapple(combat, ruleset).is_some()
            && !combat.conditions.iter().any(|active| {
                active.rounds_remaining > 0
                    && condition_has_tag(
                        ruleset,
                        &active.condition,
                        crate::ConditionTag::GrapplePin,
                    )
            })
            && !condition_prevents_actions(combat, CombatTarget::Player, ruleset)
    }) && state
        .player_character
        .as_ref()
        .is_some_and(|player| player.hp > 0)
        && grapple_pin_definition(ruleset).is_some()
        && state.combat.as_ref().is_some_and(|combat| {
            opponent_strength_or_dexterity_check(&combat.setup, ruleset).is_some()
        })
        && active_character_features(state, ruleset)
            .flat_map(|feature| &feature.effects)
            .any(|effect| matches!(effect, crate::AtomicEffect::GrantGrapplePin))
}

pub(super) fn martial_takedown_available(state: &GameState, ruleset: &RulesetCatalog) -> bool {
    state.combat.as_ref().is_some_and(|combat| {
        combat.outcome.is_none()
            && combat.enemy_hp > 0
            && combat.pending_enemy_attack.is_none()
            && combat.pending_enemy_spell.is_none()
            && duel_attack_cover(combat, CombatTarget::Player, CombatTarget::Enemy)
                != crate::Cover::Full
            && within_melee_duel_range(combat)
            && owned_grapple(combat, ruleset).is_some()
            && opponent_strength_or_dexterity_check(&combat.setup, ruleset).is_some()
            && !condition_prevents_actions(combat, CombatTarget::Player, ruleset)
    }) && state
        .player_character
        .as_ref()
        .is_some_and(|player| player.hp > 0)
        && prone_condition_definition(ruleset).is_some()
        && active_character_features(state, ruleset)
            .flat_map(|feature| &feature.effects)
            .any(|effect| matches!(effect, crate::AtomicEffect::GrantGrappleTakedown))
}

pub(super) fn prone_condition_definition(
    ruleset: &RulesetCatalog,
) -> Option<&crate::ConditionDefinition> {
    ruleset.conditions.iter().find(|definition| {
        definition.tags.contains(&crate::ConditionTag::Prone)
            && definition.action_escape_ability.is_none()
    })
}

pub(super) fn prone_condition_snapshot(
    previous: &[CombatCondition],
    definition: &crate::ConditionDefinition,
) -> Vec<CombatCondition> {
    let mut current = previous.to_vec();
    current.push(CombatCondition {
        appearance_description: None,
        target: CombatTarget::Enemy,
        condition: definition.id.clone(),
        source_spell: None,
        source_spell_level: None,
        concentration_slot_level: None,
        rounds_remaining: u16::MAX,
        ends_on_save: None,
        save_timing: crate::ConditionSaveTiming::default(),
        save_dc: None,
        pending_damage: None,
        sustained_cast: None,
    });
    current
}

pub(super) fn combat_check_event(roll: DiceRoll, foresight: Option<(usize, u8)>) -> GameEvent {
    if let Some((index, _)) = foresight {
        GameEvent::ForesightCombatRollUsed {
            index,
            roll: Box::new(roll),
        }
    } else {
        GameEvent::DiceRolled {
            roll: Box::new(roll),
        }
    }
}

pub(super) fn grapple_contest_rolls(
    state: &GameState,
    combat: &CombatState,
    ruleset: &RulesetCatalog,
    rng: &mut ChaCha8Rng,
    foresight: Option<(usize, u8)>,
    opponent_foresight: Option<(usize, u8)>,
) -> Result<(DiceRoll, DiceRoll, ContentId), String> {
    let (ability, modifier) = opponent_strength_or_dexterity_check(&combat.setup, ruleset)
        .ok_or_else(|| "the opponent has no authored grapple defense check".to_owned())?;
    let player = roll_player_strength_check(
        state,
        ruleset,
        rng,
        "Grapple: Strength (Athletics) check",
        crate::AbilityCheckTag::Grapple,
        foresight,
    )?;
    let exhaustion = exhaustion_effects_for_target(state, ruleset, CombatTarget::Enemy);
    let modifier = apply_exhaustion_d20_penalty(i16::from(modifier), exhaustion)?;
    let mode = apply_exhaustion_roll_mode(crate::RollMode::Normal, exhaustion, true);
    let opponent = foresight_combat::roll(
        rng,
        &format!("{} grapple defense", combat.setup.enemy_name),
        modifier,
        mode,
        opponent_foresight,
    )
    .map(|(roll, _)| roll)
    .ok_or_else(|| "the opponent's grapple defense could not be rolled".to_owned())?;
    Ok((player, opponent, ability.clone()))
}

pub(super) fn grapple_pin_snapshot(
    previous: &[CombatCondition],
    definition: &crate::ConditionDefinition,
) -> Vec<CombatCondition> {
    let mut current = previous.to_vec();
    for target in [CombatTarget::Player, CombatTarget::Enemy] {
        current.push(CombatCondition {
            appearance_description: None,
            target,
            condition: definition.id.clone(),
            source_spell: None,
            source_spell_level: None,
            concentration_slot_level: None,
            rounds_remaining: u16::MAX,
            ends_on_save: None,
            save_timing: crate::ConditionSaveTiming::default(),
            save_dc: None,
            pending_damage: None,
            sustained_cast: None,
        });
    }
    current
}

pub(super) fn clear_orphaned_grapple_pins(combat: &mut CombatState, ruleset: &RulesetCatalog) {
    if owned_grapple(combat, ruleset).is_none() {
        combat.conditions.retain(|active| {
            !condition_has_tag(ruleset, &active.condition, crate::ConditionTag::GrapplePin)
        });
    }
}

pub(super) fn disarm_action_available(
    state: &GameState,
    ruleset: &RulesetCatalog,
    object_index: u16,
) -> bool {
    let Some(combat) = state.combat.as_ref() else {
        return false;
    };
    combat.outcome.is_none()
        && combat.enemy_hp > 0
        && combat.pending_enemy_attack.is_none()
        && combat.pending_enemy_spell.is_none()
        && within_melee_duel_range(combat)
        && usize::from(object_index) < combat.enemy_held_objects.len()
        && opponent_strength_or_dexterity_check(&combat.setup, ruleset).is_some()
        && state
            .player_character
            .as_ref()
            .is_some_and(|character| character.hp > 0)
        && !condition_prevents_actions(combat, CombatTarget::Player, ruleset)
}

pub(super) fn inventory_with_duel_object(
    state: &GameState,
    object: &crate::HeldDuelObject,
    rules: &InventoryRules,
) -> Result<crate::Inventory, String> {
    let item = object
        .inventory_item
        .as_ref()
        .ok_or_else(|| "this object has no inventory item".to_owned())?;
    let profile = rules
        .get(item)
        .ok_or_else(|| "this object's inventory item is undefined".to_owned())?;
    let mut inventory = state.inventory.clone();
    if profile.stack_limit.is_some() {
        inventory
            .add_stack(item.clone(), 1, rules)
            .map_err(|error| error.to_string())?;
    } else {
        inventory
            .add_unique_item(
                item.clone(),
                None,
                crate::ItemQuality::Standard,
                None,
                rules,
            )
            .map_err(|error| error.to_string())?;
    }
    Ok(inventory)
}

pub(super) fn martial_disarm_available(
    state: &GameState,
    ruleset: &RulesetCatalog,
    inventory: &InventoryRules,
    object_index: u16,
    take: bool,
) -> bool {
    disarm_action_available(state, ruleset, object_index)
        && state.combat.as_ref().is_some_and(|combat| {
            duel_attack_cover(combat, CombatTarget::Player, CombatTarget::Enemy)
                != crate::Cover::Full
                && owned_grapple(combat, ruleset).is_some()
                && (!take
                    || combat
                        .enemy_held_objects
                        .get(usize::from(object_index))
                        .is_some_and(|object| {
                            inventory_with_duel_object(state, object, inventory).is_ok()
                        }))
        })
        && active_character_features(state, ruleset)
            .flat_map(|feature| &feature.effects)
            .any(|effect| matches!(effect, crate::AtomicEffect::GrantGrappleDisarm))
}

pub(super) fn grappled_condition_snapshot(
    previous: &[CombatCondition],
    definition: &crate::ConditionDefinition,
) -> Vec<CombatCondition> {
    let mut current = previous.to_vec();
    current.retain(|condition| {
        condition.target != CombatTarget::Enemy || condition.condition != definition.id
    });
    current.push(CombatCondition {
        appearance_description: None,
        target: CombatTarget::Enemy,
        condition: definition.id.clone(),
        source_spell: None,
        source_spell_level: None,
        concentration_slot_level: None,
        rounds_remaining: u16::MAX,
        ends_on_save: None,
        save_timing: crate::ConditionSaveTiming::EndOfTurn,
        save_dc: None,
        pending_damage: None,
        sustained_cast: None,
    });
    current
}

pub(super) fn roll_player_strength_check(
    state: &GameState,
    ruleset: &RulesetCatalog,
    rng: &mut ChaCha8Rng,
    label: &str,
    tag: crate::AbilityCheckTag,
    foresight: Option<(usize, u8)>,
) -> Result<crate::DiceRoll, String> {
    if state.player_character.is_none() {
        return Err("a player character is required for the combat check".to_owned());
    }
    let derived = derive_current_character(state, ruleset)?;
    let strength = Ability::Strength;
    let athletics = ruleset
        .skills
        .iter()
        .find(|skill| {
            skill.title.eq_ignore_ascii_case("Athletics")
                && skill.ability.as_str() == "core.ability.strength"
        })
        .map(|skill| skill.id.clone());
    let check = crate::AbilityCheckDefinition {
        ability: strength,
        skill: athletics.clone(),
        tags: vec![tag],
        dc: 0,
        stealth: None,
        mode: crate::RollMode::Normal,
        modifier: 0,
        success_target: None,
        failure_target: None,
    };
    let strength_modifier = match configured_ability_modifier(derived.as_ref(), strength) {
        Ok(Some(modifier)) => modifier,
        Ok(None) => state.player_character.as_ref().map_or(0, |character| {
            i16::from(ability_modifier(character.abilities.strength))
        }),
        Err(reason) => return Err(reason),
    };
    let skill_modifier =
        scene_check_skill_modifier(state, derived.as_ref(), ruleset, athletics.as_ref())?;
    let feature_modifier = scene_check_feature_modifier(state, &check, derived.as_ref(), ruleset)?;
    let exhaustion = exhaustion_effects_for_target(state, ruleset, CombatTarget::Player);
    let modifier = strength_modifier
        .saturating_add(skill_modifier)
        .saturating_add(feature_modifier);
    let modifier = apply_exhaustion_d20_penalty(modifier, exhaustion)?;
    let mode = if scene_check_advantage(state, &check, ruleset) {
        crate::RollMode::Advantage
    } else {
        crate::RollMode::Normal
    };
    let mode = apply_save_disadvantage(
        mode,
        exhaustion.attack_and_save_disadvantage
            || exhaustion.ability_check_disadvantage
            || condition_check_disadvantage(state, ruleset, strength)
            || condition_skill_check_disadvantage(state, ruleset, strength, athletics.as_ref())
            || armor_impairs_ability(state, ruleset, strength)
            || equipped_skill_disadvantage(state, ruleset, athletics.as_ref()),
    );
    if foresight.is_some() {
        return foresight_combat::roll(rng, label, modifier, mode, foresight)
            .map(|(roll, _)| roll)
            .ok_or_else(|| "the Strength check could not be rolled".to_owned());
    }
    roll_dice(
        rng,
        &DiceRollRequest {
            label: label.to_owned(),
            dice: vec![DiceGroup {
                count: 1,
                sides: 20,
            }],
            modifier,
            mode,
            drop_lowest: 0,
            drop_highest: 0,
            d20_floor: proficient_ability_check_d20_floor(
                state,
                ruleset,
                strength,
                athletics.as_ref(),
            ),
        },
    )
    .ok_or_else(|| "the Strength check could not be rolled".to_owned())
}
