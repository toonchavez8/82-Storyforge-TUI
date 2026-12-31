//! Final exam command validation and check resolution.

use super::super::{
    ChaCha8Rng, GameEvent, GameState, QuestRules, RulesetCatalog, SceneChoiceSelection,
    foresight_pool_size, rejected_command,
};
use super::resolve_scene_ability_check;
pub(in crate::engine) fn handle_exam_command(
    state: &GameState,
    quests: &QuestRules,
    ruleset: &RulesetCatalog,
    regions: &crate::RegionRules,
    command: &crate::ExamCommand,
    rng: &mut ChaCha8Rng,
) -> Vec<GameEvent> {
    let definition = match crate::exam::validate_action(state, quests, command) {
        Ok(definition) => definition,
        Err(reason) => return rejected_command(reason),
    };
    let foresight = if let crate::ExamCommand::TakeWithForesight { roll_index, .. } = command {
        if foresight_pool_size(state, ruleset).is_none()
            || definition
                .check
                .tags
                .contains(&crate::AbilityCheckTag::Passive)
        {
            return rejected_command("Foresight is unavailable for this exam".into());
        }
        let Some(value) = state
            .foresight_rolls
            .get(*roll_index)
            .copied()
            .filter(|value| (1..=20).contains(value))
        else {
            return rejected_command("that Foresight roll is unavailable".into());
        };
        Some((*roll_index, value))
    } else {
        None
    };
    let check = if matches!(
        command,
        crate::ExamCommand::Take { .. } | crate::ExamCommand::TakeWithForesight { .. }
    ) {
        let choice = SceneChoiceSelection {
            choice_id: definition.id.to_string(),
            hidden: false,
            disabled: false,
            condition: None,
            combat: None,
            target: None,
            effects: Vec::new(),
            check: None,
        };
        let events = match resolve_scene_ability_check(
            state,
            &choice,
            &definition.check,
            ruleset,
            regions,
            rng,
            foresight,
        ) {
            Ok((events, _)) => events,
            Err(reason) => return rejected_command(reason),
        };
        match events.as_slice() {
            [GameEvent::PassiveAbilityCheckResolved(result)] => Some(result.clone()),
            [
                _,
                GameEvent::AbilityCheckRolled {
                    ability,
                    dc,
                    roll,
                    modifier,
                    total,
                    success,
                    dice,
                },
            ] => Some(crate::CheckResult {
                ability: *ability,
                dc: *dc,
                roll: *roll,
                modifier: *modifier,
                total: *total,
                success: *success,
                dice: dice.as_deref().cloned(),
            }),
            _ => return rejected_command("the final exam check could not be resolved".to_owned()),
        }
    } else {
        None
    };
    match crate::exam::transition(state, definition, command, check) {
        Ok(transition) => vec![GameEvent::ExamChanged(Box::new(transition))],
        Err(reason) => rejected_command(reason),
    }
}
