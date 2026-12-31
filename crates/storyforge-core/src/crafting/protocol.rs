//! Serializable crafting requests, replay events, and typed failures.
//!
//! Keeping the protocol together preserves the existing public API while
//! separating save-relevant event shapes from recipe resolution logic.

use serde::{Deserialize, Serialize};

use super::{CraftOutcome, CraftingCheckResult, IngredientQuality, IngredientRequirement};
use crate::{ContentId, InventoryError, ItemInstance, ItemInstanceId};

/// A request to complete one recipe after its check has been resolved.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum CraftingCommand {
    /// Consume the recipe ingredients and create the selected result tier.
    CompleteCraft {
        /// Recipe to complete.
        recipe: ContentId,
        /// Outcome resolved by the authoritative check flow, or `Standard` for
        /// a deterministic recipe without a check.
        outcome: CraftOutcome,
    },
    /// Completes a recipe whose outcome is determined by an assessed input grade.
    CompleteCraftWithIngredientQuality {
        /// Recipe to complete.
        recipe: ContentId,
        /// Result tier resolved by the authoritative rules engine.
        outcome: CraftOutcome,
        /// GM-assessed grade supplied to the source-defined matrix.
        ingredient_quality: IngredientQuality,
    },
}

/// Serializable result of one crafting request.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum CraftingEvent {
    /// Ingredients were consumed and these deterministic instances were made.
    CraftCompleted {
        /// Recipe that was completed.
        recipe: ContentId,
        /// Result tier selected by the check flow, or `Standard` when no check is
        /// configured for the recipe.
        outcome: CraftOutcome,
        /// Exact stack changes applied.
        consumed: Vec<IngredientRequirement>,
        /// Created instances, including their deterministic identities.
        created_items: Vec<ItemInstance>,
        /// Check used by the authoritative root crafting command.
        #[serde(default)]
        check: Option<CraftingCheckResult>,
        /// Elapsed in-game time for root crafting commands.
        #[serde(default)]
        duration_minutes: u32,
        /// Input grade used by a deterministic quality matrix, if any.
        #[serde(default)]
        ingredient_quality: Option<IngredientQuality>,
    },
    /// The request failed before any inventory change.
    CraftCommandRejected {
        /// Human-readable rejection reason.
        reason: String,
    },
}

/// Failures from recipe registration, execution, or event application.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum CraftingError {
    /// Deconstruction needs a single standard output and a valid difficulty.
    #[error("recipe '{0}' has an invalid deconstruction profile")]
    InvalidDeconstruction(ContentId),
    /// Two recipes cannot be learned from the same item definition.
    #[error("item '{0}' has multiple deconstruction recipes")]
    DuplicateDeconstructionItem(ContentId),
    /// A recipe permission has an empty flag or description.
    #[error("recipe '{0}' has an invalid permission requirement")]
    InvalidPermission(ContentId),
    /// A recipe has no ingredients.
    #[error("recipe '{0}' must consume at least one ingredient")]
    EmptyIngredients(ContentId),
    /// A required ingredient has a zero quantity.
    #[error("recipe '{recipe}' requires zero copies of ingredient '{item}'")]
    ZeroIngredientQuantity {
        /// Recipe with the invalid requirement.
        recipe: ContentId,
        /// Ingredient with the invalid quantity.
        item: ContentId,
    },
    /// One recipe lists the same ingredient more than once.
    #[error("recipe '{recipe}' lists ingredient '{item}' more than once")]
    DuplicateIngredient {
        /// Recipe with the duplicate requirement.
        recipe: ContentId,
        /// Repeated ingredient.
        item: ContentId,
    },
    /// A result tier would create no item.
    #[error("recipe '{recipe}' has no items for outcome {outcome:?}")]
    EmptyOutcome {
        /// Recipe with the missing result.
        recipe: ContentId,
        /// Result tier without an item.
        outcome: CraftOutcome,
    },
    /// A result item's quality does not match its recipe outcome tier.
    #[error("recipe '{recipe}' outcome {outcome:?} assigns the wrong quality to '{item}'")]
    OutcomeQualityMismatch {
        /// Recipe with the invalid output.
        recipe: ContentId,
        /// Tier containing the invalid output.
        outcome: CraftOutcome,
        /// Output item with mismatched quality.
        item: ContentId,
    },
    /// A recipe ID was already registered.
    #[error("recipe '{0}' is already registered")]
    DuplicateRecipe(ContentId),
    /// A requested recipe is not registered.
    #[error("recipe '{0}' is not available")]
    RecipeNotFound(ContentId),
    /// A recipe needs a check definition before root crafting can use it.
    #[error("recipe '{0}' has no crafting check")]
    MissingCheck(ContentId),
    /// A recipe check has an unsupported difficulty class or exceptional margin.
    #[error("recipe '{0}' has an invalid crafting check")]
    InvalidCheck(ContentId),
    /// A matrix-based recipe cannot also use a dice check.
    #[error("recipe '{0}' cannot combine an ingredient-quality matrix with a crafting check")]
    ConflictingIngredientQualityCheck(ContentId),
    /// A deterministic recipe cannot be completed with a check-only outcome.
    #[error("recipe '{recipe}' has no check and cannot produce the {outcome:?} outcome")]
    UncheckedRecipeOutcome {
        /// Recipe that does not use a check.
        recipe: ContentId,
        /// Unsupported result tier requested by the caller.
        outcome: CraftOutcome,
    },
    /// A checked recipe has no positive in-game duration.
    #[error("recipe '{0}' with a check must take at least one minute")]
    ZeroDuration(ContentId),
    /// A recipe does not accept an assessed ingredient quality.
    #[error("recipe '{0}' does not use an ingredient-quality matrix")]
    IngredientQualityUnavailable(ContentId),
    /// A matrix-based recipe was requested without an assessed input grade.
    #[error("recipe '{0}' requires an assessed ingredient quality")]
    MissingIngredientQuality(ContentId),
    /// Event application received an unsupported combination of events.
    #[error("craft events must contain at most one completion or one rejection")]
    InvalidEventSequence,
    /// A generated item was not available in the validated candidate inventory.
    #[error("created item instance {0:?} is missing from the candidate inventory")]
    CreatedInstanceMissing(ItemInstanceId),
    /// Event replay generated an item identity or value different from its payload.
    #[error("craft event expected item instance {expected:?}, but generated {actual:?}")]
    CreatedInstanceMismatch {
        /// Item identity recorded by the event.
        expected: ItemInstanceId,
        /// Item identity generated from the current inventory.
        actual: ItemInstanceId,
    },
    /// An inventory operation failed.
    #[error(transparent)]
    Inventory(#[from] InventoryError),
}
