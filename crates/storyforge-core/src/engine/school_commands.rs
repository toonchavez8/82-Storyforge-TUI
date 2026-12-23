//! Resolve school commands and their event batches.

use super::{
    GameEvent, GameState, QuestRules, QuestSchoolCommand, RulesetCatalog, apply_quest_school_event,
    class_changed_event, rejected_command,
};

pub(super) fn handle_school_command(
    state: &GameState,
    ruleset_catalog: &RulesetCatalog,
    rules: &QuestRules,
    command: &QuestSchoolCommand,
) -> Vec<GameEvent> {
    let Some(world) = state.world.as_ref() else {
        return rejected_command("school sessions require a world clock".to_owned());
    };
    if state.character.is_none() {
        return rejected_command("a character is required for school sessions".to_owned());
    }
    let now = world.clock.total_minutes;
    let mut projected = state.clone();
    let mut events = Vec::new();
    if matches!(command, QuestSchoolCommand::UpdateClasses) {
        loop {
            let next = rules
                .school()
                .iter()
                .filter_map(|session| {
                    crate::school::scheduled_class_transition(
                        session,
                        projected.class_sessions.get(&session.id).copied(),
                        now,
                    )
                    .map(|current| (session, current))
                })
                .min_by_key(|(session, current)| (current.at_minute, session.id.clone()));
            let Some((session, current)) = next else {
                break;
            };
            let event = class_changed_event(&projected, rules.school(), session, current);
            if !apply_quest_school_event(&mut projected, &event, ruleset_catalog, rules) {
                return rejected_command("class schedule could not be applied".to_owned());
            }
            events.push(GameEvent::QuestSchool(Box::new(event)));
        }
        return events;
    }
    if world.journey.is_some() || state.combat.is_some() {
        return rejected_command(
            "class actions are unavailable during travel or a duel".to_owned(),
        );
    }
    let (id, status) = match command {
        QuestSchoolCommand::AttendClass { session } => (
            session,
            if rules
                .school()
                .session(session)
                .is_some_and(|definition| now == definition.start_minute)
            {
                crate::ClassStatus::Attended
            } else {
                crate::ClassStatus::Late
            },
        ),
        QuestSchoolCommand::SkipClass { session } => (session, crate::ClassStatus::Skipped),
        QuestSchoolCommand::ExcuseClass { session } => (session, crate::ClassStatus::Excused),
        _ => return rejected_command("invalid school command".to_owned()),
    };
    let Some(session) = rules.school().session(id) else {
        return rejected_command(format!("unknown class session `{id}`"));
    };
    let event = class_changed_event(
        state,
        rules.school(),
        session,
        crate::ClassProgress {
            status,
            at_minute: now,
        },
    );
    if !apply_quest_school_event(&mut projected, &event, ruleset_catalog, rules) {
        return rejected_command("class action is unavailable at this time or location".to_owned());
    }
    events.push(GameEvent::QuestSchool(Box::new(event)));
    events
}
