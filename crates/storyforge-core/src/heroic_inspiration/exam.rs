//! Exam-specific Heroic Inspiration planning and replay.

use super::super::handle_exam_command;
use super::{
    ChaCha8Rng, CharacterResource, DiceRoll, GameEvent, GameState, RulesetCatalog, RuntimeRules,
    apply_events_with_magic_rules_and_shop_locations, available_resource, rejected_command,
    reroll_die, rng_from_state,
};
fn exam_attempt(
    state: &GameState,
    catalog: &RulesetCatalog,
    quests: &crate::QuestRules,
    regions: &crate::RegionRules,
    command: &crate::ExamCommand,
    rng: &mut ChaCha8Rng,
) -> Option<crate::ExamTransition> {
    if !matches!(command, crate::ExamCommand::Take { .. }) {
        return None;
    }
    let definition = crate::exam::validate_action(state, quests, command).ok()?;
    if definition
        .check
        .tags
        .contains(&crate::AbilityCheckTag::Passive)
    {
        return None;
    }
    let events = handle_exam_command(state, quests, catalog, regions, command, rng);
    let [GameEvent::ExamChanged(transition)] = events.as_slice() else {
        return None;
    };
    transition.current.result.as_ref()?.check.dice.as_ref()?;
    Some((**transition).clone())
}

pub(in crate::engine) fn exam_preview(
    state: &GameState,
    catalog: &RulesetCatalog,
    quests: &crate::QuestRules,
    regions: &crate::RegionRules,
    command: &crate::ExamCommand,
    rng: &mut ChaCha8Rng,
) -> Option<(DiceRoll, u8)> {
    available_resource(state, catalog)?;
    let transition = exam_attempt(state, catalog, quests, regions, command, rng)?;
    let check = &transition.current.result.as_ref()?.check;
    Some((check.dice.clone()?, check.dc))
}

pub(in crate::engine) fn plan_exam(
    state: &GameState,
    rules: &RuntimeRules<'_>,
    command: &crate::ExamCommand,
    die_index: usize,
    rng: &mut ChaCha8Rng,
) -> Vec<GameEvent> {
    let Some((resource, previous_resource)) = available_resource(state, rules.ruleset) else {
        return rejected_command("Heroic Inspiration is unavailable".into());
    };
    let mut candidate = rng.clone();
    let Some(transition) = exam_attempt(
        state,
        rules.ruleset,
        rules.quests,
        &rules.social.regions,
        command,
        &mut candidate,
    ) else {
        return rejected_command("this active exam check is unavailable".into());
    };
    let Some(mut check) = transition.current.result.map(|result| result.check) else {
        return rejected_command("this exam has no final check".into());
    };
    let Some(mut roll) = check.dice.take() else {
        return rejected_command("this exam has no active roll".into());
    };
    if die_index >= roll.dice.len() {
        return rejected_command("that die is unavailable for Heroic Inspiration".into());
    }
    let Some(replacement) = reroll_die(&mut roll, die_index, &mut candidate) else {
        return rejected_command("the inspiration die could not be rolled".into());
    };
    check.roll = roll.dice.iter().find(|die| die.kept).unwrap().value;
    check.total = roll.total;
    check.success = roll.total >= i16::from(check.dc);
    check.dice = Some(roll);
    let Ok(definition) = crate::exam::validate_action(state, rules.quests, command) else {
        return rejected_command("this exam is unavailable".into());
    };
    let Ok(transition) = crate::exam::transition(state, definition, command, Some(check)) else {
        return rejected_command("the exam score could not be calculated".into());
    };
    *rng = candidate;
    vec![
        GameEvent::ExamHeroicInspirationChosen {
            command: Box::new(command.clone()),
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
        GameEvent::ExamChanged(Box::new(transition)),
    ]
}

pub(in crate::engine) fn replay_exam(
    state: &mut GameState,
    events: &[GameEvent],
    index: usize,
    rules: &RuntimeRules<'_>,
) -> Option<usize> {
    let GameEvent::ExamHeroicInspirationChosen {
        command,
        die_index,
        resource,
        current_resource,
        ..
    } = events.get(index)?
    else {
        return None;
    };
    let expected = plan_exam(
        state,
        rules,
        command,
        *die_index,
        &mut rng_from_state(state),
    );
    let end = index.checked_add(expected.len())?;
    if expected.len() != 3 || events.get(index..end) != Some(expected.as_slice()) {
        return None;
    }
    let [_, replacement, GameEvent::ExamChanged(transition)] = expected.as_slice() else {
        return None;
    };
    let check = &transition.current.result.as_ref()?.check;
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
    projected.rng_counter = projected
        .rng_counter
        .saturating_add(u64::try_from(check.dice.as_ref()?.dice.len()).ok()?);
    projected.last_check = Some(check.clone());
    if let Some(flag) = &transition.consequence_flag {
        projected.flags.insert(flag.clone(), 1);
    }
    projected.exams.insert(
        transition.command.exam().clone(),
        transition.current.clone(),
    );
    *state = projected;
    Some(expected.len())
}
