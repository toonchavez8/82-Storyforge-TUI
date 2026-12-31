//! Ordered replay for item use, crafting, and item identification.

use super::super::super::{
    CraftingEvent, CraftingInput, GameEvent, GameState, magic_item_identification,
    potion_deconstruction,
};
use super::super::{replay_craft_completion, replay_item_use};
use super::ReplayContext;

pub(super) enum Step {
    /// No item or crafting handler owns the current batch entry.
    Unhandled,
    /// This module validated and applied a batch beginning at the current index.
    Applied(usize),
    /// The event matched this module, but its recorded batch was invalid.
    Invalid,
}

/// Replays item and crafting commands in their original dispatcher order.
pub(super) fn replay(
    state: &mut GameState,
    events: &[GameEvent],
    index: usize,
    context: &ReplayContext<'_, '_>,
) -> Step {
    let runtime_rules = context.runtime_rules;
    if let Some(GameEvent::Item(item)) = events.get(index)
        && let Some(instance) = match item.as_ref() {
            crate::ItemEvent::ItemUsed(resolution) => Some(resolution.item.instance_id),
            crate::ItemEvent::ItemStabilized(resolution) => Some(resolution.item.instance_id),
            crate::ItemEvent::ItemConditionRemoved(resolution) => Some(resolution.item.instance_id),
            crate::ItemEvent::ItemTimedConditionApplied(resolution) => {
                Some(resolution.item.instance_id)
            }
            _ => None,
        }
    {
        let Some(applied_count) = replay_item_use(state, events, index, runtime_rules, instance)
        else {
            return Step::Invalid;
        };
        return Step::Applied(applied_count);
    }

    if let Some(GameEvent::Crafting(crafting_event)) = events.get(index)
        && let CraftingEvent::CraftCompleted {
            recipe,
            ingredient_quality,
            check,
            ..
        } = crafting_event.as_ref()
    {
        let input = if let Some(grade) = ingredient_quality {
            CraftingInput::IngredientQuality(*grade)
        } else if let Some(index) = check.as_ref().and_then(|check| check.foresight_index) {
            CraftingInput::Foresight(index)
        } else {
            CraftingInput::Standard
        };
        let Some(applied_count) =
            replay_craft_completion(state, events, index, runtime_rules, recipe, input)
        else {
            return Step::Invalid;
        };
        return Step::Applied(applied_count);
    }

    if matches!(events.get(index), Some(GameEvent::PotionDeconstructed(_))) {
        let Some(applied_count) =
            potion_deconstruction::replay(state, events, index, runtime_rules)
        else {
            return Step::Invalid;
        };
        return Step::Applied(applied_count);
    }
    if matches!(
        events.get(index),
        Some(GameEvent::MagicItemIdentified { .. })
    ) {
        let Some(applied_count) =
            magic_item_identification::replay(state, events, index, runtime_rules)
        else {
            return Step::Invalid;
        };
        return Step::Applied(applied_count);
    }
    Step::Unhandled
}
