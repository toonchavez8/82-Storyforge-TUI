//! Crafting rendering and presentation.

use super::{
    App, RecipeDefinition, WorldClock, ability_title, foresight_roll_labels,
    quest_deadline_warnings,
};

pub(super) fn render_crafting_actions(app: &App) -> String {
    if app.crafting_deconstruction {
        let mut lines = vec![String::new(), "Potions to analyze".to_owned()];
        for (index, item) in app.engine.potion_deconstruction_items().iter().enumerate() {
            let marker = if index == app.crafting_selected {
                ">"
            } else {
                " "
            };
            let title = item
                .custom_name
                .clone()
                .unwrap_or_else(|| crafting_item_title(app, &item.definition_id));
            lines.push(format!("{marker} {title} #{}", item.instance_id.0));
        }
        lines.extend([
            String::new(),
            "[Up/Down] Choose  [Enter] Analyze".to_owned(),
            "[Left/Right] Spell slot".to_owned(),
            "[x] Recipes  [Esc] Back".to_owned(),
        ]);
        return lines.join("\n");
    }
    let recipes = app.known_crafting_recipes();
    if recipes.is_empty() {
        return "\nNo recipes have been learned.\n\n[x] Analyze potions\n[Esc] Back".to_owned();
    }

    let mut lines = vec![String::new()];
    for (index, recipe) in recipes.iter().enumerate() {
        let marker = if index == app.crafting_selected {
            ">"
        } else {
            " "
        };
        lines.push(format!("{marker} {}", crafting_recipe_title(app, recipe)));
    }
    lines.extend([
        String::new(),
        "[Up/Down] Choose  [Enter] Brew".to_owned(),
        "[x] Analyze potions".to_owned(),
        "[Esc] Back".to_owned(),
    ]);
    if recipes
        .get(app.crafting_selected)
        .is_some_and(|recipe| recipe.ingredient_quality.is_some())
    {
        lines.insert(
            lines.len().saturating_sub(1),
            format!(
                "[Left/Right] Grade: {} (DM-assessed)",
                ingredient_quality_title(app.crafting_ingredient_quality)
            ),
        );
    }
    lines.join("\n")
}

pub(super) fn crafting_outcome_lines(
    app: &App,
    preview: &storyforge_core::CraftingPreview,
) -> [String; 2] {
    if let (Some(grade), Some(outcome)) = (preview.ingredient_quality, preview.quality_outcome) {
        return [
            format!(
                "Input grade: {} (DM-assessed).",
                ingredient_quality_title(grade)
            ),
            format!(
                "Result: {} (quality matrix; no roll).",
                craft_outcome_title(outcome)
            ),
        ];
    }
    if let Some(check) = &preview.check {
        let skill = check.skill.as_ref().map_or_else(
            || format!("{} check", ability_title(check.ability)),
            |skill_id| format!("{} check", crafting_skill_title(app, skill_id)),
        );
        let modifier = preview
            .check_modifier
            .map_or_else(|| "unavailable".to_owned(), |value| format!("{value:+}"));
        [
            format!(
                "Check: {skill} {modifier} vs DC {} ({} exceptional)",
                check.dc, check.exceptional_margin
            ),
            "Result: flawed on a miss, standard on success, exceptional at the margin.".to_owned(),
        ]
    } else {
        [
            "Check: None (crafting uses no roll).".to_owned(),
            "Result: standard outcome.".to_owned(),
        ]
    }
}

pub(super) fn crafting_duration_line(duration_minutes: u32) -> String {
    if duration_minutes == 0 {
        "Duration: Instant".to_owned()
    } else {
        format!("Duration: {duration_minutes} minutes")
    }
}

pub(super) fn ingredient_quality_title(
    quality: storyforge_core::IngredientQuality,
) -> &'static str {
    match quality {
        storyforge_core::IngredientQuality::Poor => "Poor",
        storyforge_core::IngredientQuality::Normal => "Normal",
        storyforge_core::IngredientQuality::Superior => "Superior",
    }
}

pub(super) fn craft_outcome_title(outcome: storyforge_core::CraftOutcome) -> &'static str {
    match outcome {
        storyforge_core::CraftOutcome::Flawed => "Flawed",
        storyforge_core::CraftOutcome::Standard => "Normal",
        storyforge_core::CraftOutcome::Exceptional => "Exceptional",
    }
}

pub(super) fn render_crafting_preview(app: &App) -> String {
    if app.crafting_deconstruction {
        return render_potion_deconstruction_preview(app);
    }
    let recipes = app.known_crafting_recipes();
    let Some(recipe) = recipes.get(app.crafting_selected).copied() else {
        return "\nNo known recipes are available.\n\nLearn a recipe through the story to see its preview here.".to_owned();
    };
    let ingredient_quality = recipe
        .ingredient_quality
        .as_ref()
        .map(|_| app.crafting_ingredient_quality);
    let Some(preview) = app
        .engine
        .crafting_preview_for_ingredient_quality(&recipe.id, ingredient_quality)
    else {
        return "\nThis recipe is not available in the active campaign.".to_owned();
    };

    let mut lines = vec![
        String::new(),
        format!("Recipe: {}", crafting_recipe_title(app, recipe)),
    ];
    if app.engine.can_use_crafting_foresight(&recipe.id)
        && let Some(rolls) = foresight_roll_labels(app.engine.state())
    {
        lines.push(format!("Foresight {rolls} · press a number to brew"));
    }
    lines.push(crafting_duration_line(preview.duration_minutes));
    if preview.duration_minutes > 0
        && let (Some(start), Some(end)) = (preview.current_minute, preview.completion_minute)
    {
        lines.push(format!(
            "Time: {} → {}",
            WorldClock {
                total_minutes: start
            }
            .display(),
            WorldClock { total_minutes: end }.display()
        ));
    }
    lines.extend(quest_deadline_warnings(
        app,
        u64::from(preview.duration_minutes),
    ));

    lines.push(String::new());
    lines.extend(crafting_outcome_lines(app, &preview));

    lines.push(String::new());
    lines.push("Ingredients:".to_owned());
    for ingredient in &preview.ingredients {
        lines.push(format!(
            "- {}  {}/{}",
            crafting_item_title(app, &ingredient.item),
            ingredient.available,
            ingredient.required
        ));
    }
    if let Some(tool) = &recipe.required_tool {
        lines.push(format!("Tool: {}", crafting_item_title(app, tool)));
    }
    if let Some(location) = &recipe.required_location {
        lines.push(format!("Location: {}", app.location_title(location)));
    }
    if let Some(permission) = &recipe.required_permission {
        lines.push(format!("Permission: {}", permission.description));
    }
    if !preview.due_schedules.is_empty() {
        lines.push(format!(
            "Schedule hooks due: {}",
            preview
                .due_schedules
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }

    lines.push(String::new());
    if let Some(reason) = &preview.blocked_reason {
        lines.push(format!("Unavailable: {reason}"));
    } else {
        lines.push("Inventory capacity is checked again when you brew.".to_owned());
        lines.push("Press Enter to brew; Esc returns without spending anything.".to_owned());
    }
    lines.join("\n")
}

pub(super) fn render_potion_deconstruction_preview(app: &App) -> String {
    let mut lines = vec![String::new()];
    if let Some(message) = &app.creation_message {
        lines.push(message.clone());
        lines.push(String::new());
    }
    let Some(item) = app
        .engine
        .potion_deconstruction_items()
        .get(app.crafting_selected)
        .cloned()
    else {
        lines.push("No carried potions can teach an unknown recipe.".to_owned());
        return lines.join("\n");
    };
    let Some(profile) = app.engine.potion_deconstruction_profile(item.instance_id) else {
        return lines.join("\n");
    };
    let spell = app
        .campaign
        .as_ref()
        .and_then(|campaign| {
            campaign
                .ruleset
                .catalog
                .spells
                .iter()
                .find(|spell| spell.id == profile.spell)
        })
        .map_or_else(|| profile.spell.to_string(), |spell| spell.title.clone());
    lines.push(format!(
        "Potion: {}",
        crafting_item_title(app, &item.definition_id)
    ));
    lines.push(format!(
        "Spell: {spell}  (slot {})",
        app.deconstruction_slot
    ));
    lines.push(format!(
        "Check: {} vs DC {}",
        crafting_skill_title(app, &profile.skill),
        profile.dc
    ));
    match app
        .engine
        .potion_deconstruction_preview(item.instance_id, app.deconstruction_slot)
    {
        Ok(modifier) => {
            if app
                .engine
                .can_use_potion_deconstruction_foresight(item.instance_id, app.deconstruction_slot)
                && let Some(rolls) = foresight_roll_labels(app.engine.state())
            {
                lines.insert(0, format!("Foresight {rolls} · press a number to analyze"));
            }
            lines.push(format!("Modifier: {modifier:+}"));
            lines.push("Analysis destroys the potion and spends the spell slot.".to_owned());
            lines.push("Press Enter to analyze.".to_owned());
        }
        Err(reason) => lines.push(format!("Unavailable: {reason}")),
    }
    lines.join("\n")
}

pub(super) fn crafting_recipe_title(app: &App, recipe: &RecipeDefinition) -> String {
    recipe.standard.first().map_or_else(
        || recipe.id.to_string(),
        |result| crafting_item_title(app, &result.definition),
    )
}

pub(super) fn crafting_item_title(app: &App, item_id: &storyforge_core::ContentId) -> String {
    app.campaign
        .as_ref()
        .and_then(|campaign| {
            campaign
                .ruleset
                .catalog
                .items
                .iter()
                .find(|item| &item.id == item_id)
        })
        .map_or_else(|| item_id.to_string(), |item| item.title.clone())
}

pub(super) fn crafting_skill_title(app: &App, skill_id: &storyforge_core::ContentId) -> String {
    app.campaign
        .as_ref()
        .and_then(|campaign| {
            campaign
                .ruleset
                .catalog
                .skills
                .iter()
                .find(|skill| &skill.id == skill_id)
        })
        .map_or_else(|| skill_id.to_string(), |skill| skill.title.clone())
}
