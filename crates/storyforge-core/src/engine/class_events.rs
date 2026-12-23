//! Apply class and quest reward events in their recorded order.

use super::{
    CraftingRules, GameEvent, GameState, InventoryRules, LootRules, MagicRules, QuestFacts,
    QuestRules, QuestSchoolEvent, RulesetCatalog, advance_clock_events,
    apply_events_with_crafting_and_quest_rules, scene_effect_events,
};

pub(super) fn next_class_event_sequence(state: &GameState) -> u64 {
    state
        .class_sessions
        .values()
        .fold(1_u64, |sequence, progress| {
            sequence.saturating_add(if progress.status == crate::ClassStatus::Invited {
                1
            } else {
                2
            })
        })
}

pub(super) fn class_changed_event(
    state: &GameState,
    rules: &crate::SchoolRules,
    session: &crate::ClassSessionDefinition,
    current: crate::ClassProgress,
) -> QuestSchoolEvent {
    let source_event = next_class_event_sequence(state);
    QuestSchoolEvent::ClassChanged {
        session: session.id.clone(),
        previous: state.class_sessions.get(&session.id).copied(),
        current,
        scene_and_clock_events: class_scene_and_clock_events(state, session, current.status),
        source_event,
        points: crate::school::class_point_entries(session, current, source_event),
        training: crate::school::class_training_changes(
            rules,
            session,
            current.status,
            &state.training,
        ),
    }
}

pub(super) fn class_scene_and_clock_events(
    state: &GameState,
    session: &crate::ClassSessionDefinition,
    status: crate::ClassStatus,
) -> Vec<GameEvent> {
    if !matches!(
        status,
        crate::ClassStatus::Attended | crate::ClassStatus::Late
    ) {
        return Vec::new();
    }
    let Some(world) = state.world.as_ref() else {
        return Vec::new();
    };
    let mut projected = state.clone();
    projected.active_scene = session.scene.clone();
    let Ok(remaining) = u32::try_from(
        session
            .end_minute()
            .saturating_sub(world.clock.total_minutes),
    ) else {
        return Vec::new();
    };
    let mut events = vec![GameEvent::SceneEntered {
        from: state.active_scene.clone(),
        to: session.scene.clone(),
    }];
    events.extend(advance_clock_events(&projected, remaining));
    events
}

pub(super) fn apply_quest_school_event(
    state: &mut GameState,
    event: &QuestSchoolEvent,
    ruleset_catalog: &RulesetCatalog,
    quest_rules: &QuestRules,
) -> bool {
    let QuestSchoolEvent::ProgressChanged {
        quest,
        previous,
        current,
        transitions,
    } = event
    else {
        return apply_class_event(state, event, ruleset_catalog, quest_rules);
    };
    if state.quests.get(quest) != previous.as_ref() || transitions.is_empty() {
        return false;
    }

    let Some(definition) = quest_rules.definition(quest) else {
        return false;
    };
    let prior_progress = previous.clone().unwrap_or_default();
    let facts = QuestFacts::from_state(state);
    let Ok(mut expected) = crate::evaluate_quest(definition, &prior_progress, &facts) else {
        return false;
    };
    // Earlier quest events did not record journal timestamps. Their gameplay
    // transitions remain replayable when the quest has no deadline.
    if definition.deadline_minute.is_none() && current.last_updated_minute.is_none() {
        expected.progress.last_updated_minute = None;
    }
    if expected.progress != *current || expected.events != *transitions {
        return false;
    }

    let mut projected = state.clone();
    for transition in transitions {
        if let crate::QuestEvent::QuestRewardApplied { effect, .. } = transition {
            let Ok(reward_events) = scene_effect_events(
                &projected,
                std::slice::from_ref(effect),
                &ruleset_catalog.experience,
            ) else {
                return false;
            };
            if !apply_quest_reward_events(&mut projected, &reward_events, ruleset_catalog) {
                return false;
            }
        }
    }
    projected.quests.insert(quest.clone(), current.clone());
    *state = projected;
    true
}

pub(super) fn apply_class_event(
    state: &mut GameState,
    event: &QuestSchoolEvent,
    ruleset_catalog: &RulesetCatalog,
    rules: &QuestRules,
) -> bool {
    if state.character.is_none() {
        return false;
    }
    let QuestSchoolEvent::ClassChanged {
        session,
        previous,
        current,
        scene_and_clock_events,
        source_event,
        points,
        training,
    } = event
    else {
        return false;
    };
    let Some(definition) = rules.school().session(session) else {
        return false;
    };
    let Some(world) = state.world.as_ref() else {
        return false;
    };
    let expected_sequence = next_class_event_sequence(state);
    let expected_points =
        crate::school::class_point_entries(definition, *current, expected_sequence);
    let expected_training = crate::school::class_training_changes(
        rules.school(),
        definition,
        current.status,
        &state.training,
    );
    if state.class_sessions.get(session).copied() != *previous
        || !crate::school::valid_class_transition(
            definition,
            *previous,
            *current,
            world.clock.total_minutes,
            &world.current_location,
            &state.flags,
        )
        || (!matches!(
            current.status,
            crate::ClassStatus::Invited | crate::ClassStatus::Missed
        ) && (world.journey.is_some() || state.combat.is_some()))
        || *scene_and_clock_events
            != class_scene_and_clock_events(state, definition, current.status)
        || (*source_event != expected_sequence
            && !(*source_event == 0 && expected_points.is_empty() && expected_training.is_empty()))
        || *points != expected_points
        || *training != expected_training
    {
        return false;
    }
    let Ok(effects) = scene_effect_events(
        state,
        crate::school::class_effects(definition, current.status),
        &ruleset_catalog.experience,
    ) else {
        return false;
    };
    let mut projected = state.clone();
    if !apply_quest_reward_events(&mut projected, &effects, ruleset_catalog) {
        return false;
    }
    for change in training {
        if let Some(feature) = &change.learned_feature {
            let Some(character) = projected.character.as_mut() else {
                return false;
            };
            if crate::character_model::apply_trained_feature(character, feature, ruleset_catalog)
                .is_err()
            {
                return false;
            }
        }
        projected
            .training
            .insert(change.subject.clone(), change.current);
    }
    projected.class_sessions.insert(session.clone(), *current);
    projected.cohort_points.extend(points.iter().cloned());
    apply_events_with_crafting_and_quest_rules(
        &mut projected,
        scene_and_clock_events,
        &InventoryRules::default(),
        &LootRules::default(),
        ruleset_catalog,
        &MagicRules::default(),
        &CraftingRules::default(),
        rules,
    );
    *state = projected;
    true
}

pub(super) fn apply_quest_reward_events(
    state: &mut GameState,
    events: &[GameEvent],
    ruleset_catalog: &RulesetCatalog,
) -> bool {
    for event in events {
        match event {
            GameEvent::FlagChanged { key, value } => {
                state.flags.insert(key.clone(), *value);
            }
            GameEvent::RecipeLearned { recipe } => {
                state.known_recipes.insert(recipe.clone());
            }
            GameEvent::ExperienceAwarded(award) => {
                let Some(previous) = state.total_experience() else {
                    return false;
                };
                let Ok(expected) = ruleset_catalog
                    .experience
                    .plan_award(&award.reward, previous)
                else {
                    return false;
                };
                if expected != *award
                    || !state.claimed_experience_awards.insert(award.reward.clone())
                {
                    return false;
                }
                if let Some(character) = state.character.as_mut() {
                    character.experience = award.current;
                }
                if let Some(character) = state.player_character.as_mut() {
                    character.experience = award.current;
                }
            }
            _ => return false,
        }
    }
    true
}
