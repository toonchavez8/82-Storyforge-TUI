//! Read and update combatant hit points and validate resources.

use super::{
    CombatTarget, GameState, RulesetCatalog, ability_modifier, derive_character_in_state,
    effective_exhaustion_levels,
};

pub(crate) fn target_hit_points(
    state: &GameState,
    ruleset_catalog: &RulesetCatalog,
    target: CombatTarget,
) -> Result<(i32, i32), String> {
    match target {
        CombatTarget::Player => {
            let Some(player) = state.player_character.as_ref() else {
                return Err("a player character is required for hit-point effects".to_owned());
            };
            let fallback_maximum =
                (8 + i32::from(ability_modifier(player.abilities.constitution))).max(0);
            let maximum = state
                .character
                .as_ref()
                .map(|character| {
                    derive_character_in_state(character, ruleset_catalog, state)
                        .map(|derived| {
                            derived
                                .values
                                .iter()
                                .find_map(|(id, value)| {
                                    (id.as_str() == "core.derived.max_hit_points").then_some(*value)
                                })
                                .filter(|value| *value > 0)
                                .unwrap_or(fallback_maximum)
                                .max(0)
                        })
                        .map_err(|error| error.to_string())
                })
                .transpose()?
                .unwrap_or(fallback_maximum);
            let exhaustion_level = state.character.as_ref().map_or(0, |character| {
                effective_exhaustion_levels(character, ruleset_catalog, state.world.as_ref())
            });
            let maximum = ruleset_catalog
                .exhaustion
                .as_ref()
                .map_or(maximum, |rules| {
                    rules.maximum_hit_points_at_level(exhaustion_level, maximum)
                });
            Ok((player.hp, maximum))
        }
        CombatTarget::Enemy => {
            let Some(combat) = state.combat.as_ref() else {
                return Err("an opponent can only be targeted during an active duel".to_owned());
            };
            let normal_maximum = combat.setup.enemy_hp.max(0);
            let maximum = ruleset_catalog
                .exhaustion
                .as_ref()
                .map_or(normal_maximum, |rules| {
                    rules
                        .maximum_hit_points_at_level(combat.enemy_exhaustion_levels, normal_maximum)
                });
            Ok((combat.enemy_hp, maximum))
        }
        CombatTarget::AdditionalOpponent(id) => {
            let Some(combat) = state.combat.as_ref() else {
                return Err("an opponent can only be targeted during an active duel".to_owned());
            };
            let Some(definition) = combat
                .setup
                .additional_opponents
                .iter()
                .find(|opponent| opponent.id == id)
            else {
                return Err("the selected opponent is not part of this encounter".to_owned());
            };
            let Some(opponent) = combat
                .additional_opponents
                .iter()
                .find(|opponent| opponent.id == id)
            else {
                return Err("the selected opponent has no saved combat state".to_owned());
            };
            Ok((opponent.hit_points, definition.hit_points.max(0)))
        }
        CombatTarget::Ally(id) => {
            let Some(combat) = state.combat.as_ref() else {
                return Err("an ally can only be targeted during an active duel".to_owned());
            };
            let Some(definition) = combat
                .setup
                .battlefield
                .as_ref()
                .and_then(|field| field.allies.iter().find(|ally| ally.id == id))
            else {
                return Err("the selected ally is not part of this encounter".to_owned());
            };
            let Some(ally) = combat.allies.iter().find(|ally| ally.id == id) else {
                return Err("the selected ally has no saved combat state".to_owned());
            };
            Ok((ally.hit_points, definition.hit_points.max(0)))
        }
    }
}

pub(crate) fn set_target_hit_points(
    state: &mut GameState,
    target: CombatTarget,
    hit_points: i32,
) -> Result<(), String> {
    match target {
        CombatTarget::Player => {
            if state.player_character.is_none() {
                return Err("a player character is required for hit-point effects".to_owned());
            }
            set_player_hit_points(state, hit_points);
        }
        CombatTarget::Enemy => {
            let player_hp = state
                .player_character
                .as_ref()
                .map_or(0, |character| character.hp);
            let Some(combat) = state.combat.as_mut() else {
                return Err("an opponent can only be targeted during an active duel".to_owned());
            };
            let previous_state = combat.life_state(target, player_hp);
            combat.enemy_hp = hit_points;
            combat.set_life_state(
                target,
                life_state_after_hit_point_change(previous_state, hit_points),
            );
        }
        CombatTarget::AdditionalOpponent(id) => {
            let opponent_is_configured = state.combat.as_ref().is_some_and(|combat| {
                combat
                    .setup
                    .additional_opponents
                    .iter()
                    .any(|definition| definition.id == id)
            });
            if !opponent_is_configured {
                return Err("the selected opponent is not part of this encounter".to_owned());
            }
            let Some(combat) = state.combat.as_mut() else {
                return Err("an opponent can only be targeted during an active duel".to_owned());
            };
            let Some(opponent) = combat
                .additional_opponents
                .iter_mut()
                .find(|opponent| opponent.id == id)
            else {
                return Err("the selected opponent has no saved combat state".to_owned());
            };
            let previous_state = opponent.effective_life_state();
            opponent.hit_points = hit_points;
            opponent.life_state = Some(life_state_after_hit_point_change(
                previous_state,
                hit_points,
            ));
        }
        CombatTarget::Ally(id) => {
            let ally_is_configured =
                state.combat.as_ref().is_some_and(|combat| {
                    combat.setup.battlefield.as_ref().is_some_and(|field| {
                        field.allies.iter().any(|definition| definition.id == id)
                    })
                });
            if !ally_is_configured {
                return Err("the selected ally is not part of this encounter".to_owned());
            }
            let Some(combat) = state.combat.as_mut() else {
                return Err("an ally can only be targeted during an active duel".to_owned());
            };
            let Some(ally) = combat.allies.iter_mut().find(|ally| ally.id == id) else {
                return Err("the selected ally has no saved combat state".to_owned());
            };
            let previous_state = ally.effective_life_state();
            ally.hit_points = hit_points;
            ally.life_state = Some(life_state_after_hit_point_change(
                previous_state,
                hit_points,
            ));
        }
    }
    Ok(())
}

pub(super) fn set_player_hit_points(state: &mut GameState, hp: i32) {
    let previous_life_state = state.combat.as_ref().map(|combat| {
        combat.life_state(
            CombatTarget::Player,
            state
                .player_character
                .as_ref()
                .map_or(0, |character| character.hp),
        )
    });
    if let Some(player) = state.player_character.as_mut() {
        player.hp = hp;
    }
    if let Some(character) = state.character.as_mut()
        && let Ok(id) = crate::ContentId::new("core.resource.hit_points")
        && let Some(resource) = character.resources.get_mut(&id)
    {
        resource.current = hp.max(0);
    }
    if let (Some(combat), Some(previous_life_state)) = (state.combat.as_mut(), previous_life_state)
    {
        combat.set_life_state(
            CombatTarget::Player,
            life_state_after_hit_point_change(previous_life_state, hp),
        );
    }
}

pub(super) const fn life_state_after_hit_point_change(
    previous: crate::CombatLifeState,
    hit_points: i32,
) -> crate::CombatLifeState {
    if hit_points > 0 {
        crate::CombatLifeState::Conscious
    } else if matches!(previous, crate::CombatLifeState::Conscious) {
        crate::CombatLifeState::Downed
    } else {
        previous
    }
}

pub(super) fn validate_character_resource(
    resource: crate::CharacterResource,
) -> Result<(), String> {
    if resource.current < 0 || resource.maximum < 0 || resource.current > resource.maximum {
        return Err("spell effect encountered an invalid character resource".to_owned());
    }
    Ok(())
}
