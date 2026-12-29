//! Resolve the 2024 Fighter's check bonus and conditional Second Wind cost.

use rand_chacha::ChaCha8Rng;

use crate::{CheckResult, RollMode};

use super::{
    AtomicEffect, CharacterResource, ContentId, DiceGroup, DiceRollRequest, GameEvent, GameState,
    RulesetCatalog, derive_current_character, rejected_command, roll_dice, validate_effect_roll,
};

struct TacticalMindContext {
    feature: ContentId,
    resource: ContentId,
    uses: CharacterResource,
    check: CheckResult,
}

fn context(
    state: &GameState,
    ruleset: &RulesetCatalog,
    feature_index: u16,
) -> Result<TacticalMindContext, String> {
    let check = state
        .last_check
        .as_ref()
        .filter(|check| !check.success)
        .filter(|check| {
            check
                .dice
                .as_ref()
                .is_some_and(|roll| roll.request.dice.iter().any(|group| group.sides == 20))
        })
        .cloned()
        .ok_or("Tactical Mind requires a failed active ability check")?;
    let character = state
        .character
        .as_ref()
        .ok_or("a ruleset character is required")?;
    let feature = ruleset
        .features
        .get(usize::from(feature_index))
        .filter(|feature| character.features.contains(&feature.id))
        .ok_or("the character does not have Tactical Mind")?;
    let mut effects = feature.effects.iter().filter_map(|effect| match effect {
        AtomicEffect::TacticalMind { class, resource } => Some((class, resource)),
        _ => None,
    });
    let (class, resource) = effects
        .next()
        .ok_or("the feature does not grant Tactical Mind")?;
    if effects.next().is_some() {
        return Err("the Tactical Mind feature is invalid".to_owned());
    }
    if !character
        .classes
        .iter()
        .any(|entry| &entry.class_id == class && entry.level >= 2)
    {
        return Err("Tactical Mind requires two levels in the granting class".to_owned());
    }
    let derived =
        derive_current_character(state, ruleset)?.ok_or("character resources are unavailable")?;
    let uses = *derived
        .resources
        .get(resource)
        .ok_or("the Second Wind resource is unavailable")?;
    if uses.current <= 0 {
        return Err("no Second Wind uses remain".to_owned());
    }
    Ok(TacticalMindContext {
        feature: feature.id.clone(),
        resource: resource.clone(),
        uses,
        check,
    })
}

pub(super) fn options<'a>(state: &GameState, ruleset: &'a RulesetCatalog) -> Vec<(u16, &'a str)> {
    ruleset
        .features
        .iter()
        .enumerate()
        .filter_map(|(index, feature)| {
            let index = u16::try_from(index).ok()?;
            context(state, ruleset, index).ok()?;
            Some((index, feature.title.as_str()))
        })
        .collect()
}

pub(super) fn resolve(
    state: &GameState,
    ruleset: &RulesetCatalog,
    feature_index: u16,
    rng: &mut ChaCha8Rng,
) -> Vec<GameEvent> {
    let context = match context(state, ruleset, feature_index) {
        Ok(context) => context,
        Err(reason) => return rejected_command(reason),
    };
    let request = DiceRollRequest {
        label: "Tactical Mind".to_owned(),
        dice: vec![DiceGroup {
            count: 1,
            sides: 10,
        }],
        modifier: 0,
        mode: RollMode::Normal,
        drop_lowest: 0,
        drop_highest: 0,
        d20_floor: None,
    };
    let Some(roll) = roll_dice(rng, &request) else {
        return rejected_command("the Tactical Mind die could not be rolled".to_owned());
    };
    let Some(modifier) = i8::try_from(roll.total)
        .ok()
        .and_then(|bonus| context.check.modifier.checked_add(bonus))
    else {
        return rejected_command(
            "the Tactical Mind bonus exceeds the supported check range".into(),
        );
    };
    let total = context.check.total.saturating_add(roll.total);
    let current_check = CheckResult {
        modifier,
        total,
        success: total >= i16::from(context.check.dc),
        ..context.check.clone()
    };
    let current_resource = if current_check.success {
        CharacterResource {
            current: context.uses.current - 1,
            maximum: context.uses.maximum,
        }
    } else {
        context.uses
    };
    vec![
        GameEvent::DiceRolled {
            roll: Box::new(roll.clone()),
        },
        GameEvent::TacticalMindApplied {
            feature: context.feature,
            resource: context.resource,
            previous_resource: context.uses,
            current_resource,
            previous_check: context.check,
            current_check,
            roll: Box::new(roll),
        },
    ]
}

pub(super) fn apply(state: &mut GameState, ruleset: &RulesetCatalog, event: &GameEvent) {
    let GameEvent::TacticalMindApplied {
        feature,
        resource,
        previous_resource,
        current_resource,
        previous_check,
        current_check,
        roll,
    } = event
    else {
        return;
    };
    let Some(feature_index) = ruleset
        .features
        .iter()
        .position(|entry| &entry.id == feature)
        .and_then(|index| u16::try_from(index).ok())
    else {
        return;
    };
    let Ok(context) = context(state, ruleset, feature_index) else {
        return;
    };
    let Some(modifier) = i8::try_from(roll.total)
        .ok()
        .and_then(|bonus| previous_check.modifier.checked_add(bonus))
    else {
        return;
    };
    let total = previous_check.total.saturating_add(roll.total);
    let expected_check = CheckResult {
        modifier,
        total,
        success: total >= i16::from(previous_check.dc),
        ..previous_check.clone()
    };
    let expected_resource = if expected_check.success {
        CharacterResource {
            current: context.uses.current - 1,
            maximum: context.uses.maximum,
        }
    } else {
        context.uses
    };
    if context.feature != *feature
        || context.resource != *resource
        || context.check != *previous_check
        || *previous_resource != context.uses
        || *current_resource != expected_resource
        || *current_check != expected_check
        || validate_effect_roll(
            roll,
            &[DiceGroup {
                count: 1,
                sides: 10,
            }],
            0,
        )
        .is_err()
    {
        return;
    }
    if let Some(character) = state.character.as_mut()
        && expected_check.success
    {
        character
            .resources
            .insert(resource.clone(), *current_resource);
    }
    state.last_check = Some(expected_check);
}
