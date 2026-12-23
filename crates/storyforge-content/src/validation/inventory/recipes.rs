//! Coordinates recipe reference validation.

use super::super::{BTreeSet, Diagnostic, LoadedCampaign, Severity};

mod items;
mod requirements;

pub(super) fn validate<'a>(
    campaign: &'a LoadedCampaign,
    diagnostics: &mut Vec<Diagnostic>,
) -> BTreeSet<&'a str> {
    let recipe_path = Some(campaign.root.join("recipes.ron"));
    let mut recipe_ids = BTreeSet::new();
    let mut deconstruction_items = BTreeSet::new();
    for recipe in &campaign.recipes.recipes {
        if !recipe_ids.insert(recipe.id.as_str()) {
            diagnostics.push(Diagnostic {
                severity: Severity::Error,
                code: "recipe.duplicate-id",
                message: format!("recipe ID `{}` appears more than once", recipe.id),
                path: recipe_path.clone(),
            });
        }
        requirements::validate_deconstruction(
            campaign,
            recipe,
            &mut deconstruction_items,
            diagnostics,
        );
        requirements::validate_checks(campaign, recipe, diagnostics);
        requirements::validate_requirements(campaign, recipe, diagnostics);
        items::validate(campaign, recipe, diagnostics);
    }
    recipe_ids
}
