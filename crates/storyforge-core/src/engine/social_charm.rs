//! Resolve the ruleset's Veela Charm feature against a present campaign actor.
//!
//! Campaign content supplies attraction eligibility and the actor's save bonus;
//! the active ruleset still supplies the feature, resource, DC, and condition.

use rand_chacha::ChaCha8Rng;

use crate::{
    AtomicEffect, CharacterResource, ContentId, DiceGroup, DiceRollRequest, GameEvent, GameState,
    RelationshipEvent, RelationshipRules, RulesetCatalog, VeelaCharmRecord,
    derive_character_in_state, roll_dice,
};

fn active_charm_effect<'a>(
    state: &'a GameState,
    ruleset: &'a RulesetCatalog,
) -> Option<(&'a ContentId, &'a AtomicEffect)> {
    let character = state.character.as_ref()?;
    character.features.iter().find_map(|feature_id| {
        let feature = ruleset
            .features
            .iter()
            .find(|feature| &feature.id == feature_id)?;
        let effect = feature
            .effects
            .iter()
            .find(|effect| matches!(effect, AtomicEffect::CharmHumanoid { .. }))?;
        Some((feature_id, effect))
    })
}

fn actor_is_present(
    state: &GameState,
    relationships: &RelationshipRules,
    world: Option<&crate::simulation::LivingWorldDefinition>,
    actor: &ContentId,
) -> bool {
    let authored_here = relationships
        .actions()
        .any(|action| &action.actor == actor && action.scene == state.active_scene);
    let scheduled = world.is_some_and(|world| {
        world
            .schedules
            .iter()
            .any(|schedule| &schedule.actor == actor)
    });
    (authored_here || scheduled) && world.is_none_or(|world| world.actor_present(state, actor))
}

fn charm_save_dc(
    character: &crate::CharacterAggregate,
    ruleset: &RulesetCatalog,
    formula: &crate::RuleFormula,
) -> Result<u8, String> {
    crate::character_model::evaluate_rule_formula(formula, character, ruleset)
        .ok()
        .and_then(|dc| u8::try_from(dc).ok())
        .filter(|dc| (1..=30).contains(dc))
        .ok_or_else(|| "the charm saving throw DC is invalid".to_owned())
}

fn charm_history(
    state: &GameState,
    actor: &ContentId,
    feature: &ContentId,
    condition: &ContentId,
    duration_rounds: u16,
    resisted: bool,
) -> Result<(Vec<VeelaCharmRecord>, Vec<VeelaCharmRecord>), String> {
    let previous = state
        .relationships
        .actors
        .get(actor)
        .map_or_else(Vec::new, |entry| entry.veela_charms.clone());
    let mut current = previous.clone();
    if !resisted {
        let now = state
            .world
            .as_ref()
            .map_or(0, |world| world.clock.total_minutes);
        let duration_minutes = u64::from(duration_rounds).div_ceil(10);
        let expires_at_minute = now
            .checked_add(duration_minutes)
            .ok_or_else(|| "the charm duration exceeds the world clock".to_owned())?;
        current.push(VeelaCharmRecord {
            feature: feature.clone(),
            condition: condition.clone(),
            applied_at_minute: now,
            expires_at_minute,
            ended_at_minute: None,
        });
    }
    Ok((previous, current))
}

/// Returns whether a campaign actor can currently be targeted by Veela Charm.
pub(super) fn available(
    state: &GameState,
    ruleset: &RulesetCatalog,
    relationships: &RelationshipRules,
    world: Option<&crate::simulation::LivingWorldDefinition>,
    actor: &ContentId,
) -> bool {
    if state.combat.is_some()
        || state
            .world
            .as_ref()
            .is_some_and(|world| world.journey.is_some())
        || !relationships
            .veela_charm_targets()
            .any(|target| &target.actor == actor)
        || relationships.actor(actor).is_none()
        || !actor_is_present(state, relationships, world, actor)
        || relationships.veela_charm_is_active(state, actor)
    {
        return false;
    }

    let Some((
        _,
        AtomicEffect::CharmHumanoid {
            resource,
            save_ability,
            condition,
            duration_rounds,
            ..
        },
    )) = active_charm_effect(state, ruleset)
    else {
        return false;
    };
    if save_ability.as_str() != "core.ability.wisdom"
        || *duration_rounds == 0
        || !ruleset
            .conditions
            .iter()
            .any(|definition| definition.id == *condition && definition.ends_when_harmed_by_player)
    {
        return false;
    }
    state
        .character
        .as_ref()
        .and_then(|character| derive_character_in_state(character, ruleset, state).ok())
        .and_then(|derived| derived.resources.get(resource).copied())
        .is_some_and(|uses| uses.current > 0)
}

/// Builds the resource spend, saving throw, and optional one-hour charm record.
pub(super) fn resolve(
    state: &GameState,
    ruleset: &RulesetCatalog,
    relationships: &RelationshipRules,
    world: Option<&crate::simulation::LivingWorldDefinition>,
    actor: &ContentId,
    rng: &mut ChaCha8Rng,
) -> Vec<GameEvent> {
    if !available(state, ruleset, relationships, world, actor) {
        return super::rejected_command(
            "Veela Charm requires an available feature and an eligible actor present here"
                .to_owned(),
        );
    }

    let Some((
        feature,
        AtomicEffect::CharmHumanoid {
            resource,
            save_dc,
            condition,
            duration_rounds,
            advantage_if_hostile,
            ..
        },
    )) = active_charm_effect(state, ruleset)
    else {
        return super::rejected_command("the active feature has no supported charm action".into());
    };
    let Some(character) = state.character.as_ref() else {
        return super::rejected_command("a ruleset-aware character is required".into());
    };
    let Some(target) = relationships
        .veela_charm_targets()
        .find(|target| &target.actor == actor)
    else {
        return super::rejected_command("the actor is not eligible for Veela Charm".into());
    };
    let previous_resource = match derive_character_in_state(character, ruleset, state) {
        Ok(derived) => derived.resources.get(resource).copied(),
        Err(_) => None,
    };
    let Some(previous_resource) = previous_resource.filter(|uses| uses.current > 0) else {
        return super::rejected_command("no charm uses remain".into());
    };
    let dc = match charm_save_dc(character, ruleset, save_dc) {
        Ok(dc) => dc,
        Err(reason) => return super::rejected_command(reason),
    };

    let attitude = relationships.attitude(state, actor);
    let mode = if *advantage_if_hostile
        && attitude.is_some_and(|band| {
            matches!(
                band,
                crate::AttitudeBand::Hostile | crate::AttitudeBand::Adversarial
            )
        }) {
        crate::RollMode::Advantage
    } else {
        crate::RollMode::Normal
    };
    let request = DiceRollRequest {
        label: "Veela Charm: Wisdom saving throw".into(),
        dice: vec![DiceGroup {
            count: 1,
            sides: 20,
        }],
        modifier: i16::from(target.wisdom_save_modifier),
        mode,
        drop_lowest: 0,
        drop_highest: 0,
        d20_floor: None,
    };
    let Some(roll) = roll_dice(rng, &request) else {
        return super::rejected_command(
            "the target's charm saving throw could not be rolled".into(),
        );
    };
    let resisted = roll.total >= i16::from(dc);
    let current_resource = CharacterResource {
        current: previous_resource.current - 1,
        maximum: previous_resource.maximum,
    };
    let (previous_charms, current_charms) =
        match charm_history(state, actor, feature, condition, *duration_rounds, resisted) {
            Ok(history) => history,
            Err(reason) => return super::rejected_command(reason),
        };
    let event = RelationshipEvent::VeelaCharmResolved {
        actor: actor.clone(),
        feature: feature.clone(),
        resource: resource.clone(),
        previous_resource,
        current_resource,
        roll: Box::new(roll.clone()),
        dc,
        success: resisted,
        previous_charms,
        current_charms,
    };
    vec![
        GameEvent::Relationship(Box::new(event)),
        GameEvent::DiceRolled {
            roll: Box::new(roll),
        },
    ]
}
