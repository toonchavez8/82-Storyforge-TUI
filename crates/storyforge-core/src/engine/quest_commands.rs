//! Validate quest commands and plan quest events.

use super::{
    GameEvent, GameState, QuestFacts, QuestRules, QuestSchoolCommand, QuestSchoolEvent,
    RulesetCatalog, apply_quest_school_event, handle_school_command, rejected_command,
};

pub(super) fn handle_game_quest_command(
    state: &GameState,
    ruleset_catalog: &RulesetCatalog,
    quest_rules: &QuestRules,
    regions: &crate::RegionRules,
    command: &QuestSchoolCommand,
) -> Vec<GameEvent> {
    let definitions = match command {
        QuestSchoolCommand::StartQuest { quest } => {
            if !regions.mission_available(state, quest) {
                return rejected_command(
                    "the region has not granted access to this mission".into(),
                );
            }
            let Some(definition) = quest_rules.definition(quest) else {
                return rejected_command(format!(
                    "quest `{quest}` is not defined by this campaign"
                ));
            };
            if state
                .quests
                .get(quest)
                .is_some_and(|progress| progress.state != crate::QuestState::Hidden)
            {
                return rejected_command(format!("quest `{quest}` is already active or terminal"));
            }
            vec![definition]
        }
        QuestSchoolCommand::ReevaluateQuests => quest_rules.iter().collect(),
        _ => return handle_school_command(state, ruleset_catalog, quest_rules, command),
    };
    if definitions.is_empty() {
        return Vec::new();
    }
    let mut projected = state.clone();

    let mut events = Vec::new();
    // Only completion rewards can change a fact during this command. Each quest
    // completes once, so one additional pass per quest covers reward chains.
    for _ in 0..=definitions.len() {
        let flags_before = projected.flags.clone();
        for definition in &definitions {
            let previous = projected.quests.get(&definition.id).cloned();
            let progress = previous.clone().unwrap_or_default();
            if progress.state == crate::QuestState::Hidden
                && !regions.mission_available(&projected, &definition.id)
            {
                continue;
            }
            let facts = QuestFacts::from_state(&projected);
            let evaluation = match crate::evaluate_quest(definition, &progress, &facts) {
                Ok(evaluation) => evaluation,
                Err(error) => {
                    return rejected_command(format!("quest evaluation failed: {error}"));
                }
            };
            if evaluation.events.is_empty() {
                if events.is_empty() && matches!(command, QuestSchoolCommand::StartQuest { .. }) {
                    return rejected_command("quest start conditions are not met".to_owned());
                }
                continue;
            }
            let event = QuestSchoolEvent::ProgressChanged {
                quest: definition.id.clone(),
                previous,
                current: evaluation.progress,
                transitions: evaluation.events,
            };
            if !apply_quest_school_event(&mut projected, &event, ruleset_catalog, quest_rules) {
                return rejected_command(
                    "quest progress or reward effects could not be applied".to_owned(),
                );
            }
            events.push(GameEvent::QuestSchool(Box::new(event)));
        }
        if matches!(command, QuestSchoolCommand::StartQuest { .. })
            || projected.flags == flags_before
        {
            break;
        }
    }
    events
}
