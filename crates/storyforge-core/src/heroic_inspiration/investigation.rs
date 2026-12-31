//! Investigation-specific Heroic Inspiration planning and replay.

use super::super::resolve_scene_ability_check;
use super::{
    ChaCha8Rng, CharacterResource, ContentId, DiceRoll, GameEvent, GameState, RulesetCatalog,
    RuntimeRules, SceneChoiceSelection, apply_events_with_magic_rules_and_shop_locations,
    available_resource, rejected_command, reroll_die, rng_from_state,
};
fn investigation_roll(
    state: &GameState,
    catalog: &RulesetCatalog,
    regions: &crate::RegionRules,
    source: &crate::SecretSource,
    rng: &mut ChaCha8Rng,
) -> Option<(DiceRoll, u8)> {
    let check = source.check.as_ref()?;
    if check.stealth.is_some() || check.tags.contains(&crate::AbilityCheckTag::Passive) {
        return None;
    }
    let choice = SceneChoiceSelection {
        choice_id: source.id.to_string(),
        hidden: false,
        disabled: false,
        condition: None,
        combat: None,
        target: None,
        effects: Vec::new(),
        check: None,
    };
    let (events, _) =
        resolve_scene_ability_check(state, &choice, check, catalog, regions, rng, None).ok()?;
    let [
        GameEvent::DiceRolled { roll },
        GameEvent::AbilityCheckRolled { .. },
    ] = events.as_slice()
    else {
        return None;
    };
    Some(((**roll).clone(), check.dc))
}

pub(in crate::engine) fn investigation_preview(
    state: &GameState,
    catalog: &RulesetCatalog,
    social: &crate::SocialRules,
    source: &ContentId,
    rng: &mut ChaCha8Rng,
) -> Option<(DiceRoll, u8)> {
    available_resource(state, catalog)?;
    let source = social
        .secrets
        .available(state, &social.relationships, source)
        .ok()?;
    investigation_roll(state, catalog, &social.regions, source, rng)
}

pub(in crate::engine) fn plan_investigation(
    state: &GameState,
    rules: &RuntimeRules<'_>,
    source: &ContentId,
    die_index: usize,
    rng: &mut ChaCha8Rng,
) -> Vec<GameEvent> {
    let Some((resource, previous_resource)) = available_resource(state, rules.ruleset) else {
        return rejected_command("Heroic Inspiration is unavailable".into());
    };
    let Ok(source) = rules
        .social
        .secrets
        .available(state, &rules.social.relationships, source)
    else {
        return rejected_command("this investigation is unavailable".into());
    };
    let mut candidate = rng.clone();
    let Some((mut roll, dc)) = investigation_roll(
        state,
        rules.ruleset,
        &rules.social.regions,
        source,
        &mut candidate,
    ) else {
        return rejected_command(
            "Heroic Inspiration requires an active investigation check".into(),
        );
    };
    if die_index >= roll.dice.len() {
        return rejected_command("that die is unavailable for Heroic Inspiration".into());
    }
    let Some(replacement) = reroll_die(&mut roll, die_index, &mut candidate) else {
        return rejected_command("the inspiration die could not be rolled".into());
    };
    let success = roll.total >= i16::from(dc);
    let event = crate::SecretRules::event(source, Some(roll), None, success);
    *rng = candidate;
    vec![
        GameEvent::InvestigationHeroicInspirationChosen {
            source: source.id.clone(),
            die_index,
            resource,
            previous_resource,
            current_resource: CharacterResource {
                current: 0,
                maximum: 1,
            },
        },
        GameEvent::DiceRolled {
            roll: Box::new(replacement),
        },
        GameEvent::Secret(Box::new(event)),
    ]
}

pub(in crate::engine) fn replay_investigation(
    state: &mut GameState,
    events: &[GameEvent],
    index: usize,
    rules: &RuntimeRules<'_>,
) -> Option<usize> {
    let GameEvent::InvestigationHeroicInspirationChosen {
        source,
        die_index,
        resource,
        current_resource,
        ..
    } = events.get(index)?
    else {
        return None;
    };
    let expected = plan_investigation(state, rules, source, *die_index, &mut rng_from_state(state));
    let end = index.checked_add(expected.len())?;
    if expected.len() != 3 || events.get(index..end) != Some(expected.as_slice()) {
        return None;
    }
    let [_, replacement, GameEvent::Secret(secret)] = expected.as_slice() else {
        return None;
    };
    let mut projected = state.clone();
    projected
        .character
        .as_mut()?
        .resources
        .insert(resource.clone(), *current_resource);
    apply_events_with_magic_rules_and_shop_locations(
        &mut projected,
        std::slice::from_ref(replacement),
        rules.inventory,
        rules.loot,
        rules.ruleset,
        rules.magic,
        rules.shop_locations,
        rules.quests,
        &rules.social.regions,
    );
    crate::SecretRules::apply(&mut projected, secret);
    *state = projected;
    Some(expected.len())
}
