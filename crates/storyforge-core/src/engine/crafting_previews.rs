//! Expose crafting, item identification, and inspiration previews.

use super::{
    ContentId, CraftingEvent, CraftingIngredientPreview, CraftingInput, CraftingPreview, DiceRoll,
    GameEngine, GameEvent, RuntimeRules, SceneChoiceSelection, crafting_check_modifier,
    crafting_quality_outcome, foresight_pool_size, handle_game_crafting_command,
    heroic_inspiration, magic_item_identification, potion_deconstruction, resolve_scene_choice,
    validate_crafting_context,
};

impl GameEngine {
    /// Looks up a subject awarded by the campaign's school schedule.
    #[must_use]
    pub fn training_subject(&self, id: &ContentId) -> Option<&crate::TrainingDefinition> {
        self.quest_rules.school().training(id)
    }

    /// Returns the active campaign's recipe definition for journal and crafting views.
    #[must_use]
    pub fn recipe_definition(&self, id: &ContentId) -> Option<&crate::RecipeDefinition> {
        self.crafting_rules.recipe(id)
    }

    /// Previews a learned recipe without rolling or changing game state.
    ///
    /// The result includes check details when configured, ingredient
    /// quantities, projected clock time, and schedule hooks the craft will reach.
    ///
    /// # Returns
    ///
    /// `None` when the recipe is not registered or is structurally invalid.
    #[must_use]
    pub fn crafting_preview(&self, recipe_id: &crate::ContentId) -> Option<CraftingPreview> {
        let grade = self
            .crafting_rules
            .recipe(recipe_id)?
            .ingredient_quality
            .as_ref()
            .map(|_| crate::IngredientQuality::Normal);
        self.crafting_preview_for_ingredient_quality(recipe_id, grade)
    }

    /// Reports whether a ready recipe has an active check eligible for Foresight.
    #[must_use]
    pub fn can_use_crafting_foresight(&self, recipe: &ContentId) -> bool {
        foresight_pool_size(&self.state, &self.ruleset_catalog).is_some()
            && !self.state.foresight_rolls.is_empty()
            && self
                .crafting_preview_for_ingredient_quality(recipe, None)
                .is_some_and(|preview| preview.check.is_some() && preview.blocked_reason.is_none())
    }

    /// Previews an eligible checked recipe without spending ingredients or time.
    #[must_use]
    pub fn crafting_inspiration_preview(&self, recipe: &ContentId) -> Option<(DiceRoll, u8)> {
        heroic_inspiration::available_resource(&self.state, &self.ruleset_catalog)?;
        let events = handle_game_crafting_command(
            &self.state,
            &self.inventory_rules,
            &self.ruleset_catalog,
            &self.crafting_rules,
            recipe,
            CraftingInput::Standard,
            &mut self.rng.clone(),
        );
        let GameEvent::Crafting(event) = events.first()? else {
            return None;
        };
        let CraftingEvent::CraftCompleted {
            check: Some(check), ..
        } = event.as_ref()
        else {
            return None;
        };
        Some((check.dice.clone(), check.dc))
    }

    /// Previews an active scene roll when Heroic Inspiration is available.
    /// The preview leaves the game state and random stream unchanged.
    #[must_use]
    pub fn heroic_inspiration_scene_preview(
        &self,
        choice: &SceneChoiceSelection,
    ) -> Option<DiceRoll> {
        if !heroic_inspiration::supports_scene(&self.state, choice)
            || heroic_inspiration::available_resource(&self.state, &self.ruleset_catalog).is_none()
        {
            return None;
        }
        let mut rng = self.rng.clone();
        resolve_scene_choice(
            &self.state,
            choice,
            &self.ruleset_catalog,
            &self.social_rules.relationships,
            &self.social_rules.regions,
            &mut rng,
            None,
        )
        .into_iter()
        .find_map(|event| match event {
            GameEvent::DiceRolled { roll } => Some(*roll),
            _ => None,
        })
    }

    /// Returns carried items that can teach a recipe through deconstruction.
    #[must_use]
    pub fn potion_deconstruction_items(&self) -> Vec<crate::ItemInstance> {
        self.state
            .inventory
            .unique_items()
            .values()
            .filter(|item| {
                self.crafting_rules
                    .deconstruction_for_item(&item.definition_id)
                    .is_some_and(|recipe| !self.state.known_recipes.contains(&recipe.id))
            })
            .cloned()
            .collect()
    }

    /// Returns the analysis requirements without revealing the recipe.
    #[must_use]
    pub fn potion_deconstruction_profile(
        &self,
        item: crate::ItemInstanceId,
    ) -> Option<&crate::PotionDeconstruction> {
        let instance = self.state.inventory.unique_items().get(&item)?;
        self.crafting_rules
            .deconstruction_for_item(&instance.definition_id)?
            .deconstruction
            .as_ref()
    }

    /// Checks an analysis without spending a slot, destroying an item, or rolling.
    ///
    /// # Errors
    ///
    /// Returns the first unmet requirement for this item and slot.
    pub fn potion_deconstruction_preview(
        &self,
        item: crate::ItemInstanceId,
        slot_level: u8,
    ) -> Result<i16, String> {
        potion_deconstruction::analysis_context(
            &self.state,
            &self.potion_deconstruction_rules(),
            item,
            slot_level,
        )
        .map(|context| context.modifier)
    }

    pub(super) fn potion_deconstruction_rules(&self) -> RuntimeRules<'_> {
        RuntimeRules {
            inventory: &self.inventory_rules,
            ruleset: &self.ruleset_catalog,
            loot: &self.loot_rules,
            magic: &self.magic_rules,
            crafting: &self.crafting_rules,
            quests: &self.quest_rules,
            social: &self.social_rules,
            campaign: &self.campaign_rules,
            living_world: Some(&self.living_world),
            shop_locations: self.shop_locations.as_ref(),
        }
    }

    /// Previews an eligible potion analysis without consuming the potion or slot.
    #[must_use]
    pub fn potion_deconstruction_inspiration_preview(
        &self,
        item: crate::ItemInstanceId,
        slot_level: u8,
    ) -> Option<(DiceRoll, u8)> {
        potion_deconstruction::inspiration_preview(
            &self.state,
            &self.potion_deconstruction_rules(),
            item,
            slot_level,
            &mut self.rng.clone(),
        )
    }

    /// Reports whether this potion can be analyzed using a stored Foresight roll.
    #[must_use]
    pub fn can_use_potion_deconstruction_foresight(
        &self,
        item: crate::ItemInstanceId,
        slot_level: u8,
    ) -> bool {
        foresight_pool_size(&self.state, &self.ruleset_catalog).is_some()
            && !self.state.foresight_rolls.is_empty()
            && self.potion_deconstruction_preview(item, slot_level).is_ok()
    }

    /// Returns the identification profile for a carried consumable.
    #[must_use]
    pub fn magic_item_identification_profile(
        &self,
        item: crate::ItemInstanceId,
    ) -> Option<&crate::MagicItemIdentification> {
        let instance = self.state.inventory.unique_items().get(&item)?;
        self.ruleset_catalog
            .magic_item_identifications
            .iter()
            .find(|profile| profile.item == instance.definition_id)
    }

    /// Checks whether an identification spell can be cast without spending a slot.
    ///
    /// # Errors
    /// Returns the first unmet requirement for this item and slot.
    pub fn magic_item_identification_preview(
        &self,
        item: crate::ItemInstanceId,
        slot_level: u8,
    ) -> Result<(), String> {
        let rules = RuntimeRules {
            inventory: &self.inventory_rules,
            ruleset: &self.ruleset_catalog,
            loot: &self.loot_rules,
            magic: &self.magic_rules,
            crafting: &self.crafting_rules,
            quests: &self.quest_rules,
            social: &self.social_rules,
            campaign: &self.campaign_rules,
            living_world: Some(&self.living_world),
            shop_locations: self.shop_locations.as_ref(),
        };
        magic_item_identification::cast(&self.state, &rules, item, slot_level).map(|_| ())
    }

    /// Previews a matrix-based recipe using an explicit GM-assessed ingredient grade.
    #[must_use]
    pub fn crafting_preview_for_ingredient_quality(
        &self,
        recipe_id: &crate::ContentId,
        ingredient_quality: Option<crate::IngredientQuality>,
    ) -> Option<CraftingPreview> {
        let recipe = self.crafting_rules.recipe(recipe_id)?;
        let (check_modifier, check_error) = match recipe.check.as_ref() {
            Some(check) => match crafting_check_modifier(&self.state, &self.ruleset_catalog, check)
            {
                Ok(modifier) => (Some(modifier), None),
                Err(reason) => (None, Some(reason)),
            },
            None => (None, None),
        };
        let mut blocked_reason = validate_crafting_context(&self.state, recipe_id, recipe).err();
        if blocked_reason.is_none() {
            blocked_reason = check_error;
        }
        let quality_outcome = match (&recipe.ingredient_quality, ingredient_quality) {
            (Some(_), Some(grade)) => match crafting_quality_outcome(&self.state, recipe, grade) {
                Ok(outcome) => Some(outcome),
                Err(reason) => {
                    blocked_reason.get_or_insert(reason);
                    None
                }
            },
            (Some(_), None) => {
                blocked_reason.get_or_insert_with(|| {
                    "an ingredient quality must be assessed before brewing".to_owned()
                });
                None
            }
            (None, Some(_)) => {
                blocked_reason.get_or_insert_with(|| {
                    "this recipe does not use an ingredient-quality matrix".to_owned()
                });
                None
            }
            (None, None) => None,
        };

        let ingredients = recipe
            .ingredients
            .iter()
            .map(|ingredient| CraftingIngredientPreview {
                item: ingredient.item.clone(),
                required: ingredient.quantity,
                available: self
                    .state
                    .inventory
                    .stacks()
                    .get(&ingredient.item)
                    .copied()
                    .unwrap_or_default(),
            })
            .collect::<Vec<_>>();
        if blocked_reason.is_none()
            && let Some(ingredient) = ingredients
                .iter()
                .find(|ingredient| ingredient.available < ingredient.required)
        {
            blocked_reason = Some(format!(
                "{} requires {} but only {} are available",
                ingredient.item, ingredient.required, ingredient.available
            ));
        }

        let (current_minute, completion_minute, due_schedules) =
            self.state
                .world
                .as_ref()
                .map_or((None, None, Vec::new()), |world| {
                    let completion = world
                        .clock
                        .total_minutes
                        .saturating_add(u64::from(recipe.duration_minutes));
                    let due = if recipe.duration_minutes == 0 {
                        Vec::new()
                    } else {
                        world
                            .schedules
                            .iter()
                            .filter(|hook| {
                                hook.at_minute <= completion
                                    && !world.triggered_schedules.contains(&hook.id)
                            })
                            .map(|hook| hook.id.clone())
                            .collect()
                    };
                    (Some(world.clock.total_minutes), Some(completion), due)
                });

        Some(CraftingPreview {
            recipe: recipe.id.clone(),
            check: recipe.check.clone(),
            check_modifier,
            ingredients,
            duration_minutes: recipe.duration_minutes,
            current_minute,
            completion_minute,
            due_schedules,
            blocked_reason,
            ingredient_quality,
            quality_outcome,
        })
    }
}
