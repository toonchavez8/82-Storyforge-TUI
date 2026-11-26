use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::{
    Ability, ContentId, DiceRoll, Inventory, InventoryError, InventoryRules, ItemInstance,
    ItemInstanceId, ItemQuality, RollMode,
};

/// A stack ingredient consumed by one recipe.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IngredientRequirement {
    /// Stackable item required by the recipe.
    pub item: ContentId,
    /// Number of copies consumed.
    pub quantity: u32,
}

/// One unique item produced by a recipe outcome.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CraftedItemDefinition {
    /// Unique item definition to create.
    pub definition: ContentId,
    /// Initial charges, when the item uses charges.
    pub charges: Option<u16>,
    /// Quality set by the recipe outcome.
    pub quality: ItemQuality,
    /// Optional authored name for this result.
    pub custom_name: Option<String>,
}

/// Ingredients and results supplied by a content pack.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecipeDefinition {
    /// Stable recipe identifier.
    pub id: ContentId,
    /// Stack ingredients consumed by every outcome.
    pub ingredients: Vec<IngredientRequirement>,
    /// Items produced by a failed or flawed check.
    pub flawed: Vec<CraftedItemDefinition>,
    /// Items produced by an ordinary success.
    pub standard: Vec<CraftedItemDefinition>,
    /// Items produced by an exceptional success.
    pub exceptional: Vec<CraftedItemDefinition>,
    /// Ability and optional skill used to resolve the recipe check.
    #[serde(default)]
    pub check: Option<CraftingCheckDefinition>,
    /// In-game minutes spent completing this recipe.
    #[serde(default)]
    pub duration_minutes: u32,
    /// Optional location required to work on this recipe.
    #[serde(default)]
    pub required_location: Option<ContentId>,
    /// Optional unique tool item required in the inventory.
    #[serde(default)]
    pub required_tool: Option<ContentId>,
}

/// Rules for resolving a recipe's ability or skill check.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CraftingCheckDefinition {
    /// Ability used when no skill is configured.
    pub ability: Ability,
    /// Optional ruleset skill whose derived modifier replaces the ability-only modifier.
    #[serde(default)]
    pub skill: Option<ContentId>,
    /// Difficulty class for an ordinary success.
    pub dc: u8,
    /// Extra total needed for an exceptional result.
    pub exceptional_margin: u8,
    /// Roll mode for the d20 check.
    #[serde(default)]
    pub mode: RollMode,
    /// Additional modifier supplied by the recipe's conditions.
    #[serde(default)]
    pub modifier: i16,
}

/// Check details recorded with a root crafting result.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CraftingCheckResult {
    /// Ability used for the check.
    pub ability: Ability,
    /// Skill used when the recipe specifies one.
    pub skill: Option<ContentId>,
    /// Difficulty class for ordinary success.
    pub dc: u8,
    /// Dice rolled by the authoritative game stream.
    pub dice: DiceRoll,
    /// Character and recipe modifiers combined.
    pub modifier: i16,
    /// Final check total.
    pub total: i16,
}

/// Read-only summary of a root craft command before the player confirms it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CraftingPreview {
    /// Recipe that will be attempted.
    pub recipe: ContentId,
    /// Check the engine will resolve when the command is confirmed.
    pub check: CraftingCheckDefinition,
    /// Current character and recipe modifier, when the character can supply it.
    pub check_modifier: Option<i16>,
    /// Ingredients and current stack quantities.
    pub ingredients: Vec<CraftingIngredientPreview>,
    /// In-game duration of the recipe.
    pub duration_minutes: u32,
    /// Current absolute world minute, when a world clock is active.
    pub current_minute: Option<u64>,
    /// Projected absolute world minute after this recipe finishes.
    pub completion_minute: Option<u64>,
    /// Schedule hooks that will become due by the projected completion minute.
    pub due_schedules: Vec<ContentId>,
    /// First reason the recipe cannot currently be attempted.
    pub blocked_reason: Option<String>,
}

/// One ingredient line in a read-only craft preview.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CraftingIngredientPreview {
    /// Ingredient item ID.
    pub item: ContentId,
    /// Quantity the recipe consumes.
    pub required: u32,
    /// Quantity currently carried in stack inventory.
    pub available: u32,
}

/// Result tier selected by the recipe's resolved check.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CraftOutcome {
    /// A failed check still produces the recipe's flawed result.
    Flawed,
    /// A successful check produces the ordinary result.
    Standard,
    /// A strong success produces the exceptional result.
    Exceptional,
}

/// Validated recipe data available to the core crafting operation.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CraftingRules {
    recipes: BTreeMap<ContentId, RecipeDefinition>,
}

impl CraftingRules {
    /// Creates an empty recipe table.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            recipes: BTreeMap::new(),
        }
    }

    /// Adds a validated recipe.
    ///
    /// # Errors
    ///
    /// Returns `CraftingError` when ingredients or any result tier are
    /// invalid, or when another recipe already uses the same ID.
    pub fn add_recipe(&mut self, recipe: RecipeDefinition) -> Result<(), CraftingError> {
        validate_recipe(&recipe)?;
        if self.recipes.contains_key(&recipe.id) {
            return Err(CraftingError::DuplicateRecipe(recipe.id));
        }
        self.recipes.insert(recipe.id.clone(), recipe);
        Ok(())
    }

    /// Returns a registered recipe by its stable identifier.
    #[must_use]
    pub fn recipe(&self, id: &ContentId) -> Option<&RecipeDefinition> {
        self.recipes.get(id)
    }

    /// Converts a craft request into one completed or rejected event.
    ///
    /// The method tests the full inventory change on a clone. It never mutates
    /// the caller's inventory.
    #[must_use]
    pub fn handle(
        &self,
        inventory: &Inventory,
        inventory_rules: &InventoryRules,
        command: &CraftingCommand,
    ) -> Vec<CraftingEvent> {
        match self.handle_inner(inventory, inventory_rules, command) {
            Ok(event) => vec![event],
            Err(error) => vec![CraftingEvent::CraftCommandRejected {
                reason: error.to_string(),
            }],
        }
    }

    fn handle_inner(
        &self,
        inventory: &Inventory,
        inventory_rules: &InventoryRules,
        command: &CraftingCommand,
    ) -> Result<CraftingEvent, CraftingError> {
        match command {
            CraftingCommand::CompleteCraft { recipe, outcome } => {
                self.complete_craft(inventory, inventory_rules, recipe, *outcome)
            }
        }
    }

    fn complete_craft(
        &self,
        inventory: &Inventory,
        inventory_rules: &InventoryRules,
        recipe_id: &ContentId,
        outcome: CraftOutcome,
    ) -> Result<CraftingEvent, CraftingError> {
        let recipe = self
            .recipes
            .get(recipe_id)
            .ok_or_else(|| CraftingError::RecipeNotFound(recipe_id.clone()))?;
        let (consumed, created_items) =
            simulate_recipe(inventory, inventory_rules, recipe, outcome)?;
        Ok(CraftingEvent::CraftCompleted {
            recipe: recipe.id.clone(),
            outcome,
            consumed,
            created_items,
            check: None,
            duration_minutes: recipe.duration_minutes,
        })
    }
}

/// A request to complete one recipe after its check has been resolved.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum CraftingCommand {
    /// Consume the recipe ingredients and create the selected result tier.
    CompleteCraft {
        /// Recipe to complete.
        recipe: ContentId,
        /// Outcome already resolved by the authoritative check flow.
        outcome: CraftOutcome,
    },
}

/// Serializable result of one crafting request.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum CraftingEvent {
    /// Ingredients were consumed and these deterministic instances were made.
    CraftCompleted {
        /// Recipe that was completed.
        recipe: ContentId,
        /// Result tier selected by the check flow.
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
    },
    /// The request failed before any inventory change.
    CraftCommandRejected {
        /// Human-readable rejection reason.
        reason: String,
    },
}

/// Applies a completed craft atomically to an inventory.
///
/// # Errors
///
/// Returns an error and leaves the inventory unchanged if any ingredient,
/// output definition, capacity rule, or recorded item identity is invalid.
pub fn apply_crafting_events(
    inventory: &mut Inventory,
    inventory_rules: &InventoryRules,
    events: &[CraftingEvent],
) -> Result<(), CraftingError> {
    match events {
        [] | [CraftingEvent::CraftCommandRejected { .. }] => Ok(()),
        [
            CraftingEvent::CraftCompleted {
                consumed,
                created_items,
                ..
            },
        ] => {
            let mut candidate = inventory.clone();
            for ingredient in consumed {
                candidate.remove_stack(&ingredient.item, ingredient.quantity, inventory_rules)?;
            }
            apply_created_items(&mut candidate, inventory_rules, created_items)?;
            *inventory = candidate;
            Ok(())
        }
        _ => Err(CraftingError::InvalidEventSequence),
    }
}

fn apply_created_items(
    inventory: &mut Inventory,
    inventory_rules: &InventoryRules,
    created_items: &[ItemInstance],
) -> Result<(), CraftingError> {
    for expected in created_items {
        let actual_id = inventory.add_unique_item(
            expected.definition_id.clone(),
            expected.charges,
            expected.quality,
            expected.custom_name.clone(),
            inventory_rules,
        )?;
        let actual = inventory.unique_items().get(&actual_id);
        if actual_id != expected.instance_id || actual != Some(expected) {
            return Err(CraftingError::CreatedInstanceMismatch {
                expected: expected.instance_id,
                actual: actual_id,
            });
        }
    }
    Ok(())
}

fn simulate_recipe(
    inventory: &Inventory,
    inventory_rules: &InventoryRules,
    recipe: &RecipeDefinition,
    outcome: CraftOutcome,
) -> Result<(Vec<IngredientRequirement>, Vec<ItemInstance>), CraftingError> {
    let mut candidate = inventory.clone();
    for ingredient in &recipe.ingredients {
        candidate.remove_stack(&ingredient.item, ingredient.quantity, inventory_rules)?;
    }
    let created_items = create_outputs(
        &mut candidate,
        inventory_rules,
        outputs_for(recipe, outcome),
    )?;
    Ok((recipe.ingredients.clone(), created_items))
}

fn create_outputs(
    inventory: &mut Inventory,
    inventory_rules: &InventoryRules,
    outputs: &[CraftedItemDefinition],
) -> Result<Vec<ItemInstance>, CraftingError> {
    let mut created_items = Vec::with_capacity(outputs.len());
    for output in outputs {
        let id = inventory.add_unique_item(
            output.definition.clone(),
            output.charges,
            output.quality,
            output.custom_name.clone(),
            inventory_rules,
        )?;
        let Some(item) = inventory.unique_items().get(&id) else {
            return Err(CraftingError::CreatedInstanceMissing(id));
        };
        created_items.push(item.clone());
    }
    Ok(created_items)
}

/// Failures from recipe registration, execution, or event application.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum CraftingError {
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
    /// Root crafting recipes must take positive in-game time.
    #[error("recipe '{0}' must take at least one minute")]
    ZeroDuration(ContentId),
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

fn outputs_for(recipe: &RecipeDefinition, outcome: CraftOutcome) -> &[CraftedItemDefinition] {
    match outcome {
        CraftOutcome::Flawed => &recipe.flawed,
        CraftOutcome::Standard => &recipe.standard,
        CraftOutcome::Exceptional => &recipe.exceptional,
    }
}

fn validate_recipe(recipe: &RecipeDefinition) -> Result<(), CraftingError> {
    let Some(check) = &recipe.check else {
        return Err(CraftingError::MissingCheck(recipe.id.clone()));
    };
    if !(1..=30).contains(&check.dc) || check.exceptional_margin == 0 {
        return Err(CraftingError::InvalidCheck(recipe.id.clone()));
    }
    if recipe.duration_minutes == 0 {
        return Err(CraftingError::ZeroDuration(recipe.id.clone()));
    }
    if recipe.ingredients.is_empty() {
        return Err(CraftingError::EmptyIngredients(recipe.id.clone()));
    }
    let mut ingredients = BTreeSet::new();
    for requirement in &recipe.ingredients {
        if requirement.quantity == 0 {
            return Err(CraftingError::ZeroIngredientQuantity {
                recipe: recipe.id.clone(),
                item: requirement.item.clone(),
            });
        }
        if !ingredients.insert(&requirement.item) {
            return Err(CraftingError::DuplicateIngredient {
                recipe: recipe.id.clone(),
                item: requirement.item.clone(),
            });
        }
    }
    for outcome in [
        CraftOutcome::Flawed,
        CraftOutcome::Standard,
        CraftOutcome::Exceptional,
    ] {
        let outputs = outputs_for(recipe, outcome);
        if outputs.is_empty() {
            return Err(CraftingError::EmptyOutcome {
                recipe: recipe.id.clone(),
                outcome,
            });
        }
        let expected_quality = match outcome {
            CraftOutcome::Flawed => ItemQuality::Flawed,
            CraftOutcome::Standard => ItemQuality::Standard,
            CraftOutcome::Exceptional => ItemQuality::Exceptional,
        };
        if let Some(output) = outputs.iter().find(|item| item.quality != expected_quality) {
            return Err(CraftingError::OutcomeQualityMismatch {
                recipe: recipe.id.clone(),
                outcome,
                item: output.definition.clone(),
            });
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{
        CraftOutcome, CraftedItemDefinition, CraftingCheckDefinition, CraftingCommand,
        CraftingError, CraftingEvent, CraftingRules, IngredientRequirement, RecipeDefinition,
        apply_crafting_events,
    };
    use crate::{
        Ability, ContentId, Inventory, InventoryItemRules, InventoryRules, ItemQuality, RollMode,
    };

    fn id(value: &str) -> ContentId {
        ContentId::new(value).expect("test IDs are valid")
    }

    fn output(definition: &str, quality: ItemQuality) -> CraftedItemDefinition {
        CraftedItemDefinition {
            definition: id(definition),
            charges: None,
            quality,
            custom_name: None,
        }
    }

    fn recipe() -> RecipeDefinition {
        RecipeDefinition {
            id: id("recipe.mending-tonic"),
            ingredients: vec![
                IngredientRequirement {
                    item: id("item.moonmint"),
                    quantity: 2,
                },
                IngredientRequirement {
                    item: id("item.dittany"),
                    quantity: 1,
                },
            ],
            flawed: vec![output("item.tonic.flawed", ItemQuality::Flawed)],
            standard: vec![output("item.tonic", ItemQuality::Standard)],
            exceptional: vec![
                output("item.tonic", ItemQuality::Exceptional),
                output("item.tonic", ItemQuality::Exceptional),
            ],
            check: Some(CraftingCheckDefinition {
                ability: Ability::Wisdom,
                skill: None,
                dc: 11,
                exceptional_margin: 5,
                mode: RollMode::Normal,
                modifier: 0,
            }),
            duration_minutes: 30,
            required_location: None,
            required_tool: None,
        }
    }

    fn rules() -> InventoryRules {
        let mut rules = InventoryRules::new();
        for ingredient in ["item.moonmint", "item.dittany"] {
            rules
                .insert(
                    id(ingredient),
                    InventoryItemRules {
                        slot_cost: 1,
                        stack_limit: Some(10),
                        quest_item: false,
                        equipment_slot: None,
                        equipment_requirements: Vec::new(),
                        requires_attunement: false,
                        attunement_requirements: Vec::new(),
                        incompatible_equipment_tags: std::collections::BTreeSet::new(),
                    },
                )
                .expect("ingredient rules are valid");
        }
        for output in ["item.tonic.flawed", "item.tonic"] {
            rules
                .insert(
                    id(output),
                    InventoryItemRules {
                        slot_cost: 1,
                        stack_limit: None,
                        quest_item: false,
                        equipment_slot: None,
                        equipment_requirements: Vec::new(),
                        requires_attunement: false,
                        attunement_requirements: Vec::new(),
                        incompatible_equipment_tags: std::collections::BTreeSet::new(),
                    },
                )
                .expect("result rules are valid");
        }
        rules
    }

    fn populated_inventory(capacity: u16) -> (Inventory, InventoryRules) {
        let inventory_rules = rules();
        let mut inventory = Inventory::new(capacity);
        inventory
            .add_stack(id("item.moonmint"), 3, &inventory_rules)
            .expect("inventory has room");
        inventory
            .add_stack(id("item.dittany"), 2, &inventory_rules)
            .expect("inventory has room");
        (inventory, inventory_rules)
    }

    #[test]
    fn standard_craft_consumes_exact_ingredients_and_creates_a_deterministic_instance() {
        let (mut inventory, inventory_rules) = populated_inventory(8);
        let before = inventory.clone();
        let mut rules = CraftingRules::new();
        rules.add_recipe(recipe()).expect("recipe is valid");

        let events = rules.handle(
            &inventory,
            &inventory_rules,
            &CraftingCommand::CompleteCraft {
                recipe: id("recipe.mending-tonic"),
                outcome: CraftOutcome::Standard,
            },
        );

        assert!(matches!(
            events.as_slice(),
            [CraftingEvent::CraftCompleted {
                created_items,
                ..
            }] if created_items.len() == 1 && created_items[0].instance_id.0 == 1
        ));
        apply_crafting_events(&mut inventory, &inventory_rules, &events)
            .expect("validated event applies");
        assert_eq!(inventory.stacks().get(&id("item.moonmint")), Some(&1));
        assert_eq!(inventory.stacks().get(&id("item.dittany")), Some(&1));
        assert_eq!(inventory.unique_items().len(), 1);
        assert_ne!(inventory, before);
    }

    #[test]
    fn exceptional_craft_creates_two_stable_instances() {
        let (mut inventory, inventory_rules) = populated_inventory(8);
        let mut rules = CraftingRules::new();
        rules.add_recipe(recipe()).expect("recipe is valid");

        let events = rules.handle(
            &inventory,
            &inventory_rules,
            &CraftingCommand::CompleteCraft {
                recipe: id("recipe.mending-tonic"),
                outcome: CraftOutcome::Exceptional,
            },
        );

        assert!(matches!(
            events.as_slice(),
            [CraftingEvent::CraftCompleted {
                created_items,
                ..
            }] if created_items.iter().map(|item| item.instance_id.0).collect::<Vec<_>>() == [1, 2]
        ));
        apply_crafting_events(&mut inventory, &inventory_rules, &events)
            .expect("validated event applies");
        assert_eq!(inventory.unique_items().len(), 2);
    }

    #[test]
    fn flawed_outcome_creates_the_recipe_flawed_result() {
        let (mut inventory, inventory_rules) = populated_inventory(8);
        let mut rules = CraftingRules::new();
        rules.add_recipe(recipe()).expect("recipe is valid");

        let events = rules.handle(
            &inventory,
            &inventory_rules,
            &CraftingCommand::CompleteCraft {
                recipe: id("recipe.mending-tonic"),
                outcome: CraftOutcome::Flawed,
            },
        );
        apply_crafting_events(&mut inventory, &inventory_rules, &events)
            .expect("validated event applies");

        assert!(inventory.unique_items().values().any(|item| {
            item.definition_id == id("item.tonic.flawed") && item.quality == ItemQuality::Flawed
        }));
    }

    #[test]
    fn insufficient_capacity_rejects_the_whole_craft() {
        let mut capacity_rules = rules();
        capacity_rules
            .insert(
                id("item.tonic"),
                InventoryItemRules {
                    slot_cost: 3,
                    stack_limit: None,
                    quest_item: false,
                    equipment_slot: None,
                    equipment_requirements: Vec::new(),
                    requires_attunement: false,
                    attunement_requirements: Vec::new(),
                    incompatible_equipment_tags: std::collections::BTreeSet::new(),
                },
            )
            .expect("result rules are valid");
        let mut crafting_rules = CraftingRules::new();
        let mut mending = recipe();
        mending.ingredients = vec![IngredientRequirement {
            item: id("item.moonmint"),
            quantity: 1,
        }];
        crafting_rules.add_recipe(mending).expect("recipe is valid");
        let mut inventory = Inventory::new(2);
        inventory
            .add_stack(id("item.moonmint"), 2, &capacity_rules)
            .expect("inventory has room");
        let before = inventory.clone();

        let events = crafting_rules.handle(
            &inventory,
            &capacity_rules,
            &CraftingCommand::CompleteCraft {
                recipe: id("recipe.mending-tonic"),
                outcome: CraftOutcome::Standard,
            },
        );

        assert!(matches!(
            events.as_slice(),
            [CraftingEvent::CraftCommandRejected { .. }]
        ));
        assert_eq!(inventory, before);
    }

    #[test]
    fn invalid_recipe_cannot_be_registered() {
        let mut rules = CraftingRules::new();
        let mut invalid = recipe();
        invalid.id = id("recipe.invalid");
        invalid.ingredients = vec![IngredientRequirement {
            item: id("item.moonmint"),
            quantity: 0,
        }];

        assert!(matches!(
            rules.add_recipe(invalid),
            Err(CraftingError::ZeroIngredientQuantity { .. })
        ));
    }

    #[test]
    fn result_quality_must_match_its_recipe_tier() {
        let mut rules = CraftingRules::new();
        let mut invalid = recipe();
        invalid.standard[0].quality = ItemQuality::Flawed;

        assert!(matches!(
            rules.add_recipe(invalid),
            Err(CraftingError::OutcomeQualityMismatch {
                outcome: CraftOutcome::Standard,
                ..
            })
        ));
    }

    #[test]
    fn invalid_event_replay_keeps_the_inventory_unchanged() {
        let (mut inventory, inventory_rules) = populated_inventory(8);
        let before = inventory.clone();
        let events = [CraftingEvent::CraftCompleted {
            recipe: id("recipe.mending-tonic"),
            outcome: CraftOutcome::Standard,
            consumed: vec![IngredientRequirement {
                item: id("item.moonmint"),
                quantity: 1,
            }],
            created_items: vec![crate::ItemInstance {
                instance_id: crate::ItemInstanceId(99),
                definition_id: id("item.tonic"),
                charges: None,
                quality: ItemQuality::Standard,
                custom_name: None,
            }],
            check: None,
            duration_minutes: 30,
        }];

        let result = apply_crafting_events(&mut inventory, &inventory_rules, &events);

        assert!(matches!(
            result,
            Err(CraftingError::CreatedInstanceMismatch {
                expected: crate::ItemInstanceId(99),
                actual: crate::ItemInstanceId(1),
            })
        ));
        assert_eq!(inventory, before);
    }
}
