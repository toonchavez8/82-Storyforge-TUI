//! Inspect character combat features and unarmed attacks.

use super::{
    ChaCha8Rng, CombatActor, CombatTarget, DiceGroup, DiceRoll, DiceRollRequest, GameEvent,
    GameState, RulesetCatalog, attack_hits, condition_prevents_actions, foresight_combat,
    player_has_condition_tag, proficiency_bonus, replayed_dice_roll_matches, roll_dice,
};

pub(super) fn foresight_pool_size(state: &GameState, catalog: &RulesetCatalog) -> Option<u8> {
    let character = state.character.as_ref()?;
    active_character_features(state, catalog)
        .flat_map(|feature| &feature.effects)
        .filter_map(|effect| match effect {
            crate::AtomicEffect::GrantForesight {
                classes,
                rolls,
                improved_at_level,
                improved_rolls,
            } => {
                let level = character
                    .classes
                    .iter()
                    .filter(|entry| classes.contains(&entry.class_id))
                    .map(|entry| entry.level)
                    .max()?;
                Some(if level >= *improved_at_level {
                    *improved_rolls
                } else {
                    *rolls
                })
            }
            _ => None,
        })
        .max()
}

pub(super) fn plan_foresight_refresh(
    state: &GameState,
    catalog: &RulesetCatalog,
    rng: &mut ChaCha8Rng,
) -> Option<GameEvent> {
    let count = foresight_pool_size(state, catalog)?;
    let request = DiceRollRequest {
        label: "Foresight".to_owned(),
        dice: vec![DiceGroup { count, sides: 20 }],
        modifier: 0,
        mode: crate::RollMode::Normal,
        drop_lowest: 0,
        drop_highest: 0,
        d20_floor: None,
    };
    let roll = roll_dice(rng, &request)?;
    Some(GameEvent::ForesightRefreshed {
        rolls: roll.dice.iter().map(|die| die.value).collect(),
    })
}

pub(super) fn active_character_features<'a>(
    state: &'a GameState,
    ruleset_catalog: &'a RulesetCatalog,
) -> impl Iterator<Item = &'a crate::FeatureDefinition> {
    ruleset_catalog.features.iter().filter(move |feature| {
        state.character.as_ref().is_some_and(|character| {
            character.features.contains(&feature.id)
                || character.classes.iter().any(|class_level| {
                    ruleset_catalog
                        .magic_profiles
                        .iter()
                        .filter(|profile| profile.class_id == class_level.class_id)
                        .flat_map(|profile| &profile.class_progression)
                        .filter(|row| row.class_level <= class_level.level)
                        .any(|row| row.feature_grants.contains(&feature.id))
                })
        })
    })
}

pub(super) fn duel_observation_seconds(state: &GameState, catalog: &RulesetCatalog) -> Option<u16> {
    active_character_features(state, catalog)
        .flat_map(|feature| &feature.effects)
        .filter_map(|effect| match effect {
            crate::AtomicEffect::SenseHitPointsAfterObservation { seconds }
                if *seconds > 0 && *seconds <= 3600 && seconds % 6 == 0 =>
            {
                Some(*seconds)
            }
            _ => None,
        })
        .min()
}

pub(super) fn can_observe_duel_opponent(state: &GameState, catalog: &RulesetCatalog) -> bool {
    let Some(combat) = state.combat.as_ref() else {
        return false;
    };
    combat.outcome.is_none()
        && combat.enemy_hp > 0
        && state
            .player_character
            .as_ref()
            .is_some_and(|player| player.hp > 0)
        && combat
            .setup
            .opponent
            .is_some_and(|opponent| opponent.visible)
        && !player_has_condition_tag(combat, catalog, crate::ConditionTag::Blinded)
        && !condition_prevents_actions(combat, CombatTarget::Player, catalog)
        && !combat.area_blocks_sight_between(CombatTarget::Player, CombatTarget::Enemy)
}

pub(super) fn unarmed_strike_damage_request(
    sides: u8,
    strength_modifier: i16,
    attack: &DiceRoll,
) -> DiceRollRequest {
    let critical = attack
        .dice
        .iter()
        .any(|die| die.kept && die.sides == 20 && die.value == 20);
    DiceRollRequest {
        label: "Unarmed strike damage".to_owned(),
        dice: vec![DiceGroup {
            count: if critical { 2 } else { 1 },
            sides,
        }],
        modifier: strength_modifier,
        mode: crate::RollMode::Normal,
        drop_lowest: 0,
        drop_highest: 0,
        d20_floor: None,
    }
}

pub(super) fn unarmed_strike_damage_bonus(
    state: &GameState,
    ruleset_catalog: &RulesetCatalog,
) -> i16 {
    let Some(character) = state.character.as_ref() else {
        return 0;
    };
    let has_bonus = ruleset_catalog.features.iter().any(|feature| {
        character.features.contains(&feature.id)
            && feature.effects.iter().any(|effect| {
                matches!(
                    effect,
                    crate::AtomicEffect::BonusProficiencyToUnarmedStrikeDamage
                )
            })
    });
    if !has_bonus {
        return 0;
    }
    let Some(player) = state.player_character.as_ref() else {
        return 0;
    };
    let level = state.character.as_ref().map_or(
        player.level,
        crate::character_model::CharacterAggregate::total_level,
    );
    i16::from(proficiency_bonus(level))
}

pub(super) fn attack_action_attack_count(
    state: &GameState,
    ruleset_catalog: &RulesetCatalog,
) -> u8 {
    if state.combat.as_ref().is_some_and(|combat| {
        player_has_condition_tag(
            combat,
            ruleset_catalog,
            crate::ConditionTag::SingleAttackPerTurn,
        )
    }) {
        return 1;
    }
    let Some(character) = state.character.as_ref() else {
        return 1;
    };
    ruleset_catalog
        .features
        .iter()
        .filter(|feature| {
            character.features.contains(&feature.id)
                || character.classes.iter().any(|class_level| {
                    ruleset_catalog
                        .magic_profiles
                        .iter()
                        .filter(|profile| profile.class_id == class_level.class_id)
                        .flat_map(|profile| &profile.class_progression)
                        .filter(|row| row.class_level <= class_level.level)
                        .any(|row| row.feature_grants.contains(&feature.id))
                })
        })
        .flat_map(|feature| &feature.effects)
        .filter_map(|effect| match effect {
            crate::AtomicEffect::AttackActionAttackCount { attacks } => Some(*attacks),
            _ => None,
        })
        .max()
        .unwrap_or(1)
}

pub(super) fn unarmed_strike_attack_roll_is_valid(
    state: &GameState,
    events: &[GameEvent],
    damage_event_index: usize,
    attack_modifier: i16,
    attack_mode: crate::RollMode,
    enemy_ac: u8,
) -> bool {
    let Some((roll_index, roll)) = events
        .iter()
        .take(damage_event_index)
        .enumerate()
        .rev()
        .find_map(|(index, event)| {
            let roll = foresight_combat::attack_roll(event)?;
            (roll.request.label == "Unarmed strike attack").then_some((index, roll))
        })
    else {
        return false;
    };
    let request = DiceRollRequest {
        label: "Unarmed strike attack".to_owned(),
        dice: vec![DiceGroup {
            count: 1,
            sides: 20,
        }],
        modifier: attack_modifier,
        mode: attack_mode,
        drop_lowest: 0,
        drop_highest: 0,
        d20_floor: None,
    };
    if !replayed_dice_roll_matches(state, events, roll_index, damage_event_index, &request)
        || !attack_hits(roll, enemy_ac)
    {
        return false;
    }
    let resolution = events[roll_index..damage_event_index]
        .iter()
        .rev()
        .find_map(|event| match event {
            GameEvent::CombatAttackResolved {
                attacker: CombatActor::Player,
                total,
                target_ac,
                hit,
                ..
            } => Some((*total, *target_ac, *hit)),
            _ => None,
        });
    resolution == Some((roll.total, enemy_ac, true))
}
