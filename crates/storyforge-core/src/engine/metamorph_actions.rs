//! Validate and resolve the player’s magical transformations.

use super::{
    Ability, AtomicEffect, ChaCha8Rng, CombatAction, CombatTarget, ContentId, DiceGroup,
    DiceRollRequest, GameEvent, GameState, RulesetCatalog, ability_modifier,
    accumulate_attack_roll_mode, active_dedications, append_combat_response,
    apply_exhaustion_d20_penalty, bonus_action_excludes_action, condition_prevents_actions,
    configured_ability_modifier, derive_current_character, exhaustion_effects_for_target,
    player_check_disadvantage, player_has_condition_tag, proficient_ability_check_d20_floor,
    rejected_command, scene_check_advantage, scene_check_feature_modifier,
    scene_check_skill_modifier,
};

pub(super) fn validate_metamorph_state(
    state: &GameState,
    ruleset: &RulesetCatalog,
) -> Result<(), String> {
    let character = state
        .character
        .as_ref()
        .ok_or_else(|| "a ruleset-aware character is required".to_owned())?;
    if !crate::metamorph::has_feature(character, ruleset) {
        return Err("the character does not have Metamorph Magic".to_owned());
    }
    if state
        .player_character
        .as_ref()
        .is_none_or(|player| player.hp <= 0)
    {
        return Err("a conscious character is required".to_owned());
    }
    if state
        .world
        .as_ref()
        .is_some_and(|world| world.journey.is_some())
    {
        return Err("Metamorph Magic is unavailable during travel".to_owned());
    }
    if let Some(combat) = &state.combat
        && (combat.outcome.is_some()
            || combat.pending_enemy_attack.is_some()
            || combat.pending_enemy_spell.is_some()
            || combat.pending_condition_resistance.is_some()
            || bonus_action_excludes_action(combat, ruleset)
            || condition_prevents_actions(combat, CombatTarget::Player, ruleset))
    {
        return Err("the character cannot take a transformation action now".to_owned());
    }
    Ok(())
}

pub(super) fn resolve_metamorph_magic(
    state: &GameState,
    ruleset: &RulesetCatalog,
    change: &crate::MetamorphChange,
    rng: &mut ChaCha8Rng,
) -> Vec<GameEvent> {
    if let Err(reason) = validate_metamorph_state(state, ruleset) {
        return rejected_command(reason);
    }
    let Some(character) = state.character.as_ref() else {
        return rejected_command("a ruleset-aware character is required".to_owned());
    };
    if let Err(reason) = crate::metamorph::validate(character, ruleset, change) {
        return rejected_command(reason);
    }
    let mut events = Vec::new();
    let mut projected = state.clone();
    if let Some(combat) = state.combat.as_ref() {
        events.push(GameEvent::CombatActionDeclared {
            action: CombatAction::UseMetamorphMagic,
        });
        if combat.dedication_upkeep_due {
            let spells = active_dedications(combat, ruleset);
            if !spells.is_empty() {
                if let Some(projected_combat) = projected.combat.as_mut() {
                    projected_combat.conditions.retain(|condition| {
                        condition
                            .source_spell
                            .as_ref()
                            .is_none_or(|spell| !spells.contains(spell))
                    });
                    projected_combat
                        .areas
                        .retain(|area| !spells.contains(&area.source_spell));
                    projected_combat.dedication_upkeep_due = false;
                }
                events.push(GameEvent::DedicationEnded { spells });
            }
        }
    }
    events.push(GameEvent::CharacterMetamorphosed {
        change: change.clone(),
    });
    if let Some(character) = projected.character.as_mut() {
        crate::metamorph::apply(character, change);
    }
    match append_combat_response(events, &projected, ruleset, rng, true) {
        Ok(events) => events,
        Err(reason) => rejected_command(reason),
    }
}

pub(super) fn calm_beast_feature<'a>(
    state: &'a GameState,
    ruleset: &'a RulesetCatalog,
    target: CombatTarget,
) -> Option<(
    &'a ContentId,
    &'a ContentId,
    &'a ContentId,
    u8,
    &'a ContentId,
)> {
    let combat = state.combat.as_ref().filter(|combat| {
        combat.outcome.is_none()
            && combat.pending_enemy_attack.is_none()
            && combat.pending_enemy_spell.is_none()
            && combat.setup.has_valid_identical_beast_groups()
            && target_is_visible_hostile_beast(combat, target)
            && !player_has_condition_tag(combat, ruleset, crate::ConditionTag::Blinded)
            && !combat.area_blocks_sight_between(CombatTarget::Player, target)
            && !condition_prevents_actions(combat, CombatTarget::Player, ruleset)
    })?;
    state
        .player_character
        .as_ref()
        .filter(|player| player.hp > 0)?;
    let character = state.character.as_ref()?;
    let derived = derive_current_character(state, ruleset).ok()??;
    character.features.iter().find_map(|id| {
        let feature = ruleset.features.iter().find(|feature| feature.id == *id)?;
        feature.effects.iter().find_map(|effect| {
            let AtomicEffect::CalmBeast {
                resource,
                skill,
                dc,
                condition,
            } = effect
            else {
                return None;
            };
            (derived
                .resources
                .get(resource)
                .is_some_and(|uses| uses.current > 0)
                && ruleset.skills.iter().any(|entry| entry.id == *skill)
                && ruleset.conditions.iter().any(|entry| {
                    entry.id == *condition
                        && entry.prevents_hostile_actions
                        && entry.ends_when_harmed_by_player
                        && entry.tags.contains(&crate::ConditionTag::UntilHarmed)
                })
                && !combat
                    .conditions
                    .iter()
                    .any(|active| active.target == target && active.condition == *condition))
            .then_some((id, resource, skill, *dc, condition))
        })
    })
}

fn target_is_visible_hostile_beast(combat: &crate::CombatState, target: CombatTarget) -> bool {
    match target {
        CombatTarget::Enemy => {
            combat.enemy_hp > 0
                && combat.setup.opponent.is_some_and(|opponent| {
                    opponent.kind == crate::DuelCreatureKind::Beast
                        && opponent.visible
                        && opponent.hostile
                })
        }
        CombatTarget::AdditionalOpponent(id) => combat.additional_opponents.iter().any(|state| {
            state.id == id
                && state.hit_points > 0
                && combat.setup.additional_opponents.iter().any(|opponent| {
                    opponent.id == id
                        && opponent.targeting.kind == crate::DuelCreatureKind::Beast
                        && opponent.targeting.visible
                        && opponent.targeting.hostile
                })
        }),
        CombatTarget::Player | CombatTarget::Ally(_) => false,
    }
}

pub(super) fn calm_beast_check_request(
    state: &GameState,
    ruleset: &RulesetCatalog,
    skill: &ContentId,
) -> Result<DiceRollRequest, String> {
    let check = crate::AbilityCheckDefinition {
        ability: Ability::Wisdom,
        skill: Some(skill.clone()),
        tags: vec![crate::AbilityCheckTag::CalmBeast],
        dc: 0,
        stealth: None,
        mode: crate::RollMode::Normal,
        modifier: 0,
        success_target: None,
        failure_target: None,
    };
    let derived = derive_current_character(state, ruleset)?;
    let base =
        configured_ability_modifier(derived.as_ref(), Ability::Wisdom)?.unwrap_or_else(|| {
            state.player_character.as_ref().map_or(0, |player| {
                i16::from(ability_modifier(player.abilities.wisdom))
            })
        });
    let skill_modifier = scene_check_skill_modifier(state, derived.as_ref(), ruleset, Some(skill))?;
    let feature = scene_check_feature_modifier(state, &check, derived.as_ref(), ruleset)?;
    let exhaustion = exhaustion_effects_for_target(state, ruleset, CombatTarget::Player);
    let modifier = apply_exhaustion_d20_penalty(
        base.saturating_add(skill_modifier).saturating_add(feature),
        exhaustion,
    )?;
    let mut advantage = scene_check_advantage(state, &check, ruleset);
    let mut disadvantage = player_check_disadvantage(state, ruleset, &check, exhaustion);
    accumulate_attack_roll_mode(Some(check.mode), &mut advantage, &mut disadvantage);
    let mode = match (advantage, disadvantage) {
        (true, false) => crate::RollMode::Advantage,
        (false, true) => crate::RollMode::Disadvantage,
        _ => crate::RollMode::Normal,
    };
    Ok(DiceRollRequest {
        label: "Beast Whisperer: Wisdom (Magical Creatures)".to_owned(),
        dice: vec![DiceGroup {
            count: 1,
            sides: 20,
        }],
        modifier,
        mode,
        drop_lowest: 0,
        drop_highest: 0,
        d20_floor: proficient_ability_check_d20_floor(state, ruleset, Ability::Wisdom, Some(skill)),
    })
}
