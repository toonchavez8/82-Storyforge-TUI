//! Level up rendering and presentation.

use super::{App, Constraint, Focus, Frame, Layout, LevelUpMode, Rect, render_pane};

/// Renders staged class progression choices and their review summary.
pub(super) fn render_level_up_screen(frame: &mut Frame, area: Rect, app: &App) {
    let [list_area, details_area] =
        Layout::horizontal([Constraint::Percentage(45), Constraint::Percentage(55)]).areas(area);
    let mode_title = level_up_mode_title(app);
    render_pane(
        frame,
        list_area,
        &mode_title,
        level_up_choices_text(app),
        app.theme,
        app.focus == Focus::Actions,
        0,
    );
    render_pane(
        frame,
        details_area,
        "Level-up Details",
        level_up_details_text(app),
        app.theme,
        app.focus == Focus::Character,
        0,
    );
}

pub(super) fn level_up_mode_title(app: &App) -> String {
    match app.level_up.as_ref().map(|workflow| workflow.mode) {
        Some(LevelUpMode::Class) => "Choose Class".to_owned(),
        Some(LevelUpMode::Cantrips) => "New Cantrips".to_owned(),
        Some(LevelUpMode::Spells) => "New Spells".to_owned(),
        Some(LevelUpMode::Replacements) => "Spell Replacements".to_owned(),
        Some(LevelUpMode::Metamagic) => "New Metamagic Options".to_owned(),
        Some(LevelUpMode::FeatureChoices(index)) => app
            .level_up
            .as_ref()
            .and_then(|workflow| workflow.feature_choices.get(index))
            .and_then(|grant| {
                app.campaign.as_ref().and_then(|campaign| {
                    campaign
                        .ruleset
                        .catalog
                        .creation_categories
                        .iter()
                        .find(|category| category.id == grant.category)
                        .map(|category| format!("{} Choices", category.title))
                })
            })
            .unwrap_or_else(|| "Class and School Choices".to_owned()),
        Some(LevelUpMode::Review) => "Review Level-up".to_owned(),
        None => "Level-up Unavailable".to_owned(),
    }
}

pub(super) fn level_up_class_choices_text(
    app: &App,
    workflow: &crate::app::LevelUpWorkflow,
) -> String {
    workflow
        .class_options
        .iter()
        .enumerate()
        .map(|(index, id)| {
            let cursor = if index == workflow.selected { ">" } else { " " };
            let active = if id == &workflow.class_id {
                " [selected]"
            } else {
                ""
            };
            format!("{cursor} {}{active}", app.level_up_class_title(id))
        })
        .collect::<Vec<_>>()
        .join("\n")
}

pub(super) fn level_up_spell_choice_status(
    app: &App,
    workflow: &crate::app::LevelUpWorkflow,
) -> Vec<String> {
    let mut lines = vec![
        String::new(),
        format!(
            "Class level {} -> {}",
            workflow.previous_level, workflow.next_level
        ),
    ];
    match workflow.mode {
        LevelUpMode::Cantrips => lines.push(format!(
            "Selected: {}/{}",
            workflow.selection.new_cantrips.len(),
            workflow.cantrips_required
        )),
        LevelUpMode::Spells => lines.push(format!(
            "Selected: {}/{}",
            workflow.selection.new_spells.len(),
            workflow.spells_required
        )),
        LevelUpMode::Replacements => {
            lines.push(format!(
                "Exchanges: {}/{}",
                workflow.selection.replacements.len(),
                workflow.replacements_allowed
            ));
            lines.push(
                if let Some(previous) = &workflow.pending_replacement_source {
                    format!(
                        "Choose a replacement for {}",
                        level_up_spell_title(app, previous)
                    )
                } else {
                    "Choose a known spell to exchange".to_owned()
                },
            );
        }
        LevelUpMode::Class
        | LevelUpMode::Metamagic
        | LevelUpMode::FeatureChoices(_)
        | LevelUpMode::Review => {}
    }
    lines
}

pub(super) fn level_up_choices_text(app: &App) -> String {
    let Some(workflow) = app.level_up.as_ref() else {
        return format!(
            "\n{}",
            app.level_up_message
                .as_deref()
                .unwrap_or("No level-up draft is available.")
        );
    };
    if workflow.mode == LevelUpMode::Review {
        return level_up_summary_text(app);
    }
    if workflow.mode == LevelUpMode::Class {
        return level_up_class_choices_text(app, workflow);
    }
    if workflow.mode == LevelUpMode::Metamagic {
        return level_up_metamagic_choices_text(app);
    }
    if let LevelUpMode::FeatureChoices(index) = workflow.mode {
        return level_up_feature_choices_text(app, index);
    }
    let candidates = app.level_up_candidates();
    if candidates.is_empty() {
        return match workflow.mode {
            LevelUpMode::Replacements if workflow.pending_replacement_source.is_some() => {
                "\nNo eligible replacement spells are available. Press Backspace to cancel this exchange.".to_owned()
            }
            LevelUpMode::Replacements => {
                if workflow.selection.replacements.len() == workflow.replacements_allowed {
                    "\nAll available exchanges are staged. Press Tab to continue or Backspace to undo the last exchange.".to_owned()
                } else {
                    "\nNo eligible known spells are available to exchange.".to_owned()
                }
            }
            LevelUpMode::FeatureChoices(_) => {
                "\nNo eligible class or school options are available.".to_owned()
            }
            _ => "\nNo eligible spells are available from this class's configured grant.".to_owned(),
        };
    }
    let mut lines = level_up_spell_choice_status(app, workflow);
    lines.push(String::new());
    for (index, spell) in candidates.iter().enumerate() {
        let marker = if index == workflow.selected { ">" } else { " " };
        let selected = app.level_up_candidate_selected(&spell.id);
        let check = if selected { "[x]" } else { "[ ]" };
        let level = if spell.level == 0 {
            "Cantrip".to_owned()
        } else {
            format!("Level {}", spell.level)
        };
        let label = if workflow.mode == LevelUpMode::Replacements
            && workflow.pending_replacement_source.is_none()
        {
            "Replace"
        } else {
            "Choose"
        };
        lines.push(format!("{marker} {check} {label} {level}: {}", spell.title));
    }
    if let Some(message) = &workflow.message {
        lines.push(String::new());
        lines.push(message.clone());
    }
    lines.join("\n")
}

pub(super) fn level_up_feature_choices_text(app: &App, index: usize) -> String {
    let Some(workflow) = app.level_up.as_ref() else {
        return "\nNo level-up draft is available.".to_owned();
    };
    let Some(grant) = workflow.feature_choices.get(index) else {
        return "\nThis level has no feature-choice grant.".to_owned();
    };
    let candidates = app.level_up_feature_choice_candidates();
    let selected_count = workflow
        .selection
        .new_feature_choices
        .get(&grant.category)
        .map_or(0, Vec::len);
    let minimum = app.level_up_feature_choice_minimum(index);
    if candidates.is_empty() {
        return format!(
            "\nNo eligible options are available. This level requires {} to {} choice(s).",
            minimum, grant.maximum
        );
    }
    let mut lines = vec![
        String::new(),
        format!(
            "Class level {} -> {}",
            workflow.previous_level, workflow.next_level
        ),
        format!(
            "Selected: {selected_count}/{} (minimum {})",
            grant.maximum, minimum
        ),
        String::new(),
    ];
    for (candidate_index, option) in candidates.iter().enumerate() {
        let marker = if candidate_index == workflow.selected {
            ">"
        } else {
            " "
        };
        let check = if app.level_up_candidate_selected(&option.id) {
            "[x]"
        } else {
            "[ ]"
        };
        lines.push(format!("{marker} {check} Choose {}", option.title));
    }
    if let Some(message) = &workflow.message {
        lines.push(String::new());
        lines.push(message.clone());
    }
    lines.join("\n")
}

pub(super) fn level_up_metamagic_choices_text(app: &App) -> String {
    let Some(workflow) = app.level_up.as_ref() else {
        return "\nNo level-up draft is available.".to_owned();
    };
    let candidates = app.level_up_metamagic_candidates();
    if candidates.is_empty() {
        return "\nNo unlearned Metamagic options are available.".to_owned();
    }
    let mut lines = vec![
        String::new(),
        format!(
            "Class level {} -> {}",
            workflow.previous_level, workflow.next_level
        ),
        format!(
            "Selected: {}/{}",
            workflow.selection.new_metamagic.len(),
            workflow.metamagic_required
        ),
        String::new(),
    ];
    for (index, option) in candidates.iter().enumerate() {
        let marker = if index == workflow.selected { ">" } else { " " };
        let selected = app.level_up_candidate_selected(&option.id);
        let check = if selected { "[x]" } else { "[ ]" };
        lines.push(format!("{marker} {check} Choose {}", option.title));
    }
    if let Some(message) = &workflow.message {
        lines.push(String::new());
        lines.push(message.clone());
    }
    lines.join("\n")
}

pub(super) fn level_up_details_text(app: &App) -> String {
    let Some(workflow) = app.level_up.as_ref() else {
        return format!(
            "\n{}",
            app.level_up_message
                .as_deref()
                .unwrap_or("Level-up is unavailable for this character.")
        );
    };
    if workflow.mode == LevelUpMode::Review {
        return level_up_review_text(app, workflow);
    }
    if workflow.mode == LevelUpMode::Class {
        return "\nChoose a class to advance or enter. Changing class clears staged choices."
            .to_owned();
    }
    if workflow.mode == LevelUpMode::Metamagic {
        let Some(option) = app
            .level_up_metamagic_candidates()
            .get(workflow.selected)
            .copied()
        else {
            return "\nChoose an available Metamagic option.".to_owned();
        };
        let mut lines = vec![
            String::new(),
            option.title.clone(),
            String::new(),
            option.description.clone(),
            String::new(),
            "Metamagic spending and cast effects are not resolved by level-up.".to_owned(),
        ];
        if let Some(message) = &workflow.message {
            lines.push(String::new());
            lines.push(message.clone());
        }
        return lines.join("\n");
    }
    if let LevelUpMode::FeatureChoices(index) = workflow.mode {
        return level_up_feature_choice_details_text(app, index);
    }
    let Some(spell) = app.level_up_candidates().get(workflow.selected).copied() else {
        return match workflow.mode {
            LevelUpMode::Replacements => workflow.pending_replacement_source.as_ref().map_or_else(
                || "\nNo spell is selected for exchange.".to_owned(),
                |previous| {
                    format!(
                        "\nNo spell can replace {} under the active class grant and slot progression.",
                        level_up_spell_title(app, previous)
                    )
                },
            ),
            LevelUpMode::Metamagic => "\nChoose a Metamagic option from the active class category.".to_owned(),
            LevelUpMode::FeatureChoices(_) => "\nChoose an available class or school option.".to_owned(),
            _ => "\nNo spell is selected. This level-up uses only spells granted by the active class.".to_owned(),
        };
    };
    let mut lines = vec![
        String::new(),
        spell.title.clone(),
        if spell.level == 0 {
            "Cantrip".to_owned()
        } else {
            format!("Level {} spell", spell.level)
        },
        format!("School: {}", spell.school),
        String::new(),
        spell.description.clone(),
    ];
    if workflow.mode == LevelUpMode::Replacements
        && let Some(previous) = &workflow.pending_replacement_source
    {
        lines.push(String::new());
        lines.push(format!(
            "Replacing: {}",
            level_up_spell_title(app, previous)
        ));
    }
    if let Some(message) = &workflow.message {
        lines.push(String::new());
        lines.push(message.clone());
    }
    lines.join("\n")
}

pub(super) fn level_up_review_text(app: &App, workflow: &crate::app::LevelUpWorkflow) -> String {
    let mut lines = vec![
        String::new(),
        format!(
            "{} -> class level {}",
            app.level_up_class_title(&workflow.class_id),
            workflow.next_level
        ),
        String::new(),
        "Press Enter to confirm level-up.".to_owned(),
    ];
    if let Some(sides) = workflow.hit_die {
        let method = if workflow.selection.roll_hit_points {
            format!("Roll 1d{sides} on confirmation")
        } else {
            "Take the fixed gain".to_owned()
        };
        lines.push(format!("Hit points: {method}"));
        lines.push("Your class ability modifier applies to the gain.".to_owned());
        lines.push("←/→ Change hit point method".to_owned());
    }
    if let Some(message) = &workflow.message {
        lines.push(String::new());
        lines.push(message.clone());
    }
    lines.join("\n")
}

pub(super) fn level_up_feature_choice_details_text(app: &App, index: usize) -> String {
    let Some(workflow) = app.level_up.as_ref() else {
        return "\nNo level-up draft is available.".to_owned();
    };
    let Some(option) = app
        .level_up_feature_choice_candidates()
        .get(workflow.selected)
        .copied()
    else {
        return "\nChoose an available class or school option.".to_owned();
    };
    let mut lines = vec![
        String::new(),
        option.title.clone(),
        String::new(),
        option.description.clone(),
    ];
    if let Some(grant) = workflow.feature_choices.get(index) {
        lines.extend([
            String::new(),
            format!("Choice category: {}", grant.category),
        ]);
    }
    if let Some(message) = &workflow.message {
        lines.push(String::new());
        lines.push(message.clone());
    }
    lines.join("\n")
}

pub(super) fn level_up_summary_text(app: &App) -> String {
    let Some(workflow) = app.level_up.as_ref() else {
        return String::new();
    };
    let mut lines = vec![
        String::new(),
        format!("Class: {}", app.level_up_class_title(&workflow.class_id)),
        format!(
            "Class level {} -> {}",
            workflow.previous_level, workflow.next_level
        ),
        format!(
            "New cantrips: {}/{}",
            workflow.selection.new_cantrips.len(),
            workflow.cantrips_required
        ),
        format!(
            "New leveled spells: {}/{}",
            workflow.selection.new_spells.len(),
            workflow.spells_required
        ),
        format!(
            "Spell replacements: {}/{} maximum",
            workflow.selection.replacements.len(),
            workflow.replacements_allowed
        ),
        format!(
            "New Metamagic options: {}/{}",
            workflow.selection.new_metamagic.len(),
            workflow.metamagic_required
        ),
    ];
    for spell_id in &workflow.selection.new_cantrips {
        lines.push(format!(
            "+ Cantrip: {}",
            level_up_spell_title(app, spell_id)
        ));
    }
    for spell_id in &workflow.selection.new_spells {
        lines.push(format!("+ Spell: {}", level_up_spell_title(app, spell_id)));
    }
    for replacement in &workflow.selection.replacements {
        lines.push(format!(
            "{} -> {}",
            level_up_spell_title(app, &replacement.previous),
            level_up_spell_title(app, &replacement.replacement)
        ));
    }
    for option_id in &workflow.selection.new_metamagic {
        lines.push(format!(
            "+ Metamagic: {}",
            level_up_metamagic_title(app, option_id)
        ));
    }
    for (index, grant) in workflow.feature_choices.iter().enumerate() {
        let selected = workflow
            .selection
            .new_feature_choices
            .get(&grant.category)
            .map_or(&[][..], Vec::as_slice);
        let category_title = app
            .campaign
            .as_ref()
            .and_then(|campaign| {
                campaign
                    .ruleset
                    .catalog
                    .creation_categories
                    .iter()
                    .find(|category| category.id == grant.category)
            })
            .map_or_else(
                || grant.category.to_string(),
                |category| category.title.clone(),
            );
        lines.push(format!(
            "{category_title} choices: {}/{}–{}",
            selected.len(),
            app.level_up_feature_choice_minimum(index),
            grant.maximum
        ));
        for option_id in selected {
            lines.push(format!(
                "+ {category_title}: {}",
                level_up_option_title(app, option_id)
            ));
        }
    }
    if let Some(previous) = &workflow.pending_replacement_source {
        lines.push(format!(
            "Incomplete exchange: {} is waiting for a replacement.",
            level_up_spell_title(app, previous)
        ));
    }
    if let Some(message) = &workflow.message {
        lines.push(String::new());
        lines.push(message.clone());
    }
    lines.join("\n")
}

pub(super) fn level_up_metamagic_title(
    app: &App,
    option_id: &storyforge_core::ContentId,
) -> String {
    level_up_option_title(app, option_id)
}

pub(super) fn level_up_option_title(app: &App, option_id: &storyforge_core::ContentId) -> String {
    app.campaign
        .as_ref()
        .and_then(|campaign| {
            campaign
                .ruleset
                .catalog
                .options
                .iter()
                .find(|option| &option.id == option_id)
        })
        .map_or_else(|| option_id.to_string(), |option| option.title.clone())
}

pub(super) fn level_up_spell_title(app: &App, spell_id: &storyforge_core::ContentId) -> String {
    app.campaign
        .as_ref()
        .and_then(|campaign| {
            campaign
                .ruleset
                .catalog
                .spells
                .iter()
                .find(|spell| &spell.id == spell_id)
        })
        .map_or_else(|| spell_id.to_string(), |spell| spell.title.clone())
}
