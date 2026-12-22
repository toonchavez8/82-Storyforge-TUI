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
        super::resolve_scene_ability_check(state, &choice, check, catalog, regions, rng, None)
            .ok()?;
    let [
        GameEvent::DiceRolled { roll },
        GameEvent::AbilityCheckRolled { .. },
    ] = events.as_slice()
    else {
        return None;
    };
    Some(((**roll).clone(), check.dc))
}

pub(super) fn investigation_preview(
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

pub(super) fn plan_investigation(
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

pub(super) fn replay_investigation(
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

    fn investigation_sources(source: &crate::SecretSource) -> Vec<crate::SecretSource> {
        let mut passive = source.clone();
        passive.id = crate::ContentId::new("test.source.passive").unwrap();
        passive
            .check
            .as_mut()
            .unwrap()
            .tags
            .push(crate::AbilityCheckTag::Passive);
        let mut automatic = source.clone();
        automatic.id = crate::ContentId::new("test.source.automatic").unwrap();
        automatic.check = None;
        vec![source.clone(), passive, automatic]
    }

    fn investigation_fixture() -> (
        crate::GameState,
        crate::RulesetCatalog,
        crate::SocialRules,
        crate::ContentId,
    ) {
        use crate::{
            Ability, AbilityCheckDefinition, ActorDefinition, AtomicEffect, AttitudeBand,
            AttitudeProfile, AttitudeThreshold, AttitudeWeight, CharacterAggregate,
            CharacterResource, ContentId, FeatureDefinition, GameState, RelationshipAxis,
            RelationshipRules, RuleFormula, RulesetCatalog, SecretConfidence, SecretDefinition,
            SecretKnowledge, SecretRules, SecretSource, SocialRules,
        };
        let id = |value: &str| ContentId::new(value).unwrap();
        let actor = ActorDefinition {
            id: id("test.actor.keeper"),
            name: "Keeper".into(),
            pronouns: "they/them".into(),
            relationship: std::collections::BTreeMap::new(),
            attitude: AttitudeProfile {
                weights: vec![AttitudeWeight {
                    axis: RelationshipAxis::Trust,
                    weight: 1,
                }],
                thresholds: vec![AttitudeThreshold {
                    minimum: -5,
                    band: AttitudeBand::Cold,
                }],
            },
        };
        let mut social = SocialRules {
            relationships: RelationshipRules::new(vec![actor], vec![], vec![]).unwrap(),
            ..SocialRules::default()
        };
        let source = SecretSource {
            id: id("test.source.chart"),
            secret: id("test.secret.chart"),
            actor: id("test.actor.keeper"),
            scene: id("test.scene"),
            label: "Ask the keeper".into(),
            knowledge: SecretKnowledge::Knows,
            confidence: SecretConfidence::Confirmed,
            testimony: "The chart is current.".into(),
            when: vec![],
            check: Some(AbilityCheckDefinition {
                ability: Ability::Wisdom,
                skill: None,
                tags: vec![],
                dc: 12,
                stealth: None,
                mode: RollMode::Advantage,
                modifier: 0,
                success_target: None,
                failure_target: None,
            }),
            failure: None,
        };
        social.secrets = SecretRules::new(
            vec![SecretDefinition {
                id: source.secret.clone(),
                title: "The chart".into(),
            }],
            investigation_sources(&source),
            &social.relationships,
        )
        .unwrap();
        let feature = id("test.feature.inspiration");
        let resource = id("test.resource.inspiration");
        let mut catalog = RulesetCatalog::default();
        catalog.features.push(FeatureDefinition {
            id: feature.clone(),
            title: "Inspiration".into(),
            description: String::new(),
            prerequisites: vec![],
            effects: vec![
                AtomicEffect::GrantResource {
                    resource: resource.clone(),
                    maximum: RuleFormula::Constant(1),
                },
                AtomicEffect::HeroicInspiration {
                    resource: resource.clone(),
                },
            ],
        });
        let mut character = CharacterAggregate::new(id("test.rules"), String::new());
        character.features.insert(feature);
        character.resources.insert(
            resource,
            CharacterResource {
                current: 1,
                maximum: 1,
            },
        );
        let mut state = GameState::new(id("test.scene"));
        state.character = Some(character);
        (state, catalog, social, source.id)
    }

    #[test]
    fn investigation_rerolls_validate_replay_and_reject_ineligible_checks() {
        use crate::{GameCommand, GameEngine, GameEvent, GameState};
        let (state, catalog, social, source) = investigation_fixture();
        let mut engine = GameEngine::new_with_ruleset(
            state.clone(),
            42,
            crate::InventoryRules::default(),
            catalog.clone(),
        )
        .with_social_rules(social.clone());
        let initial = engine.state().clone();
        assert_eq!(
            engine
                .investigation_inspiration_preview(&source)
                .unwrap()
                .0
                .dice
                .len(),
            2
        );
        assert_eq!(engine.state(), &initial);
        for (source, die_index) in [
            (crate::ContentId::new("test.source.passive").unwrap(), 0),
            (crate::ContentId::new("test.source.automatic").unwrap(), 0),
            (source.clone(), 2),
        ] {
            let events = engine.dispatch(GameCommand::InvestigateSecretWithHeroicInspiration {
                source,
                die_index,
            });
            assert!(matches!(
                events.as_slice(),
                [GameEvent::CommandRejected { .. }]
            ));
            assert_eq!(engine.state().rng_counter, state.rng_counter);
            assert_eq!(engine.state().character, state.character);
        }
        let before = engine.state().clone();
        let events = engine.dispatch(GameCommand::InvestigateSecretWithHeroicInspiration {
            source,
            die_index: 1,
        });
        assert!(matches!(
            events.as_slice(),
            [
                GameEvent::InvestigationHeroicInspirationChosen { die_index: 1, .. },
                GameEvent::DiceRolled { .. },
                GameEvent::Secret(_),
            ]
        ));
        assert_eq!(engine.state().rng_counter, before.rng_counter + 3);
        assert_ne!(engine.state().character, before.character);
        let replay = |target: &mut GameState, events: &[GameEvent]| {
            crate::apply_events_with_social_rules(
                target,
                events,
                &crate::InventoryRules::default(),
                &crate::LootRules::default(),
                &catalog,
                &crate::MagicRules::default(),
                &crate::CraftingRules::default(),
                None,
                &crate::QuestRules::default(),
                &social,
            );
        };
        let mut restored = before.clone();
        replay(&mut restored, &events);
        assert_eq!(restored.character, engine.state().character);
        assert_eq!(restored.secrets, engine.state().secrets);
        assert_eq!(restored.rng_counter, engine.state().rng_counter);
        let mut forged = events;
        let GameEvent::Secret(secret) = &mut forged[2] else {
            unreachable!()
        };
        secret.success = !secret.success;
        let mut rejected = before.clone();
        replay(&mut rejected, &forged);
        assert_eq!(rejected, before);
        let mut truncated = before.clone();
        replay(&mut truncated, &forged[..2]);
        assert_eq!(truncated, before);
    }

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
