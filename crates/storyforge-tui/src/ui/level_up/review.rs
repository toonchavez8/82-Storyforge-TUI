//! Confirmation and summary text for staged level-up choices.

use super::{App, level_up_metamagic_title, level_up_option_title, level_up_spell_title};
use storyforge_core::{ContentId, LevelUpChoiceGrant};

pub(in crate::ui) fn level_up_review_text(
    app: &App,
    workflow: &crate::app::LevelUpWorkflow,
) -> String {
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

pub(in crate::ui) fn level_up_summary_text(app: &App) -> String {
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
        append_feature_choice_summary(app, index, grant, selected, &mut lines);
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

fn append_feature_choice_summary(
    app: &App,
    index: usize,
    grant: &LevelUpChoiceGrant,
    selected: &[ContentId],
    lines: &mut Vec<String>,
) {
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
    let choice_label = if grant.replace_existing {
        format!("{category_title} replacement")
    } else {
        format!("{category_title} choices")
    };
    lines.push(format!(
        "{choice_label}: {}/{}–{}",
        selected.len(),
        app.level_up_feature_choice_minimum(index),
        grant.maximum
    ));
    for option_id in selected {
        let action = if grant.replace_existing {
            "Replace with"
        } else {
            "+"
        };
        lines.push(format!(
            "{action} {}",
            level_up_option_title(app, option_id)
        ));
    }
}
