//! Route crafting commands.

use super::{
    ChaCha8Rng, CommandRoute, CraftingInput, GameCommand, GameState, RuntimeRules,
    handle_game_crafting_command, heroic_inspiration, investigate_secret,
    magic_item_identification, potion_deconstruction,
};

// Each route receives only commands selected by the parent dispatcher.
pub(super) fn route(
    state: &GameState,
    command: &GameCommand,
    runtime_rules: &RuntimeRules<'_>,
    rng: &mut ChaCha8Rng,
) -> CommandRoute {
    CommandRoute::Continue(match command {
        GameCommand::LevelUp(selection) => {
            crate::level_up::handle_level_up(state, runtime_rules.ruleset, selection, rng)
        }
        GameCommand::CraftRecipe { recipe } => handle_game_crafting_command(
            state,
            runtime_rules.inventory,
            runtime_rules.ruleset,
            runtime_rules.crafting,
            recipe,
            CraftingInput::Standard,
            rng,
        ),
        GameCommand::CraftRecipeWithForesight { recipe, roll_index } => {
            handle_game_crafting_command(
                state,
                runtime_rules.inventory,
                runtime_rules.ruleset,
                runtime_rules.crafting,
                recipe,
                CraftingInput::Foresight(*roll_index),
                rng,
            )
        }
        GameCommand::CraftRecipeWithHeroicInspiration { recipe, die_index } => {
            handle_game_crafting_command(
                state,
                runtime_rules.inventory,
                runtime_rules.ruleset,
                runtime_rules.crafting,
                recipe,
                CraftingInput::Inspiration(*die_index),
                rng,
            )
        }
        GameCommand::CraftRecipeWithIngredientQuality {
            recipe,
            ingredient_quality,
        } => handle_game_crafting_command(
            state,
            runtime_rules.inventory,
            runtime_rules.ruleset,
            runtime_rules.crafting,
            recipe,
            CraftingInput::IngredientQuality(*ingredient_quality),
            rng,
        ),
        GameCommand::DeconstructPotion { item, slot_level } => potion_deconstruction::handle(
            state,
            runtime_rules,
            *item,
            *slot_level,
            potion_deconstruction::AnalysisInput::Standard,
            rng,
        ),
        GameCommand::DeconstructPotionWithForesight {
            item,
            slot_level,
            roll_index,
        } => potion_deconstruction::handle(
            state,
            runtime_rules,
            *item,
            *slot_level,
            potion_deconstruction::AnalysisInput::Foresight(*roll_index),
            rng,
        ),
        GameCommand::DeconstructPotionWithHeroicInspiration {
            item,
            slot_level,
            die_index,
        } => potion_deconstruction::handle(
            state,
            runtime_rules,
            *item,
            *slot_level,
            potion_deconstruction::AnalysisInput::Inspiration(*die_index),
            rng,
        ),
        GameCommand::IdentifyMagicItem { item, slot_level } => {
            magic_item_identification::handle(state, runtime_rules, *item, *slot_level)
        }
        GameCommand::InvestigateSecret { source } => {
            investigate_secret(state, runtime_rules, source, None, rng)
        }
        GameCommand::InvestigateSecretWithForesight { source, roll_index } => {
            investigate_secret(state, runtime_rules, source, Some(*roll_index), rng)
        }
        GameCommand::InvestigateSecretWithHeroicInspiration { source, die_index } => {
            heroic_inspiration::plan_investigation(state, runtime_rules, source, *die_index, rng)
        }
        _ => unreachable!("command routed to the wrong handler"),
    })
}
