use super::{
    AtomicEffect, ChaCha8Rng, CharacterResource, ContentId, DiceGroup, DiceRoll, DiceRollRequest,
    GameEvent, GameState, RulesetCatalog, RuntimeRules, SceneChoiceSelection,
    apply_events_with_magic_rules_and_shop_locations, derive_current_character, rejected_command,
    resolve_scene_choice, rng_from_state, roll_dice,
};

pub(super) fn supports_scene(state: &GameState, choice: &SceneChoiceSelection) -> bool {
    state.combat.is_none()
        && choice.combat.is_none()
        && choice.check.as_ref().is_some_and(|check| {
            check.stealth.is_none() && !check.tags.contains(&crate::AbilityCheckTag::Passive)
        })
}

pub(super) fn available_resource(
    state: &GameState,
    catalog: &RulesetCatalog,
) -> Option<(ContentId, CharacterResource)> {
    let derived = derive_current_character(state, catalog).ok()??;
    super::active_character_features(state, catalog)
        .flat_map(|feature| &feature.effects)
        .find_map(|effect| {
            let AtomicEffect::HeroicInspiration { resource } = effect else {
                return None;
            };
            let current = *derived.resources.get(resource)?;
            (current.maximum == 1 && current.current == 1).then(|| (resource.clone(), current))
        })
}

fn reroll_die(
    final_roll: &mut DiceRoll,
    die_index: usize,
    rng: &mut ChaCha8Rng,
) -> Option<DiceRoll> {
    let request = DiceRollRequest {
        label: "Heroic Inspiration".into(),
        dice: vec![DiceGroup {
            count: 1,
            sides: 20,
        }],
        modifier: 0,
        mode: crate::RollMode::Normal,
        drop_lowest: 0,
        drop_highest: 0,
        d20_floor: final_roll.request.d20_floor,
    };
    let replacement = roll_dice(rng, &request)?;
    final_roll.dice[die_index].value = replacement.dice[0].value;
    let kept = match final_roll.request.mode {
        crate::RollMode::Normal => 0,
        crate::RollMode::Advantage => {
            usize::from(final_roll.dice[1].value > final_roll.dice[0].value)
        }
        crate::RollMode::Disadvantage => {
            usize::from(final_roll.dice[1].value < final_roll.dice[0].value)
        }
    };
    for (index, die) in final_roll.dice.iter_mut().enumerate() {
        die.kept = index == kept;
    }
    final_roll.total =
        i16::from(final_roll.dice[kept].value).saturating_add(final_roll.request.modifier);
    Some(replacement)
}

pub(super) fn plan(
    state: &GameState,
    catalog: &RulesetCatalog,
    relationships: &crate::RelationshipRules,
    regions: &crate::RegionRules,
    choice: &SceneChoiceSelection,
    die_index: usize,
    rng: &mut ChaCha8Rng,
) -> Vec<GameEvent> {
    if !supports_scene(state, choice) {
        return rejected_command("Heroic Inspiration is unavailable for this choice".into());
    }
    let Some((resource, previous_resource)) = available_resource(state, catalog) else {
        return rejected_command("Heroic Inspiration is unavailable".into());
    };
    let mut candidate_rng = rng.clone();
    let mut events = resolve_scene_choice(
        state,
        choice,
        catalog,
        relationships,
        regions,
        &mut candidate_rng,
        None,
    );
    let Some(roll_index) = events
        .iter()
        .position(|event| matches!(event, GameEvent::DiceRolled { .. }))
    else {
        return rejected_command("the scene check could not be previewed".into());
    };
    let GameEvent::DiceRolled { roll } = &events[roll_index] else {
        unreachable!()
    };
    let mut final_roll = (**roll).clone();
    if die_index >= final_roll.dice.len() {
        return rejected_command("that die is unavailable for Heroic Inspiration".into());
    }
    let Some(replacement) = reroll_die(&mut final_roll, die_index, &mut candidate_rng) else {
        return rejected_command("the inspiration die could not be rolled".into());
    };
    let selected = final_roll.dice.iter().find(|die| die.kept).unwrap().value;
    let Some(check_index) = events
        .iter()
        .position(|event| matches!(event, GameEvent::AbilityCheckRolled { .. }))
    else {
        return rejected_command("the scene check could not be resolved".into());
    };
    let GameEvent::AbilityCheckRolled {
        dc,
        roll,
        total,
        success,
        dice,
        ..
    } = &mut events[check_index]
    else {
        unreachable!()
    };
    *roll = selected;
    *total = final_roll.total;
    *success = final_roll.total >= i16::from(*dc);
    *dice = Some(Box::new(final_roll));
    let succeeded = *success;
    let check = choice.check.as_ref().expect("supported scene has a check");
    let target = if succeeded {
        &check.success_target
    } else {
        &check.failure_target
    };
    let target = target.clone().or_else(|| choice.target.clone());
    events.retain(|event| !matches!(event, GameEvent::SceneEntered { .. }));
    if let Some(to) = target {
        events.push(GameEvent::SceneEntered {
            from: state.active_scene.clone(),
            to,
        });
    }
    events.insert(
        roll_index + 1,
        GameEvent::DiceRolled {
            roll: Box::new(replacement),
        },
    );
    events.insert(
        0,
        GameEvent::SceneHeroicInspirationChosen {
            choice: Box::new(choice.clone()),
            die_index,
            resource,
            previous_resource,
            current_resource: CharacterResource {
                current: 0,
                maximum: 1,
            },
        },
    );
    *rng = candidate_rng;
    events
}

pub(super) fn replay(
    state: &mut GameState,
    events: &[GameEvent],
    index: usize,
    rules: &RuntimeRules<'_>,
) -> Option<usize> {
    let GameEvent::SceneHeroicInspirationChosen {
        choice,
        die_index,
        resource,
        current_resource,
        ..
    } = events.get(index)?
    else {
        return None;
    };
    let expected = plan(
        state,
        rules.ruleset,
        &rules.social.relationships,
        &rules.social.regions,
        choice,
        *die_index,
        &mut rng_from_state(state),
    );
    let end = index.checked_add(expected.len())?;
    if expected.len() < 2 || events.get(index..end) != Some(expected.as_slice()) {
        return None;
    }
    let mut projected = state.clone();
    projected
        .character
        .as_mut()?
        .resources
        .insert(resource.clone(), *current_resource);
    apply_events_with_magic_rules_and_shop_locations(
        &mut projected,
        &expected[1..],
        rules.inventory,
        rules.loot,
        rules.ruleset,
        rules.magic,
        rules.shop_locations,
        rules.quests,
        &rules.social.regions,
    );
    *state = projected;
    Some(expected.len())
}

#[cfg(test)]
mod tests {
    use rand::SeedableRng;
    use rand_chacha::ChaCha8Rng;

    use super::{DiceGroup, DiceRollRequest, reroll_die, roll_dice};
    use crate::RollMode;

    #[test]
    fn replacement_reselects_the_kept_die_for_each_roll_mode() {
        for mode in [
            RollMode::Normal,
            RollMode::Advantage,
            RollMode::Disadvantage,
        ] {
            for seed in 0..20 {
                let mut rng = ChaCha8Rng::seed_from_u64(seed);
                let request = DiceRollRequest {
                    label: "Scene check".into(),
                    dice: vec![DiceGroup {
                        count: 1,
                        sides: 20,
                    }],
                    modifier: 3,
                    mode,
                    drop_lowest: 0,
                    drop_highest: 0,
                    d20_floor: Some(10),
                };
                let original = roll_dice(&mut rng, &request).unwrap();
                for index in 0..original.dice.len() {
                    let mut result = original.clone();
                    let replacement = reroll_die(&mut result, index, &mut rng).unwrap();
                    assert_eq!(result.dice[index].value, replacement.dice[0].value);
                    assert!(result.dice[index].value >= 10);
                    let kept = result
                        .dice
                        .iter()
                        .filter(|die| die.kept)
                        .collect::<Vec<_>>();
                    assert_eq!(kept.len(), 1);
                    let expected = match mode {
                        RollMode::Normal => result.dice[0].value,
                        RollMode::Advantage => {
                            result.dice.iter().map(|die| die.value).max().unwrap()
                        }
                        RollMode::Disadvantage => {
                            result.dice.iter().map(|die| die.value).min().unwrap()
                        }
                    };
                    assert_eq!(kept[0].value, expected);
                    assert_eq!(result.total, i16::from(expected) + 3);
                }
            }
        }
    }
}
