//! Route scenes commands.

use super::{
    ChaCha8Rng, CommandRoute, GameCommand, GameEvent, GameState, RuntimeRules,
    handle_choice_navigation, heroic_inspiration, rejected_command, resolve_scene_choice,
};

// Each route receives only commands selected by the parent dispatcher.
pub(super) fn route(
    state: &GameState,
    command: &GameCommand,
    runtime_rules: &RuntimeRules<'_>,
    rng: &mut ChaCha8Rng,
) -> CommandRoute {
    CommandRoute::Continue(match command {
        GameCommand::SelectNextChoice { choice_count }
        | GameCommand::SelectPreviousChoice { choice_count } => {
            handle_choice_navigation(state, command, *choice_count)
        }
        GameCommand::InstallCharacter { character } => {
            if state.player_character.is_some() {
                vec![GameEvent::CommandRejected {
                    reason: "a player character is already installed".to_owned(),
                }]
            } else {
                vec![GameEvent::CharacterInstalled {
                    character: character.clone(),
                }]
            }
        }
        GameCommand::InstallCharacterAggregate { character } => {
            if state.character.is_some() {
                vec![GameEvent::CommandRejected {
                    reason: "a generic character aggregate is already installed".to_owned(),
                }]
            } else if let Err(error) = state.money.checked_add(character.starting_money) {
                rejected_command(error.to_string())
            } else {
                vec![GameEvent::CharacterAggregateInstalled {
                    character: character.clone(),
                }]
            }
        }
        GameCommand::ChooseDeferredRecipe { category, option } => {
            match crate::recipe_choices::plan_choice(state, runtime_rules.ruleset, category, option)
            {
                Ok((_, recipe)) => vec![GameEvent::CharacterRecipeChoiceSelected {
                    category: category.clone(),
                    option: option.clone(),
                    recipe,
                }],
                Err(reason) => rejected_command(reason),
            }
        }
        GameCommand::ChooseDeferredFeature { category, option } => {
            match crate::feature_choices::plan_choice(
                state,
                runtime_rules.ruleset,
                category,
                option,
            ) {
                Ok(_) => vec![GameEvent::CharacterFeatureChoiceSelected {
                    category: category.clone(),
                    option: option.clone(),
                }],
                Err(reason) => rejected_command(reason),
            }
        }
        GameCommand::InstallWorld { world } => {
            if state.world.is_some() {
                vec![GameEvent::CommandRejected {
                    reason: "campaign world data is already installed".to_owned(),
                }]
            } else {
                vec![GameEvent::WorldInstalled {
                    world: world.clone(),
                }]
            }
        }
        GameCommand::ChooseSceneChoice { choice } => resolve_scene_choice(
            state,
            choice,
            runtime_rules.ruleset,
            &runtime_rules.social.relationships,
            &runtime_rules.social.regions,
            rng,
            None,
        ),
        GameCommand::ChooseSceneChoiceWithForesight { choice, roll_index } => resolve_scene_choice(
            state,
            choice,
            runtime_rules.ruleset,
            &runtime_rules.social.relationships,
            &runtime_rules.social.regions,
            rng,
            Some(*roll_index),
        ),
        GameCommand::ChooseSceneChoiceWithHeroicInspiration { choice, die_index } => {
            heroic_inspiration::plan(
                state,
                runtime_rules.ruleset,
                &runtime_rules.social.relationships,
                &runtime_rules.social.regions,
                choice,
                *die_index,
                rng,
            )
        }
        _ => unreachable!("command routed to the wrong handler"),
    })
}
