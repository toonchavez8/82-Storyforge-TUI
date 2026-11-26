use std::collections::{BTreeMap, BTreeSet};

use crate::{
    CreationShopKind, Diagnostic, LoadedCampaign, Severity, schema_version, validate_ruleset,
};

/// Validates a fully loaded campaign and returns every issue that was found.
///
/// Validation intentionally collects all problems instead of stopping at the
/// first one. This gives campaign authors a complete report so they can fix
/// multiple issues in a single iteration.
#[must_use]
#[expect(
    clippy::too_many_lines,
    reason = "campaign validation keeps related content diagnostics together"
)]
pub fn validate_campaign(campaign: &LoadedCampaign) -> Vec<Diagnostic> {
    let mut diagnostics = Vec::new();

    diagnostics.extend(validate_ruleset(&campaign.ruleset));
    if campaign.manifest.rules_profile != campaign.ruleset.manifest.id {
        diagnostics.push(Diagnostic {
            severity: Severity::Error,
            code: "manifest.ruleset-id-mismatch",
            message: format!(
                "campaign selects ruleset `{}` but loaded `{}`",
                campaign.manifest.rules_profile, campaign.ruleset.manifest.id
            ),
            path: Some(campaign.root.join("campaign.toml")),
        });
    }

    // Ensure the campaign was authored against a schema version
    // that this engine understands.
    if campaign.manifest.schema_version != schema_version() {
        diagnostics.push(Diagnostic {
            severity: Severity::Error,
            code: "manifest.unsupported-schema",
            message: format!(
                "schema version {} is not supported",
                campaign.manifest.schema_version
            ),
            path: Some(campaign.root.join("campaign.toml")),
        });
    }

    // Count how many times each scene ID appears so duplicate
    // identifiers can be reported later.
    let mut scene_counts: BTreeMap<&str, usize> = BTreeMap::new();
    for scene in &campaign.scenes {
        *scene_counts.entry(scene.id.as_str()).or_default() += 1;
    }

    // Every scene ID should be unique.
    for (id, count) in &scene_counts {
        if *count > 1 {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "scene.duplicate-id",
                message: format!("scene ID `{id}` appears {count} times"),
                path: None,
            });
        }
    }

    // Build a lookup set to make existence checks inexpensive.
    let scene_ids = scene_counts.keys().copied().collect::<BTreeSet<_>>();

    // Loot definitions are optional, but every declared source must resolve
    // to real scenes, tables, and inventory-configured item definitions.
    let loot_path = Some(campaign.root.join("loot.ron"));
    let mut loot_table_ids = BTreeSet::new();
    for table in &campaign.loot.tables {
        if !loot_table_ids.insert(table.id.as_str()) {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "loot.duplicate-table-id",
                message: format!("loot table ID `{}` appears more than once", table.id),
                path: loot_path.clone(),
            });
        }
        if let Err(error) = table.validate() {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "loot.invalid-table",
                message: error.to_string(),
                path: loot_path.clone(),
            });
        }
        for entry in &table.entries {
            for reward in &entry.rewards {
                let (item, expects_stack) = match reward {
                    storyforge_core::LootReward::Stack { item, .. } => (item, true),
                    storyforge_core::LootReward::Unique { item, .. } => (item, false),
                    storyforge_core::LootReward::Currency { .. } => continue,
                };
                let Some(definition) = campaign
                    .ruleset
                    .catalog
                    .items
                    .iter()
                    .find(|definition| &definition.id == item)
                else {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "loot.missing-item",
                        message: format!(
                            "loot entry `{}` references missing item `{item}`",
                            entry.id
                        ),
                        path: loot_path.clone(),
                    });
                    continue;
                };
                let Some(inventory) = &definition.inventory else {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "loot.item-without-inventory-profile",
                        message: format!("loot reward item `{item}` has no inventory profile"),
                        path: loot_path.clone(),
                    });
                    continue;
                };
                let configured_as_stack = inventory.stack_limit.is_some();
                if expects_stack != configured_as_stack {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "loot.reward-kind-mismatch",
                        message: format!(
                            "loot entry `{}` uses the wrong reward kind for item `{item}`",
                            entry.id
                        ),
                        path: loot_path.clone(),
                    });
                }
            }
        }
    }

    let mut loot_container_ids = BTreeSet::new();
    for container in &campaign.loot.containers {
        if !loot_container_ids.insert(container.id.as_str()) {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "loot.duplicate-container-id",
                message: format!(
                    "loot container ID `{}` appears more than once",
                    container.id
                ),
                path: loot_path.clone(),
            });
        }
        if !scene_ids.contains(container.scene.as_str()) {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "loot.missing-scene",
                message: format!(
                    "loot container `{}` targets missing scene `{}`",
                    container.id, container.scene
                ),
                path: loot_path.clone(),
            });
        }
        if !loot_table_ids.contains(container.table.as_str()) {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "loot.missing-table",
                message: format!(
                    "loot container `{}` references missing table `{}`",
                    container.id, container.table
                ),
                path: loot_path.clone(),
            });
        }
    }

    // Runtime shop records reference world locations and inventory-backed
    // ruleset items. Creation markets above remain a separate choice flow.
    let shop_path = Some(campaign.root.join("shops.ron"));
    let mut runtime_shop_ids = BTreeSet::new();
    for shop in &campaign.shops.shops {
        if !runtime_shop_ids.insert(shop.id.as_str()) {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "shop.duplicate-id",
                message: format!("runtime shop ID `{}` appears more than once", shop.id),
                path: shop_path.clone(),
            });
        }
        if shop.title.trim().is_empty() {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "shop.empty-title",
                message: format!("runtime shop `{}` has an empty title", shop.id),
                path: shop_path.clone(),
            });
        }
        if !campaign
            .world
            .locations
            .iter()
            .any(|location| location.id == shop.location)
        {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "shop.missing-location",
                message: format!(
                    "runtime shop `{}` references missing location `{}`",
                    shop.id, shop.location
                ),
                path: shop_path.clone(),
            });
        }

        let mut products = BTreeSet::new();
        for product in &shop.products {
            if !products.insert(product.item.as_str()) {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "shop.duplicate-product",
                    message: format!(
                        "runtime shop `{}` repeats product `{}`",
                        shop.id, product.item
                    ),
                    path: shop_path.clone(),
                });
            }
            let Some(item) = campaign
                .ruleset
                .catalog
                .items
                .iter()
                .find(|item| item.id == product.item)
            else {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "shop.missing-item",
                    message: format!(
                        "runtime shop `{}` sells missing item `{}`",
                        shop.id, product.item
                    ),
                    path: shop_path.clone(),
                });
                continue;
            };
            if item.inventory.is_none() {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "shop.item-without-inventory-profile",
                    message: format!(
                        "runtime shop product `{}` has no inventory profile",
                        product.item
                    ),
                    path: shop_path.clone(),
                });
            }
            if product.modifiers.apply(product.base_unit_price).is_err()
                || product.buyback.is_some_and(|buyback| {
                    buyback.modifiers.apply(buyback.base_unit_price).is_err()
                })
            {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "shop.invalid-price",
                    message: format!(
                        "runtime shop `{}` has a price that overflows for `{}`",
                        shop.id, product.item
                    ),
                    path: shop_path.clone(),
                });
            }
        }
    }
    // Recipes consume stackable items and create unique item instances. The
    // core owns structural recipe rules; the content crate owns references.
    let recipe_path = Some(campaign.root.join("recipes.ron"));
    let mut recipe_ids = BTreeSet::new();
    for recipe in &campaign.recipes.recipes {
        if !recipe_ids.insert(recipe.id.as_str()) {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "recipe.duplicate-id",
                message: format!("recipe ID `{}` appears more than once", recipe.id),
                path: recipe_path.clone(),
            });
        }
        if let Some(check) = &recipe.check
            && let Some(skill_id) = &check.skill
        {
            if let Some(skill) = campaign
                .ruleset
                .catalog
                .skills
                .iter()
                .find(|skill| &skill.id == skill_id)
            {
                let ability_id = match check.ability {
                    storyforge_core::Ability::Strength => "core.ability.strength",
                    storyforge_core::Ability::Dexterity => "core.ability.dexterity",
                    storyforge_core::Ability::Constitution => "core.ability.constitution",
                    storyforge_core::Ability::Intelligence => "core.ability.intelligence",
                    storyforge_core::Ability::Wisdom => "core.ability.wisdom",
                    storyforge_core::Ability::Charisma => "core.ability.charisma",
                };
                if skill.ability.as_str() != ability_id {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "recipe.skill-ability-mismatch",
                        message: format!(
                            "recipe `{}` check skill `{skill_id}` does not use `{ability_id}`",
                            recipe.id
                        ),
                        path: recipe_path.clone(),
                    });
                }
            } else {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "recipe.missing-skill",
                    message: format!(
                        "recipe `{}` uses missing check skill `{skill_id}`",
                        recipe.id
                    ),
                    path: recipe_path.clone(),
                });
            }
        }
        if let Some(location) = &recipe.required_location
            && !campaign
                .world
                .locations
                .iter()
                .any(|candidate| &candidate.id == location)
        {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "recipe.missing-location",
                message: format!(
                    "recipe `{}` requires missing location `{location}`",
                    recipe.id
                ),
                path: recipe_path.clone(),
            });
        }
        if let Some(tool_id) = &recipe.required_tool {
            if let Some(tool) = campaign
                .ruleset
                .catalog
                .items
                .iter()
                .find(|item| &item.id == tool_id)
            {
                if tool.kind != storyforge_core::ItemKind::Tool {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "recipe.invalid-tool-kind",
                        message: format!("recipe `{}` tool `{tool_id}` is not a tool", recipe.id),
                        path: recipe_path.clone(),
                    });
                }
                match tool.inventory.as_ref() {
                    Some(profile) if profile.stack_limit.is_none() => {}
                    Some(_) => diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "recipe.tool-not-unique",
                        message: format!(
                            "recipe `{}` tool `{tool_id}` must be a unique item",
                            recipe.id
                        ),
                        path: recipe_path.clone(),
                    }),
                    None => diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "recipe.tool-without-inventory-profile",
                        message: format!(
                            "recipe `{}` tool `{tool_id}` has no inventory profile",
                            recipe.id
                        ),
                        path: recipe_path.clone(),
                    }),
                }
            } else {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "recipe.missing-tool",
                    message: format!("recipe `{}` requires missing tool `{tool_id}`", recipe.id),
                    path: recipe_path.clone(),
                });
            }
        }
        let mut one_recipe = storyforge_core::CraftingRules::new();
        if let Err(error) = one_recipe.add_recipe(recipe.clone()) {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "recipe.invalid",
                message: error.to_string(),
                path: recipe_path.clone(),
            });
        }

        for ingredient in &recipe.ingredients {
            let Some(item) = campaign
                .ruleset
                .catalog
                .items
                .iter()
                .find(|item| item.id == ingredient.item)
            else {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "recipe.missing-item",
                    message: format!(
                        "recipe `{}` references missing ingredient `{}`",
                        recipe.id, ingredient.item
                    ),
                    path: recipe_path.clone(),
                });
                continue;
            };
            match item.inventory.as_ref() {
                Some(profile) if profile.stack_limit.is_some() => {}
                Some(_) => diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "recipe.ingredient-not-stackable",
                    message: format!(
                        "recipe `{}` ingredient `{}` must be stackable",
                        recipe.id, ingredient.item
                    ),
                    path: recipe_path.clone(),
                }),
                None => diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "recipe.item-without-inventory-profile",
                    message: format!(
                        "recipe `{}` ingredient `{}` has no inventory profile",
                        recipe.id, ingredient.item
                    ),
                    path: recipe_path.clone(),
                }),
            }
        }
        for output in recipe
            .flawed
            .iter()
            .chain(&recipe.standard)
            .chain(&recipe.exceptional)
        {
            let Some(item) = campaign
                .ruleset
                .catalog
                .items
                .iter()
                .find(|item| item.id == output.definition)
            else {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "recipe.missing-item",
                    message: format!(
                        "recipe `{}` references missing output `{}`",
                        recipe.id, output.definition
                    ),
                    path: recipe_path.clone(),
                });
                continue;
            };
            match item.inventory.as_ref() {
                Some(profile) if profile.stack_limit.is_none() => {}
                Some(_) => diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "recipe.output-not-unique",
                    message: format!(
                        "recipe `{}` output `{}` must use unique item instances",
                        recipe.id, output.definition
                    ),
                    path: recipe_path.clone(),
                }),
                None => diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "recipe.item-without-inventory-profile",
                    message: format!(
                        "recipe `{}` output `{}` has no inventory profile",
                        recipe.id, output.definition
                    ),
                    path: recipe_path.clone(),
                }),
            }
        }
    }

    // Creation markets must point at real arrival scenes and only sell IDs
    // from the catalog section that matches the shop kind.
    let creation_ids = [
        (
            CreationShopKind::Equipment,
            campaign
                .creation
                .equipment_packages
                .iter()
                .map(|option| option.id.as_str())
                .collect::<BTreeSet<_>>(),
        ),
        (
            CreationShopKind::Companion,
            campaign
                .creation
                .companions
                .iter()
                .map(|option| option.id.as_str())
                .chain(
                    campaign
                        .ruleset
                        .catalog
                        .creation_categories
                        .iter()
                        .filter(|category| {
                            category.kind == storyforge_core::CharacterChoiceKind::Familiar
                        })
                        .flat_map(|category| {
                            category
                                .options
                                .iter()
                                .map(storyforge_core::ContentId::as_str)
                        }),
                )
                .collect::<BTreeSet<_>>(),
        ),
        (
            CreationShopKind::Wand,
            campaign
                .creation
                .wands
                .iter()
                .map(|option| option.id.as_str())
                .chain(
                    campaign
                        .ruleset
                        .catalog
                        .creation_categories
                        .iter()
                        .filter(|category| {
                            category.kind == storyforge_core::CharacterChoiceKind::Wand
                        })
                        .flat_map(|category| {
                            category
                                .options
                                .iter()
                                .map(storyforge_core::ContentId::as_str)
                        }),
                )
                .collect::<BTreeSet<_>>(),
        ),
    ];

    for market in &campaign.markets {
        if !scene_ids.contains(market.arrival_scene.as_str()) {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "market.missing-arrival-scene",
                message: format!(
                    "market `{}` targets missing arrival scene `{}`",
                    market.id, market.arrival_scene
                ),
                path: None,
            });
        }

        let mut shop_ids = BTreeSet::new();
        for shop in &market.shops {
            if !shop_ids.insert(shop.id.as_str()) {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "market.duplicate-shop-id",
                    message: format!("market `{}` repeats shop ID `{}`", market.id, shop.id),
                    path: None,
                });
            }

            if let Some((_, valid_ids)) = creation_ids.iter().find(|(kind, _)| *kind == shop.kind) {
                for item in &shop.inventory {
                    if !valid_ids.contains(item.as_str()) {
                        diagnostics.push(Diagnostic {
                            severity: Severity::Error,
                            code: "market.unknown-inventory-id",
                            message: format!(
                                "shop `{}` sells `{}` outside its catalog section",
                                shop.id, item
                            ),
                            path: None,
                        });
                    }
                }
            }
        }
    }

    // The manifest's entry scene must point to a real scene.
    if !scene_ids.contains(campaign.manifest.entry_scene.as_str()) {
        diagnostics.push(Diagnostic {
            severity: Severity::Error,
            code: "manifest.missing-entry-scene",
            message: format!(
                "entry scene `{}` does not exist",
                campaign.manifest.entry_scene
            ),
            path: Some(campaign.root.join("campaign.toml")),
        });
    }

    let location_ids = campaign
        .world
        .locations
        .iter()
        .map(|location| location.id.as_str())
        .collect::<BTreeSet<_>>();
    if let Some(starting_location) = &campaign.world.starting_location
        && !location_ids.contains(starting_location.as_str())
    {
        diagnostics.push(Diagnostic {
            severity: Severity::Error,
            code: "world.missing-starting-location",
            message: format!("world starting location `{starting_location}` does not exist"),
            path: None,
        });
    }
    for route in &campaign.world.routes {
        if route.distance == 0 || route.event_slots.len() > route.distance as usize {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "world.invalid-route-distance",
                message: format!("route `{}` has invalid distance or event slots", route.id),
                path: None,
            });
        }
        for (label, location) in [("origin", &route.from), ("destination", &route.to)] {
            if !location_ids.contains(location.as_str()) {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "world.missing-route-location",
                    message: format!(
                        "route `{}` has missing {label} location `{location}`",
                        route.id
                    ),
                    path: None,
                });
            }
        }
        for events in &route.event_slots {
            for event in events {
                if let Some(target) = &event.target_scene
                    && !scene_ids.contains(target.as_str())
                {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "world.missing-event-scene",
                        message: format!(
                            "travel event `{}` targets missing scene `{target}`",
                            event.id
                        ),
                        path: None,
                    });
                }
            }
        }
    }
    for hook in &campaign.world.schedules {
        if let Some(target) = &hook.target_scene
            && !scene_ids.contains(target.as_str())
        {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "world.missing-schedule-scene",
                message: format!(
                    "schedule hook `{}` targets missing scene `{target}`",
                    hook.id
                ),
                path: None,
            });
        }
    }

    // Validate every scene independently.
    for scene in &campaign.scenes {
        // Choice IDs only need to be unique within their own scene.
        let mut choice_ids = BTreeSet::new();

        for choice in &scene.choices {
            // Detect duplicate choice IDs.
            if !choice_ids.insert(choice.id.as_str()) {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "scene.duplicate-choice-id",
                    message: format!("scene `{}` repeats choice ID `{}`", scene.id, choice.id),
                    path: None,
                });
            }

            for effect in &choice.effects {
                if let storyforge_core::SceneEffect::LearnRecipe { recipe } = effect
                    && !recipe_ids.contains(recipe.as_str())
                {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "scene.missing-recipe",
                        message: format!(
                            "choice `{}` in scene `{}` teaches missing recipe `{recipe}`",
                            choice.id, scene.id
                        ),
                        path: None,
                    });
                }
                if let storyforge_core::SceneEffect::AwardExperience { reward } = effect
                    && !campaign
                        .ruleset
                        .catalog
                        .experience
                        .awards
                        .contains_key(reward)
                {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "scene.missing-experience-award",
                        message: format!(
                            "choice `{}` in scene `{}` grants unknown XP reward `{reward}`",
                            choice.id, scene.id
                        ),
                        path: None,
                    });
                }
            }

            // Every choice in a non-terminal scene should lead somewhere.
            let has_check_target = choice.check.as_ref().is_some_and(|check| {
                check.success_target.is_some() || check.failure_target.is_some()
            });
            if !scene.terminal && choice.target.is_none() && !has_check_target {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "scene.choice-missing-target",
                    message: format!(
                        "choice `{}` in scene `{}` has no target",
                        choice.id, scene.id
                    ),
                    path: None,
                });
            }

            // If a target is specified, make sure the destination exists.
            if let Some(target) = &choice.target
                && !scene_ids.contains(target.as_str())
            {
                diagnostics.push(Diagnostic {
                    severity: Severity::Error,
                    code: "scene.missing-target",
                    message: format!(
                        "choice `{}` in scene `{}` targets missing scene `{}`",
                        choice.id, scene.id, target
                    ),
                    path: None,
                });
            }

            if let Some(check) = &choice.check {
                for (branch, target) in [
                    ("success", check.success_target.as_ref()),
                    ("failure", check.failure_target.as_ref()),
                ] {
                    if let Some(target) = target
                        && !scene_ids.contains(target.as_str())
                    {
                        diagnostics.push(Diagnostic {
                            severity: Severity::Error,
                            code: "scene.missing-check-target",
                            message: format!(
                                "choice `{}` in scene `{}` has missing {branch} target `{target}`",
                                choice.id, scene.id
                            ),
                            path: None,
                        });
                    }
                }
            }

            // Duel routes must point at real scenes so an encounter can never
            // resolve into an unplayable save state.
            if let Some(combat) = &choice.combat {
                if combat.enemy_hp <= 0
                    || combat.enemy_ac == 0
                    || combat.item_heal <= 0
                    || combat.item_name.trim().is_empty()
                    || !combat.enemy_damage.is_valid()
                {
                    diagnostics.push(Diagnostic {
                        severity: Severity::Error,
                        code: "combat.invalid-setup",
                        message: format!(
                            "choice `{}` in scene `{}` has an invalid duel setup",
                            choice.id, scene.id
                        ),
                        path: None,
                    });
                }
                for (outcome, target) in [
                    ("victory", combat.victory_target.as_ref()),
                    ("escape", combat.escape_target.as_ref()),
                    ("defeat", combat.defeat_target.as_ref()),
                ] {
                    if let Some(target) = target
                        && !scene_ids.contains(target.as_str())
                    {
                        diagnostics.push(Diagnostic {
                            severity: Severity::Error,
                            code: "combat.missing-route",
                            message: format!(
                                "choice `{}` in scene `{}` has missing {outcome} route `{target}`",
                                choice.id, scene.id
                            ),
                            path: None,
                        });
                    }
                }
            }
        }

        // Non-terminal scenes should always provide at least one
        // path forward for the player.
        if !scene.terminal && scene.choices.is_empty() {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "scene.no-choices",
                message: format!("nonterminal scene `{}` has no choices", scene.id),
                path: None,
            });
        }
    }

    // Keep the output deterministic so validation results are
    // stable across runs and easier to compare in tests or CI.
    diagnostics.sort_by(|left, right| {
        left.path
            .cmp(&right.path)
            .then(left.code.cmp(right.code))
            .then(left.message.cmp(&right.message))
    });

    diagnostics
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use storyforge_core::{
        Ability, ContentId, CraftedItemDefinition, CraftingCheckDefinition, IngredientRequirement,
        InventoryItemRules, ItemQuality, LootContainer, LootEntry, LootReward, LootTable, Money,
        PriceModifiers, RecipeDefinition, RollMode,
    };

    use crate::{
        BuybackDefinition, LootCatalog, RecipeCatalog, ShopCatalog, ShopDefinition,
        ShopProductDefinition, load_campaign,
    };

    use super::validate_campaign;

    fn inventory_profile(stack_limit: Option<u32>) -> InventoryItemRules {
        InventoryItemRules {
            slot_cost: 1,
            stack_limit,
            quest_item: false,
            equipment_slot: None,
            equipment_requirements: Vec::new(),
            requires_attunement: false,
            attunement_requirements: Vec::new(),
            incompatible_equipment_tags: std::collections::BTreeSet::new(),
        }
    }

    fn output(definition: ContentId, quality: ItemQuality) -> CraftedItemDefinition {
        CraftedItemDefinition {
            definition,
            charges: None,
            quality,
            custom_name: None,
        }
    }

    fn crafting_check() -> CraftingCheckDefinition {
        CraftingCheckDefinition {
            ability: Ability::Wisdom,
            skill: None,
            dc: 11,
            exceptional_margin: 5,
            mode: RollMode::Normal,
            modifier: 0,
        }
    }

    #[test]
    fn campaign_validation_reports_loot_item_scene_and_table_references() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo");
        let mut campaign = load_campaign(&root).expect("academy campaign should load");
        campaign.loot = LootCatalog {
            tables: vec![LootTable {
                id: ContentId::new("academy.loot.table.fixture").expect("valid table ID"),
                entries: vec![LootEntry {
                    id: ContentId::new("academy.loot.entry.fixture").expect("valid entry ID"),
                    weight: 1,
                    rewards: vec![LootReward::Stack {
                        item: ContentId::new("academy.item.missing").expect("valid item ID"),
                        quantity: 1,
                        required_quest_reward: false,
                    }],
                }],
            }],
            containers: vec![LootContainer {
                id: ContentId::new("academy.loot.container.fixture").expect("valid container ID"),
                scene: ContentId::new("academy.scene.missing").expect("valid scene ID"),
                table: ContentId::new("academy.loot.table.missing").expect("valid table ID"),
            }],
        };

        let codes = validate_campaign(&campaign)
            .into_iter()
            .map(|diagnostic| diagnostic.code)
            .collect::<Vec<_>>();

        assert!(codes.contains(&"loot.missing-item"));
        assert!(codes.contains(&"loot.missing-scene"));
        assert!(codes.contains(&"loot.missing-table"));
    }

    #[test]
    fn campaign_validation_rejects_scene_effects_that_teach_missing_recipes() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo");
        let mut campaign = load_campaign(&root).expect("academy campaign should load");
        let choice = campaign
            .scenes
            .iter_mut()
            .find_map(|scene| scene.choices.first_mut())
            .expect("academy campaign should define a scene choice");
        choice
            .effects
            .push(storyforge_core::SceneEffect::LearnRecipe {
                recipe: ContentId::new("academy.recipe.missing").expect("valid recipe ID"),
            });

        assert!(
            validate_campaign(&campaign)
                .into_iter()
                .any(|diagnostic| diagnostic.code == "scene.missing-recipe")
        );
    }

    #[test]
    fn campaign_validation_rejects_an_unknown_scene_xp_reward() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo");
        let mut campaign = load_campaign(&root).unwrap();
        campaign.ruleset.catalog.experience.awards.clear();
        assert!(validate_campaign(&campaign).iter().any(|diagnostic| {
            diagnostic.code == "scene.missing-experience-award"
                && diagnostic.message.contains("academy.xp.brass-seal")
        }));
    }

    #[test]
    fn campaign_validation_rejects_stack_rewards_for_unique_items() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo");
        let mut campaign = load_campaign(&root).expect("academy campaign should load");
        let definition = campaign
            .ruleset
            .catalog
            .items
            .first_mut()
            .expect("academy ruleset defines items");
        definition.inventory = Some(storyforge_core::InventoryItemRules {
            slot_cost: 1,
            stack_limit: None,
            quest_item: false,
            equipment_slot: None,
            equipment_requirements: Vec::new(),
            requires_attunement: false,
            attunement_requirements: Vec::new(),
            incompatible_equipment_tags: std::collections::BTreeSet::new(),
        });
        campaign.loot = LootCatalog {
            tables: vec![LootTable {
                id: ContentId::new("academy.loot.table.fixture").expect("valid table ID"),
                entries: vec![LootEntry {
                    id: ContentId::new("academy.loot.entry.fixture").expect("valid entry ID"),
                    weight: 1,
                    rewards: vec![LootReward::Stack {
                        item: definition.id.clone(),
                        quantity: 1,
                        required_quest_reward: false,
                    }],
                }],
            }],
            containers: Vec::new(),
        };

        assert!(
            validate_campaign(&campaign)
                .iter()
                .any(|diagnostic| diagnostic.code == "loot.reward-kind-mismatch")
        );
    }

    #[test]
    fn campaign_validation_reports_runtime_shop_and_recipe_reference_errors() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo");
        let mut campaign = load_campaign(&root).expect("academy campaign should load");
        let item_without_profile = campaign.ruleset.catalog.items[0].id.clone();
        let missing_item = ContentId::new("academy.item.missing").expect("valid item ID");
        let missing_location =
            ContentId::new("academy.location.missing").expect("valid location ID");
        let product = ShopProductDefinition {
            item: item_without_profile.clone(),
            stock: 3,
            base_unit_price: Money::new(5).expect("test price is nonnegative"),
            modifiers: PriceModifiers::default(),
            buyback: Some(BuybackDefinition {
                base_unit_price: Money::new(2).expect("buyback price is nonnegative"),
                modifiers: PriceModifiers::default(),
            }),
        };
        campaign.shops = ShopCatalog {
            shops: vec![ShopDefinition {
                id: ContentId::new("academy.shop.invalid").expect("valid shop ID"),
                title: "  ".to_owned(),
                location: missing_location.clone(),
                products: vec![
                    ShopProductDefinition {
                        item: missing_item.clone(),
                        ..product.clone()
                    },
                    product.clone(),
                    product,
                ],
            }],
        };
        campaign.recipes = RecipeCatalog {
            recipes: vec![RecipeDefinition {
                id: ContentId::new("academy.recipe.invalid").expect("valid recipe ID"),
                ingredients: vec![
                    IngredientRequirement {
                        item: missing_item.clone(),
                        quantity: 1,
                    },
                    IngredientRequirement {
                        item: item_without_profile,
                        quantity: 1,
                    },
                ],
                flawed: vec![output(missing_item.clone(), ItemQuality::Flawed)],
                standard: vec![output(missing_item.clone(), ItemQuality::Standard)],
                exceptional: vec![output(missing_item, ItemQuality::Exceptional)],
                check: Some(CraftingCheckDefinition {
                    skill: Some(
                        ContentId::new("academy.skill.missing").expect("valid missing skill ID"),
                    ),
                    ..crafting_check()
                }),
                duration_minutes: 30,
                required_location: Some(missing_location),
                required_tool: Some(
                    ContentId::new("academy.item.missing-tool").expect("valid missing tool ID"),
                ),
            }],
        };

        let codes = validate_campaign(&campaign)
            .into_iter()
            .map(|diagnostic| diagnostic.code)
            .collect::<Vec<_>>();

        for code in [
            "shop.empty-title",
            "shop.missing-location",
            "shop.duplicate-product",
            "shop.missing-item",
            "shop.item-without-inventory-profile",
            "recipe.missing-item",
            "recipe.item-without-inventory-profile",
            "recipe.missing-skill",
            "recipe.missing-location",
            "recipe.missing-tool",
        ] {
            assert!(codes.contains(&code), "expected diagnostic {code}");
        }
    }

    #[test]
    fn valid_runtime_shop_and_recipe_build_core_rules() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../campaigns/academy-demo");
        let mut campaign = load_campaign(&root).expect("academy campaign should load");
        let item_ids = campaign
            .ruleset
            .catalog
            .items
            .iter()
            .take(4)
            .map(|item| item.id.clone())
            .collect::<Vec<_>>();
        assert_eq!(item_ids.len(), 4, "fixture needs four item definitions");
        for (index, item) in campaign
            .ruleset
            .catalog
            .items
            .iter_mut()
            .take(4)
            .enumerate()
        {
            item.inventory = Some(inventory_profile((index == 0).then_some(10)));
        }
        let location = campaign
            .world
            .locations
            .first()
            .expect("Academy defines a world location")
            .id
            .clone();
        let shop_id = ContentId::new("academy.shop.apothecary").expect("valid shop ID");
        campaign.shops = ShopCatalog {
            shops: vec![ShopDefinition {
                id: shop_id.clone(),
                title: "Academy Apothecary".to_owned(),
                location,
                products: vec![ShopProductDefinition {
                    item: item_ids[0].clone(),
                    stock: 4,
                    base_unit_price: Money::new(7).expect("price is nonnegative"),
                    modifiers: PriceModifiers::default(),
                    buyback: None,
                }],
            }],
        };
        campaign.recipes = RecipeCatalog {
            recipes: vec![RecipeDefinition {
                id: ContentId::new("academy.recipe.tonic").expect("valid recipe ID"),
                ingredients: vec![IngredientRequirement {
                    item: item_ids[0].clone(),
                    quantity: 2,
                }],
                flawed: vec![output(item_ids[1].clone(), ItemQuality::Flawed)],
                standard: vec![output(item_ids[2].clone(), ItemQuality::Standard)],
                exceptional: vec![output(item_ids[3].clone(), ItemQuality::Exceptional)],
                check: Some(crafting_check()),
                duration_minutes: 30,
                required_location: None,
                required_tool: None,
            }],
        };

        let diagnostics = validate_campaign(&campaign);
        assert!(
            diagnostics
                .iter()
                .all(|diagnostic| !diagnostic.code.starts_with("shop.")
                    && !diagnostic.code.starts_with("recipe.")),
            "valid commerce content should pass its validators: {diagnostics:?}"
        );
        let runtime_shops = campaign.runtime_shops().expect("shop should build");
        assert_eq!(runtime_shops[0].id(), &shop_id);
        assert_eq!(
            runtime_shops[0]
                .quote_buy(&item_ids[0], 2)
                .expect("configured product should be purchasable")
                .total(),
            Money::new(14).unwrap()
        );
        assert!(campaign.crafting_rules().is_ok());
    }
}
