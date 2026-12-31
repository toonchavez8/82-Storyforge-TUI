//! Replays quests events.

use super::super::super::{
    GameEvent, QuestSchoolEvent, apply_quest_school_event, handle_exam_command,
};
use super::super::rng_from_state;
use super::{ReplayContext, ReplayStep};

pub(super) fn apply(
    context: &mut ReplayContext<'_>,
    _event_index: usize,
    event: &GameEvent,
) -> ReplayStep {
    let state = &mut *context.state;
    let inventory_rules = context.inventory_rules;
    let ruleset_catalog = context.ruleset_catalog;
    let quest_rules = context.quest_rules;
    let regions = context.regions;
    match event {
        GameEvent::QuestSchool(quest_event) => {
            if let QuestSchoolEvent::ProgressChanged {
                quest, previous, ..
            } = quest_event.as_ref()
                && previous
                    .as_ref()
                    .is_none_or(|progress| progress.state == crate::QuestState::Hidden)
                && !regions.mission_available(state, quest)
            {
                return ReplayStep::Stop;
            }
            let _ = apply_quest_school_event(state, quest_event, ruleset_catalog, quest_rules);
        }
        GameEvent::PuzzleChanged(transition) => {
            let _ = crate::puzzle::apply(state, transition, quest_rules, inventory_rules);
        }
        GameEvent::ExamChanged(transition) => {
            let expected = handle_exam_command(
                state,
                quest_rules,
                ruleset_catalog,
                regions,
                &transition.command,
                &mut rng_from_state(state),
            );
            if matches!(expected.as_slice(), [GameEvent::ExamChanged(event)] if event == transition)
            {
                if let Some(result) = &transition.current.result {
                    if let crate::ExamCommand::TakeWithForesight { roll_index, .. } =
                        &transition.command
                    {
                        state.foresight_rolls.remove(*roll_index);
                        if let Some(dice) = &result.check.dice {
                            state.rng_counter = state.rng_counter.saturating_add(
                                u64::try_from(dice.dice.len().saturating_sub(1))
                                    .unwrap_or(u64::MAX),
                            );
                        }
                    } else if let Some(dice) = &result.check.dice {
                        state.rng_counter = state
                            .rng_counter
                            .saturating_add(u64::try_from(dice.dice.len()).unwrap_or(u64::MAX));
                    }
                    state.last_check = Some(result.check.clone());
                }
                if let Some(flag) = &transition.consequence_flag {
                    state.flags.insert(flag.clone(), 1);
                }
                state.exams.insert(
                    transition.command.exam().clone(),
                    transition.current.clone(),
                );
            }
        }
        // Deconstruction requires the full crafting catalog and its paired
        // spell event. The outer replay path validates and applies both.
        GameEvent::PotionDeconstructed(_)
        | GameEvent::MagicItemIdentified { .. }
        | GameEvent::Campaign(_)
        | GameEvent::Relationship(_)
        | GameEvent::Faction(_)
        | GameEvent::Region(_)
        | GameEvent::CompanionWorld(_)
        | GameEvent::Companion(_)
        | GameEvent::Secret(_) => return ReplayStep::Stop,
        GameEvent::ForesightAdjustedSpellCastChosen { .. }
        | GameEvent::ForesightSpellCastChosen { .. }
        | GameEvent::ForesightCombatActionChosen { .. }
        | GameEvent::ForesightOpponentCheckChosen { .. }
        | GameEvent::ForesightAdditionalOpponentAttackChosen { .. }
        | GameEvent::CombatHitPointsSensed { .. }
        | GameEvent::RestInterrupted { .. }
        | GameEvent::CombatOpeningSurpriseResolved { .. }
        | GameEvent::ShortRestSpellExchange { .. }
        | GameEvent::LongRestCantripExchange { .. }
        | GameEvent::LongRestPreparation { .. }
        | GameEvent::Crafting(_)
        | GameEvent::CombatActionDeclared { .. }
        | GameEvent::SustainedSpellActionResolved { .. }
        | GameEvent::CombatEscapeResolved { .. }
        | GameEvent::CombatReactionChosen { .. }
        | GameEvent::HeadmasterActionChosen { .. }
        | GameEvent::CombatAiDecision { .. }
        | GameEvent::StealthOpeningResolved { .. }
        | GameEvent::SceneHeroicInspirationChosen { .. }
        | GameEvent::InvestigationHeroicInspirationChosen { .. }
        | GameEvent::CipherHeroicInspirationChosen { .. }
        | GameEvent::ExamHeroicInspirationChosen { .. }
        | GameEvent::CraftHeroicInspirationChosen { .. }
        | GameEvent::PotionHeroicInspirationChosen { .. }
        | GameEvent::CommandRejected { .. } => {}

        _ => unreachable!("event routed to the wrong replay handler"),
    }
    ReplayStep::Applied
}
