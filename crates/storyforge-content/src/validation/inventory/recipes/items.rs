//! Checks recipe structure and the items consumed or created.

use super::super::super::{Diagnostic, LoadedCampaign, Severity};
use storyforge_core::RecipeDefinition;

pub(super) fn validate(
    campaign: &LoadedCampaign,
    recipe: &RecipeDefinition,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let recipe_path = Some(campaign.root.join("recipes.ron"));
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
