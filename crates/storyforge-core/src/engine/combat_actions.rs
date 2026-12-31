//! Dispatch duel actions and append the resulting opponent turn.

use super::{
    Ability, ChaCha8Rng, CombatAction, CombatActor, CombatOutcome, CombatTarget, ContentId,
    DiceGroup, DiceRollRequest, GameEvent, GameState, InventoryRules, ProficiencyDomain,
    RulesetCatalog, ability_modifier, action_removable_conditions, active_dedications,
    active_sustaining_spell, append_combat_end, append_combat_response, append_enemy_turn,
    append_offhand_weapon_attack, append_push_mastery_after_hit, append_tactical_objectives,
    append_topple_mastery_after_hit, apply_exhaustion_d20_penalty, apply_exhaustion_roll_mode,
    apply_save_disadvantage, armor_class_with_conditions, armor_impairs_ability,
    attack_action_attack_count, attack_hits, bonus_action_excludes_action,
    bonus_condition_removal_event, can_observe_duel_opponent, class_healing,
    clear_orphaned_grapple_pins, clear_player_harmed_conditions, combat_attack_roll_mode,
    combat_check_event, condition_action_removal_event, condition_prevents_actions,
    configured_ability_modifier, configured_derived_value, counter_ability_modifier,
    damage_after_typed_adjustments, derive_current_character, disarm_action_available,
    duel_armor_class, duel_attack_cover, duel_cover, duel_observation_seconds, duel_stand_cost,
    effective_exhaustion_levels, equipped_weapon_attack_bonus_in_slot,
    equipped_weapon_item_in_slot, equipped_weapon_profile, exhaustion_effects_for_target,
    foresight_combat, grapple_action_available, grapple_condition_definition,
    grapple_contest_rolls, grapple_pin_definition, grapple_pin_snapshot,
    grappled_condition_snapshot, intimidation_check_request, inventory_with_duel_object, is_prone,
    martial_disarm_available, martial_grapple_available, martial_pin_available,
    martial_takedown_available, next_attack_projection, opponent_strength_or_dexterity_check,
    owned_grapple, player_casting_restrictions, player_duel_move, proficiency_bonus,
    project_next_attack_condition, prone_condition_definition, prone_condition_snapshot,
    recoverable_thrown_weapon, rejected_command, resolve_calm_beast, resolve_charm_action,
    resolve_delayed_spell_completion, resolve_stabilization_action, resolve_surrender_demand,
    resolve_surrender_response, resolve_sustained_spell_action, retrieve_interaction_item,
    roll_dice, roll_player_strength_check, roll_weapon_damage, roll_weapon_damage_selected,
    selected_nick_offhand_weapon, set_target_hit_points, spell_target_armor_class, throw_event,
    thrown_weapon_throw_available, two_weapon_offhand_profile, typed_damage_adjustments,
    unarmed_strike_attack_mode_at_target, unarmed_strike_damage_bonus, unarmed_strike_damage_die,
    unarmed_strike_damage_request, unarmed_strike_fixed_damage,
    versatile_two_handed_attack_allowed, weapon_damage_floor, weapon_damage_reroll_threshold,
    weapon_strike_attack_mode_at_target, weapon_strike_damage_modifier_in_slot,
    weapon_throw_attack_mode, wears_nonproficient_armor, within_basic_duel_range,
    within_melee_duel_range_at_target, within_thrown_weapon_range, within_weapon_duel_range,
    within_weapon_duel_range_at_target,
};

mod cleave;
mod immediate;
mod maneuvers;
mod misc;
mod spells;
mod targeting;
mod unarmed;
mod weapons;
use targeting::validate_direct_strike_target;

/// Inputs shared by action resolvers after the duel's common checks.
struct AttackContext<'a> {
    state: &'a crate::GameState,
    combat: &'a crate::CombatState,
    action: crate::CombatAction,
    target: crate::CombatTarget,
    ruleset_catalog: &'a crate::RulesetCatalog,
    inventory_rules: &'a crate::InventoryRules,
    rng: &'a mut rand_chacha::ChaCha8Rng,
    foresight: Option<(usize, u8)>,
    opponent_foresight: Option<(usize, u8)>,
    character: &'a crate::PlayerCharacter,
    derived: Option<crate::DerivedCharacter>,
    events: Vec<crate::GameEvent>,
    player_hp: i32,
    player_ac: u8,
    base_player_ac: u8,
    selected_action_removable_condition: Option<crate::ContentId>,
    casting_modifier: i16,
    attack_modifier: i16,
    dexterity_modifier: i16,
    max_hp: i32,
}

/// Resolves one player combat action and, when needed, the enemy response.
pub(super) fn resolve_combat_action(
    state: &GameState,
    action: CombatAction,
    ruleset_catalog: &RulesetCatalog,
    inventory_rules: &InventoryRules,
    rng: &mut ChaCha8Rng,
    foresight: Option<(usize, u8)>,
    opponent_foresight: Option<(usize, u8)>,
) -> Vec<GameEvent> {
    resolve_combat_action_at_target(
        state,
        action,
        CombatTarget::Enemy,
        ruleset_catalog,
        inventory_rules,
        rng,
        foresight,
        opponent_foresight,
    )
}

/// Resolves a direct strike while preserving the target identity through its events.
#[expect(
    clippy::too_many_arguments,
    reason = "the common action context is passed intact to the selected resolver"
)]
#[expect(
    clippy::too_many_lines,
    reason = "common duel checks and immediate actions must run in their recorded order"
)]
pub(super) fn resolve_combat_action_at_target(
    state: &GameState,
    action: CombatAction,
    target: CombatTarget,
    ruleset_catalog: &RulesetCatalog,
    inventory_rules: &InventoryRules,
    rng: &mut ChaCha8Rng,
    mut foresight: Option<(usize, u8)>,
    mut opponent_foresight: Option<(usize, u8)>,
) -> Vec<GameEvent> {
    let Some(combat) = &state.combat else {
        return vec![GameEvent::CommandRejected {
            reason: "there is no active duel".to_owned(),
        }];
    };
    if combat.outcome.is_some() {
        return vec![GameEvent::CommandRejected {
            reason: "the duel has already ended".to_owned(),
        }];
    }
    if let Err(reason) =
        validate_direct_strike_target(state, combat, action, target, ruleset_catalog)
    {
        return rejected_command(reason);
    }
    if let Some(events) = immediate::resolve(
        state,
        action,
        ruleset_catalog,
        inventory_rules,
        rng,
        &mut foresight,
        &mut opponent_foresight,
    ) {
        return events;
    }

    // A missed upkeep ends dedication before any other action resolves. Keep a
    // projected state so the opponent's response also sees the ended effects.
    let mut projected_state = state.clone();
    let selected_action_removable_condition =
        if let CombatAction::RemoveActionRemovableCondition { condition_index } = action {
            let Some(condition) =
                action_removable_conditions(combat, ruleset_catalog, CombatTarget::Player)
                    .get(usize::from(condition_index))
                    .cloned()
            else {
                return rejected_command(
                    "the selected condition cannot be removed by an action".to_owned(),
                );
            };
            Some(condition)
        } else {
            None
        };

    let ending_dedications =
        if action != CombatAction::MaintainDedication && combat.dedication_upkeep_due {
            active_dedications(combat, ruleset_catalog)
        } else {
            Vec::new()
        };
    if !ending_dedications.is_empty()
        && let Some(projected_combat) = projected_state.combat.as_mut()
    {
        projected_combat.conditions.retain(|condition| {
            condition
                .source_spell
                .as_ref()
                .is_none_or(|spell| !ending_dedications.contains(spell))
        });
        projected_combat
            .areas
            .retain(|area| !ending_dedications.contains(&area.source_spell));
        projected_combat.dedication_upkeep_due = false;
    }
    let state = &projected_state;
    let Some(combat) = state.combat.as_ref() else {
        return rejected_command("there is no active duel".to_owned());
    };
    if action == CombatAction::SenseHitPoints {
        let ready = duel_observation_seconds(state, ruleset_catalog)
            .is_some_and(|seconds| combat.observed_rounds >= seconds / 6);
        if !ready || !can_observe_duel_opponent(state, ruleset_catalog) {
            return rejected_command(
                "hit point sensing requires the feature and enough uninterrupted observation"
                    .to_owned(),
            );
        }
        let mut events = vec![GameEvent::CombatActionDeclared { action }];
        if !ending_dedications.is_empty() {
            events.push(GameEvent::DedicationEnded {
                spells: ending_dedications,
            });
        }
        events.push(GameEvent::CombatHitPointsSensed {
            hit_points: combat.enemy_hp,
        });
        let hp = state
            .player_character
            .as_ref()
            .map_or(0, |player| player.hp);
        let ac = match spell_target_armor_class(state, ruleset_catalog, CombatTarget::Player) {
            Ok(ac) => ac,
            Err(reason) => return rejected_command(reason),
        };
        return append_enemy_turn(
            events,
            state,
            combat,
            hp,
            i16::from(ac),
            ruleset_catalog,
            rng,
        );
    }
    if let CombatAction::PrepareCounter { index } = action {
        if state
            .player_character
            .as_ref()
            .is_none_or(|player| player.hp <= 0)
            || condition_prevents_actions(combat, CombatTarget::Player, ruleset_catalog)
        {
            return rejected_command(
                "a conscious player who can act is required to prepare a counter".to_owned(),
            );
        }
        let Some(counter) = combat
            .counters()
            .get(usize::from(index))
            .filter(|counter| counter.known_by(state.character.as_ref()))
        else {
            return rejected_command("the selected counter is unknown".to_owned());
        };
        if let Err(reason) = counter_ability_modifier(state, ruleset_catalog, counter) {
            return rejected_command(reason);
        }
        let mut events = vec![GameEvent::CombatActionDeclared { action }];
        if !ending_dedications.is_empty() {
            events.push(GameEvent::DedicationEnded {
                spells: ending_dedications,
            });
        }
        events.push(GameEvent::CombatCounterPrepared {
            counter: counter.id.clone(),
        });
        let mut response_combat = combat.clone();
        response_combat.prepared_counter = Some(counter.id.clone());
        let hp = state
            .player_character
            .as_ref()
            .map_or(0, |player| player.hp);
        let ac = match spell_target_armor_class(state, ruleset_catalog, CombatTarget::Player) {
            Ok(ac) => ac,
            Err(reason) => return rejected_command(reason),
        };
        return append_enemy_turn(
            events,
            state,
            &response_combat,
            hp,
            i16::from(ac),
            ruleset_catalog,
            rng,
        );
    }
    let full_cover = if matches!(
        action,
        CombatAction::CastCantrip | CombatAction::CastLeveledSpell
    ) {
        duel_cover(combat, target)
    } else {
        duel_attack_cover(combat, CombatTarget::Player, target)
    };
    if matches!(
        action,
        CombatAction::UseInteractable { .. }
            | CombatAction::CallSummon { .. }
            | CombatAction::UseSummon { .. }
            | CombatAction::Intimidate
    ) {
        if state
            .player_character
            .as_ref()
            .is_none_or(|player| player.hp <= 0)
        {
            return rejected_command(
                "a conscious player is required for an interaction".to_owned(),
            );
        }
        if condition_prevents_actions(combat, CombatTarget::Player, ruleset_catalog) {
            return rejected_command(
                "an incapacitated player cannot use an interaction".to_owned(),
            );
        }
        let mut events = vec![GameEvent::CombatActionDeclared { action }];
        if !ending_dedications.is_empty() {
            events.push(GameEvent::DedicationEnded {
                spells: ending_dedications,
            });
        }
        let mut response_combat = combat.clone();
        let Some(field) = response_combat.battlefield.as_mut() else {
            return rejected_command("there is no tactical battlefield".to_owned());
        };
        match action {
            CombatAction::Intimidate => {
                let (request, dc) = match intimidation_check_request(state, ruleset_catalog) {
                    Ok(check) => check,
                    Err(reason) => return rejected_command(reason),
                };
                let Some((roll, roll_event)) =
                    foresight_combat::roll_check(rng, &request, foresight.take())
                else {
                    return rejected_command(
                        "the intimidation check could not be rolled".to_owned(),
                    );
                };
                let success = roll.total >= i16::from(dc);
                let Some(morale) = response_combat.apply_intimidation(success) else {
                    return rejected_command("intimidation is unavailable".to_owned());
                };
                events.push(roll_event);
                events.push(GameEvent::CombatIntimidationResolved { success, morale });
            }
            CombatAction::CallSummon { index } => {
                let Some((summon, ally)) = combat.summon_call(index) else {
                    return rejected_command("the helper cannot be called".to_owned());
                };
                field.summons.insert(summon.clone(), ally.clone());
                events.push(GameEvent::CombatSummonCalled { summon, ally });
            }
            CombatAction::UseInteractable { index } => {
                let Some((_, item)) = combat
                    .available_interactables()
                    .into_iter()
                    .find(|(i, _)| *i == index)
                else {
                    return rejected_command(
                        "the interaction is unavailable or out of range".to_owned(),
                    );
                };
                let reward =
                    match retrieve_interaction_item(state, combat, &item.id, inventory_rules) {
                        Ok(reward) => reward,
                        Err(reason) => return rejected_command(reason),
                    };
                field.disabled_interactables.insert(item.id.clone());
                events.push(GameEvent::CombatInteractableUsed {
                    interactable: item.id.clone(),
                });
                events.extend(reward);
            }
            CombatAction::UseSummon {
                summon_index,
                interaction_index,
            } => {
                let Some((_, _, item)) = combat
                    .available_summon_interactions()
                    .into_iter()
                    .find(|(s, i, _)| *s == summon_index && *i == interaction_index)
                else {
                    return rejected_command("the helper cannot reach that interaction".to_owned());
                };
                let summon = &combat
                    .setup
                    .battlefield
                    .as_ref()
                    .and_then(|map| map.tactics.as_ref())
                    .expect("available summon has tactics")
                    .summons[usize::from(summon_index)]
                .id;
                let reward =
                    match retrieve_interaction_item(state, combat, &item.id, inventory_rules) {
                        Ok(reward) => reward,
                        Err(reason) => return rejected_command(reason),
                    };
                field.disabled_interactables.insert(item.id.clone());
                events.push(GameEvent::CombatSummonInteraction {
                    summon: summon.clone(),
                    interactable: item.id.clone(),
                });
                events.extend(reward);
            }
            _ => unreachable!(),
        }
        if let Some(outcome) = append_tactical_objectives(&mut events, &mut response_combat) {
            return append_combat_end(events, &response_combat, outcome, state);
        }
        let mut response_state = state.clone();
        response_state.combat = Some(response_combat.clone());
        let hp = response_state
            .player_character
            .as_ref()
            .map_or(0, |player| player.hp);
        let ac = match spell_target_armor_class(
            &response_state,
            ruleset_catalog,
            CombatTarget::Player,
        ) {
            Ok(ac) => ac,
            Err(reason) => return rejected_command(reason),
        };
        return append_enemy_turn(
            events,
            &response_state,
            &response_combat,
            hp,
            i16::from(ac),
            ruleset_catalog,
            rng,
        );
    }
    if matches!(
        action,
        CombatAction::UnarmedStrike
            | CombatAction::WeaponStrike
            | CombatAction::WeaponStrikeRerollLowDamage
            | CombatAction::WeaponStrikeRerollSelectedLowDamage { .. }
            | CombatAction::WeaponStrikeVersatileTwoHanded
            | CombatAction::WeaponStrikeWithOffhand
            | CombatAction::CleaveExtraAttack
            | CombatAction::WeaponThrow
            | CombatAction::CastCantrip
            | CombatAction::CastLeveledSpell
            | CombatAction::Grapple
            | CombatAction::MartialGrapple
            | CombatAction::MartialPin
            | CombatAction::MartialTakedown
            | CombatAction::Disarm { .. }
            | CombatAction::MartialDisarm { .. }
            | CombatAction::UseCharmAction
            | CombatAction::CalmBeast
    ) && full_cover == crate::Cover::Full
    {
        return rejected_command("the opponent has full cover from the player".to_owned());
    }
    if action == CombatAction::CalmBeast {
        return resolve_calm_beast(state, ruleset_catalog, target, rng);
    }
    if action == CombatAction::UseCharmAction {
        let mut events = resolve_charm_action(state, ruleset_catalog, rng);
        if !matches!(events.first(), Some(GameEvent::CommandRejected { .. }))
            && !ending_dedications.is_empty()
        {
            events.insert(
                1,
                GameEvent::DedicationEnded {
                    spells: ending_dedications,
                },
            );
        }
        return events;
    }
    if matches!(
        action,
        CombatAction::CastCantrip | CombatAction::CastLeveledSpell
    ) && !within_basic_duel_range(combat, CombatActor::Player)
    {
        return rejected_command("the opponent is beyond the range of this duel attack".to_owned());
    }
    if action == CombatAction::UnarmedStrike && !within_melee_duel_range_at_target(combat, target) {
        return rejected_command(
            "the opponent is not within the unarmed strike's 5-foot reach".to_owned(),
        );
    }
    if matches!(
        action,
        CombatAction::WeaponStrike
            | CombatAction::WeaponStrikeRerollLowDamage
            | CombatAction::WeaponStrikeRerollSelectedLowDamage { .. }
            | CombatAction::WeaponStrikeVersatileTwoHanded
            | CombatAction::WeaponStrikeWithOffhand
            | CombatAction::WeaponThrow
    ) {
        if matches!(
            action,
            CombatAction::WeaponStrikeRerollLowDamage
                | CombatAction::WeaponStrikeRerollSelectedLowDamage { .. }
        ) && weapon_damage_reroll_threshold(state, ruleset_catalog).is_none()
        {
            return rejected_command(
                "this weapon has no available damage reroll feature".to_owned(),
            );
        }
        if action == CombatAction::WeaponStrikeVersatileTwoHanded
            && !versatile_two_handed_attack_allowed(state, ruleset_catalog)
        {
            return rejected_command(
                "a versatile weapon and an unoccupied second hand are required".to_owned(),
            );
        }
        let strike_slot = if action == CombatAction::CleaveExtraAttack {
            let Some(pending) = combat.pending_cleave_attack.as_ref() else {
                return rejected_command("there is no pending Cleave attack".to_owned());
            };
            pending.slot
        } else {
            crate::EquipmentSlot::Weapon
        };
        let Some(profile) =
            super::equipped_weapon_profile_in_slot(state, ruleset_catalog, strike_slot)
        else {
            return rejected_command(
                "an equipped weapon with a valid profile is required".to_owned(),
            );
        };
        if action == CombatAction::WeaponThrow
            && !thrown_weapon_throw_available(state, ruleset_catalog)
        {
            return rejected_command(
                "the equipped weapon cannot be thrown at this distance".to_owned(),
            );
        }
        if action == CombatAction::WeaponThrow && !within_thrown_weapon_range(combat, profile) {
            return rejected_command(
                "the opponent is beyond the thrown weapon's long range".to_owned(),
            );
        }
        let in_range = if target == CombatTarget::Enemy && action != CombatAction::CleaveExtraAttack
            || action == CombatAction::WeaponThrow
        {
            within_weapon_duel_range(combat, profile)
        } else {
            within_weapon_duel_range_at_target(combat, profile, target)
        };
        if action != CombatAction::WeaponThrow && !in_range {
            return rejected_command(
                "the opponent is beyond the equipped weapon's reach".to_owned(),
            );
        }
        let selected_nick = selected_nick_offhand_weapon(state, ruleset_catalog).is_some();
        if action == CombatAction::WeaponStrikeWithOffhand
            && ((combat.bonus_action_used && !selected_nick)
                || two_weapon_offhand_profile(state, ruleset_catalog)
                    .is_none_or(|offhand| !within_weapon_duel_range(combat, offhand)))
        {
            return rejected_command(
                "two light melee weapons and an available bonus action are required".to_owned(),
            );
        }
    }
    if action == CombatAction::CastLeveledSpell && combat.bonus_spell_limits_action {
        return rejected_command(
            "only a cantrip can be cast with an action after a bonus-action spell".to_owned(),
        );
    }
    let Some(character) = &state.player_character else {
        return vec![GameEvent::CommandRejected {
            reason: "a player character is required for combat".to_owned(),
        }];
    };

    let derived = match derive_current_character(state, ruleset_catalog) {
        Ok(derived) => derived,
        Err(reason) => return rejected_command(reason),
    };
    let mut events = vec![GameEvent::CombatActionDeclared { action }];
    if action == CombatAction::MartialGrapple {
        events.push(GameEvent::CombatMartialGrappleClosed { used: true });
    }
    if !ending_dedications.is_empty() {
        events.push(GameEvent::DedicationEnded {
            spells: ending_dedications,
        });
    }
    let player_hp = character.hp;
    let casting_ability = character.spellcasting.casting_ability;
    let casting_modifier = match configured_ability_modifier(derived.as_ref(), casting_ability) {
        Ok(Some(modifier)) => modifier,
        Ok(None) => i16::from(ability_modifier(character.abilities.get(casting_ability))),
        Err(reason) => return rejected_command(reason),
    };
    let attack_fallback =
        casting_modifier.saturating_add(i16::from(proficiency_bonus(character.level)));
    let attack_modifier =
        match configured_derived_value(derived.as_ref(), "core.derived.spell_attack_bonus") {
            Some(value) => match i16::try_from(value) {
                Ok(value) => value,
                Err(_) => {
                    return rejected_command(
                        "derived spell attack bonus exceeds the supported range".to_owned(),
                    );
                }
            },
            None => attack_fallback,
        };
    let attack_modifier = match apply_exhaustion_d20_penalty(
        attack_modifier,
        exhaustion_effects_for_target(state, ruleset_catalog, CombatTarget::Player),
    ) {
        Ok(modifier) => modifier,
        Err(reason) => return rejected_command(reason),
    };
    let constitution_modifier =
        match configured_ability_modifier(derived.as_ref(), Ability::Constitution) {
            Ok(Some(modifier)) => modifier,
            Ok(None) => i16::from(ability_modifier(character.abilities.constitution)),
            Err(reason) => return rejected_command(reason),
        };
    let dexterity_modifier = match configured_ability_modifier(derived.as_ref(), Ability::Dexterity)
    {
        Ok(Some(modifier)) => modifier,
        Ok(None) => i16::from(ability_modifier(character.abilities.dexterity)),
        Err(reason) => return rejected_command(reason),
    };
    let mut max_hp = configured_derived_value(derived.as_ref(), "core.derived.max_hit_points")
        .unwrap_or_else(|| 8 + i32::from(constitution_modifier))
        .max(0);
    let exhaustion_level = state.character.as_ref().map_or(0, |character| {
        effective_exhaustion_levels(character, ruleset_catalog, state.world.as_ref())
    });
    max_hp = ruleset_catalog.exhaustion.as_ref().map_or(max_hp, |rules| {
        rules.maximum_hit_points_at_level(exhaustion_level, max_hp)
    });
    let Ok(base_player_ac) = configured_derived_value(derived.as_ref(), "core.derived.armor_class")
        .unwrap_or_else(|| 10 + i32::from(dexterity_modifier))
        .try_into()
    else {
        return rejected_command("derived armor class exceeds the supported range".to_owned());
    };
    let player_ac = match armor_class_with_conditions(
        base_player_ac,
        &combat.conditions,
        ruleset_catalog,
        CombatTarget::Player,
    ) {
        Ok(armor_class) => armor_class,
        Err(reason) => return rejected_command(reason),
    };

    let context = AttackContext {
        state,
        combat,
        action,
        target,
        ruleset_catalog,
        inventory_rules,
        rng,
        foresight,
        opponent_foresight,
        character,
        derived,
        events,
        player_hp,
        player_ac,
        base_player_ac,
        selected_action_removable_condition,
        casting_modifier,
        attack_modifier,
        dexterity_modifier,
        max_hp,
    };
    match action {
        CombatAction::Grapple
        | CombatAction::MartialGrapple
        | CombatAction::MartialPin
        | CombatAction::Disarm { .. }
        | CombatAction::MartialDisarm { .. } => maneuvers::resolve(context),
        CombatAction::CastCantrip | CombatAction::CastLeveledSpell => spells::resolve(context),
        CombatAction::UnarmedStrike | CombatAction::MartialTakedown => unarmed::resolve(context),
        CombatAction::WeaponStrike
        | CombatAction::WeaponStrikeRerollLowDamage
        | CombatAction::WeaponStrikeRerollSelectedLowDamage { .. }
        | CombatAction::WeaponStrikeVersatileTwoHanded
        | CombatAction::WeaponStrikeWithOffhand
        | CombatAction::WeaponThrow => weapons::resolve(context),
        CombatAction::CleaveExtraAttack => cleave::resolve(context),
        CombatAction::UseItem
        | CombatAction::AttemptEscape
        | CombatAction::MaintainDedication
        | CombatAction::RemoveActionRemovableCondition { .. } => misc::resolve(context),
        _ => unreachable!("immediate actions have already been handled"),
    }
}
