//! Creation rendering and presentation.

use super::{
    Ability, AbilityScores, App, Block, Cell, Constraint, CreationStage, CreationStepKind, Frame,
    Layout, Line, OptionDetailBlock, Rect, Row, Span, Style, Table, Text, creation_summary,
    format_rule_value, render_pane,
};

/// Creation details use the same fixed sidebar geometry and focus treatment as inventory.
pub(super) fn render_creation_details_panel(frame: &mut Frame, area: Rect, app: &App) {
    let theme = app.theme;
    let options = app.creation_options();
    let Some(option) = options.get(app.creation_selected) else {
        render_pane(
            frame,
            area,
            "Details [i] Close",
            "Choose an entry to read its details.",
            theme,
            true,
            0,
        );
        return;
    };
    let category = app
        .campaign
        .as_ref()
        .and_then(|campaign| {
            campaign
                .ruleset
                .catalog
                .options
                .iter()
                .find(|candidate| candidate.id == option.id)
                .and_then(|candidate| {
                    campaign
                        .ruleset
                        .catalog
                        .creation_categories
                        .iter()
                        .find(|category| category.id == candidate.category)
                })
        })
        .map_or_else(
            || "Creation choice".to_owned(),
            |category| category.title.clone(),
        );
    let values = app
        .campaign
        .as_ref()
        .and_then(|campaign| {
            campaign
                .ruleset
                .catalog
                .options
                .iter()
                .find(|candidate| candidate.id == option.id)
        })
        .map(|option| {
            option
                .values
                .iter()
                .map(|(key, value)| format!("{key}: {}", format_rule_value(value)))
                .collect::<Vec<_>>()
                .join(", ")
        })
        .filter(|values| !values.is_empty());
    let mut rows = vec![
        Row::new([Cell::from("Category"), Cell::from(category)]),
        Row::new([Cell::from("Choice"), Cell::from(option.title.clone())]),
        Row::new([Cell::from("Source ID"), Cell::from(option.id.to_string())]),
    ];
    if let Some(values) = values {
        rows.push(Row::new([Cell::from("Attributes"), Cell::from(values)]));
    }
    let [table_area, description_area] =
        Layout::vertical([Constraint::Length(6), Constraint::Min(4)]).areas(area);
    let table = Table::new(rows, [Constraint::Length(12), Constraint::Fill(1)])
        .header(Row::new([Cell::from("Field"), Cell::from("Value")]))
        .column_spacing(1)
        .block(
            Block::bordered()
                .title("Details [i] Close")
                .border_style(Style::default().fg(theme.focus)),
        )
        .style(Style::default().fg(theme.text).bg(theme.background));
    frame.render_widget(table, table_area);
    render_pane(
        frame,
        description_area,
        "Description",
        structured_option_details(option),
        theme,
        true,
        0,
    );
}

pub(super) fn structured_option_details(
    option: &storyforge_content::CreationOptionDefinition,
) -> String {
    let mut lines = vec![option.description.clone()];
    for block in &option.details {
        lines.push(String::new());
        match block {
            OptionDetailBlock::Prose { title, paragraphs } => {
                if let Some(title) = title {
                    lines.push(format!("== {title} =="));
                }
                for (index, paragraph) in paragraphs.iter().enumerate() {
                    if index > 0 {
                        lines.push(String::new());
                    }
                    lines.push(paragraph.clone());
                }
            }
            OptionDetailBlock::Callout { title, body } => {
                lines.push(format!("[{title}]"));
                lines.push(body.clone());
            }
            OptionDetailBlock::Table {
                title,
                columns,
                rows,
            } => {
                if let Some(title) = title {
                    lines.push(format!("== {title} =="));
                }
                lines.push(columns.join(" | "));
                lines.push(
                    columns
                        .iter()
                        .map(|column| "-".repeat(column.chars().count().max(3)))
                        .collect::<Vec<_>>()
                        .join("-+-"),
                );
                lines.extend(rows.iter().map(|row| row.join(" | ")));
            }
        }
    }
    lines.join("\n")
}

/// Renders the current creation step and the player-facing state that will be saved.
#[expect(
    clippy::too_many_lines,
    reason = "creation copy is kept in one ordered story panel"
)]
pub(super) fn render_creation_story(app: &App) -> String {
    let draft = &app.creation.draft;
    let heading = app.configured_creation_step().map_or_else(
        || format!("{:?}", app.creation.stage),
        |step| step.title.clone(),
    );
    let mut lines = vec![format!("Character creation: {heading}"), String::new()];
    match app.creation.stage {
        CreationStage::Configured => {
            let Some(step) = app.configured_creation_step() else {
                lines.push("The active ruleset step is missing.".to_owned());
                return lines.join("\n");
            };
            if !step.description.is_empty() {
                lines.push(step.description.clone());
                lines.push(String::new());
            }
            match &step.kind {
                CreationStepKind::Identity => {
                    let name_marker = if app.identity_field == crate::app::IdentityField::Name {
                        ">"
                    } else {
                        " "
                    };
                    let pronouns_marker =
                        if app.identity_field == crate::app::IdentityField::Pronouns {
                            ">"
                        } else {
                            " "
                        };
                    lines.push(format!("{name_marker} Name: {}", draft.name));
                    lines.push(format!(
                        "{pronouns_marker} Pronouns: {}",
                        ["he/him", "she/her", "they/them"][app.pronoun_selected]
                    ));
                    let age_marker = if app.identity_field == crate::app::IdentityField::Age {
                        ">"
                    } else {
                        " "
                    };
                    lines.push(format!(
                        "{age_marker} Age: {}",
                        draft
                            .age_years
                            .map_or_else(|| "optional".into(), |age| age.to_string())
                    ));
                    lines.push(
                        "Type directly. Tab switches fields. F2 edits age. Enter continues."
                            .to_owned(),
                    );
                }
                CreationStepKind::AbilityScores => lines.extend([
                    "Choose how your abilities are made.".to_owned(),
                    "Digital Roll uses six runtime-random 4d6-drop-lowest rolls.".to_owned(),
                    "Point Buy gives you 27 points across scores from 8 to 15.".to_owned(),
                    "Use Up/Down to choose a row and Left/Right to edit.".to_owned(),
                ]),
                CreationStepKind::AbilityAdjustments => {
                    let grants = app.ability_adjustment_grants();
                    if grants.is_empty() {
                        lines.push("No flexible ability increases are active.".to_owned());
                    } else {
                        lines.push("Assign each earned increase to an ability.".to_owned());
                        for grant in grants {
                            let assigned = draft
                                .ability_adjustments
                                .get(&grant.source)
                                .map_or(0, Vec::len);
                            lines.push(format!(
                                "{}: {}/{} assigned (+{} each)",
                                app.creation_title(&grant.source),
                                assigned,
                                grant.count,
                                grant.amount
                            ));
                        }
                    }
                    lines.push("Enter assigns the highlighted ability.".to_owned());
                }
                CreationStepKind::Review => {
                    lines.push(format!("Name: {} ({})", draft.name, draft.pronouns));
                    for (category, selected) in &draft.selections {
                        let title = app
                            .campaign
                            .as_ref()
                            .and_then(|campaign| {
                                campaign
                                    .ruleset
                                    .catalog
                                    .creation_categories
                                    .iter()
                                    .find(|candidate| candidate.id == *category)
                            })
                            .map_or_else(
                                || category.to_string(),
                                |category| category.title.clone(),
                            );
                        lines.push(format!(
                            "{title}: {}",
                            selected
                                .iter()
                                .map(|id| app.creation_title(id))
                                .collect::<Vec<_>>()
                                .join(", ")
                        ));
                    }
                    lines.extend([
                        String::new(),
                        "Press Enter to confirm this character.".to_owned(),
                    ]);
                }
                CreationStepKind::Category(_) => {
                    lines.push("Use Up/Down to choose. Enter selects. i opens details.".to_owned());
                }
            }
        }
        CreationStage::Identity => {
            let name_marker = if app.identity_field == crate::app::IdentityField::Name {
                ">"
            } else {
                " "
            };
            let pronouns_marker = if app.identity_field == crate::app::IdentityField::Pronouns {
                ">"
            } else {
                " "
            };
            lines.push(format!("{name_marker} Name: {}", draft.name));
            let pronouns = ["he/him", "her/she", "they/them"][app.pronoun_selected];
            lines.push(format!("{pronouns_marker} Pronouns: {pronouns}"));
            for (index, choice) in ["he/him", "her/she", "they/them"].iter().enumerate() {
                let marker = if index == app.pronoun_selected {
                    ">"
                } else {
                    " "
                };
                lines.push(format!("  {marker} {choice}"));
            }
            lines.push("[Up/Down] choose pronouns".to_owned());
            lines.push(String::new());
            let age_marker = if app.identity_field == crate::app::IdentityField::Age {
                ">"
            } else {
                " "
            };
            lines.push(format!(
                "{age_marker} Age: {}",
                draft
                    .age_years
                    .map_or_else(|| "optional".into(), |age| age.to_string())
            ));
            lines.push(
                "Type directly. Tab switches fields. F2 edits age. Enter continues.".to_owned(),
            );
        }
        CreationStage::Review => {
            lines.extend([
                format!("Name: {} ({})", draft.name, draft.pronouns),
                format!(
                    "Background: {}",
                    draft
                        .background
                        .as_ref()
                        .map_or_else(|| "missing".to_owned(), |id| creation_summary(app, id))
                ),
                format!(
                    "Traits: {}",
                    draft
                        .traits
                        .iter()
                        .map(|id| creation_summary(app, id))
                        .collect::<Vec<_>>()
                        .join(", ")
                ),
                format!(
                    "Casting: {}; study: {}",
                    draft.casting_style.map_or("missing", casting_style_title),
                    draft
                        .study_interest
                        .as_ref()
                        .map_or_else(|| "missing".to_owned(), |id| creation_summary(app, id))
                ),
                format!(
                    "Affiliation: {}",
                    draft
                        .affiliation
                        .as_ref()
                        .map_or_else(|| "missing".to_owned(), |id| creation_summary(app, id))
                ),
                format!(
                    "Equipment: {}; companion: {}",
                    draft
                        .equipment_package
                        .as_ref()
                        .map_or_else(|| "missing".to_owned(), |id| creation_summary(app, id)),
                    draft
                        .companion
                        .as_ref()
                        .map_or_else(|| "missing".to_owned(), |id| creation_summary(app, id))
                ),
                format!(
                    "Wand: {}",
                    draft
                        .wand
                        .as_ref()
                        .map_or_else(|| "missing".to_owned(), |id| creation_summary(app, id))
                ),
                String::new(),
                "Press Enter to confirm this character.".to_owned(),
            ]);
        }
        CreationStage::AbilityScores => {
            lines.extend([
                "Final step: choose how your abilities are made.".to_owned(),
                "Digital Roll uses six runtime-random 4d6-drop-lowest rolls.".to_owned(),
                "Point Buy gives you 27 points across scores from 8 to 15.".to_owned(),
                "Use Up/Down to choose a row and Left/Right to edit.".to_owned(),
            ]);
        }
        _ => {
            lines.push("Use up/down to choose. Enter selects. i opens details.".to_owned());
            if app.creation.stage == CreationStage::CompanionShop {
                lines.push(
                    "Inspect a companion with Enter; press Enter again to adopt it.".to_owned(),
                );
            }
            if app.creation.stage == CreationStage::WandShop {
                lines.push(
                    "The trial candidates are recorded the first time this shop opens.".to_owned(),
                );
            }
        }
    }
    if let Some(message) = &app.creation_message {
        lines.extend([String::new(), message.to_owned()]);
    }
    lines.join("\n")
}
/// Renders the selectable rows for the active creation stage.
pub(super) fn render_creation_actions(app: &App) -> String {
    if app.creation_step_is(CreationStepKind::Identity)
        || app.creation_step_is(CreationStepKind::Review)
    {
        return String::new();
    }
    let mut rows = Vec::new();
    let style_count = app
        .campaign
        .as_ref()
        .map_or(0, |campaign| campaign.creation.casting_styles.len());
    let options = app.creation_options();
    let background_count = if app.creation.stage == CreationStage::Background {
        options.len()
    } else {
        app.campaign
            .as_ref()
            .map_or(0, |campaign| campaign.creation.backgrounds.len())
    };
    for (index, option) in options.iter().enumerate() {
        if app.creation.stage == CreationStage::CastingStyle && index == 0 {
            rows.push("Casting style".to_owned());
        }
        if app.creation.stage == CreationStage::CastingStyle && index == style_count {
            rows.push("Study interest".to_owned());
        }
        let marker = if index == app.creation_selected {
            ">"
        } else {
            " "
        };
        let status = creation_option_status(app, index, &option.id, style_count, background_count);
        rows.push(format!("{marker} {}. {}{status}", index + 1, option.title));
    }
    rows.join("\n")
}

/// Returns the player-facing state tag for one creation option.
pub(super) fn creation_option_status(
    app: &App,
    index: usize,
    id: &storyforge_core::ContentId,
    style_count: usize,
    background_count: usize,
) -> String {
    match app.creation.stage {
        CreationStage::Configured
            if app.creation_step_is(CreationStepKind::AbilityAdjustments)
                && app
                    .active_ability_adjustment_source()
                    .as_ref()
                    .is_some_and(|source| {
                        app.creation
                            .draft
                            .ability_adjustments
                            .get(source)
                            .is_some_and(|selected| selected.contains(id))
                    }) =>
        {
            " [assigned]".to_owned()
        }
        CreationStage::Configured
            if app
                .configured_creation_step()
                .and_then(|step| match &step.kind {
                    CreationStepKind::Category(category) => Some(category),
                    _ => None,
                })
                .and_then(|category| app.creation.draft.selections.get(category))
                .is_some_and(|selected| selected.contains(id)) =>
        {
            " [selected]".to_owned()
        }
        CreationStage::Background
            if index < background_count && app.creation.draft.background.as_ref() == Some(id) =>
        {
            " [selected]".to_owned()
        }
        CreationStage::Traits if app.creation.draft.traits.contains(id) => format!(
            " [selected {}/2]",
            app.creation
                .draft
                .traits
                .iter()
                .position(|trait_id| trait_id == id)
                .map_or(1, |position| position + 1)
        ),
        CreationStage::CastingStyle
            if index < style_count
                && app.creation.draft.casting_style == casting_style_for_index(index) =>
        {
            " [selected]".to_owned()
        }
        CreationStage::StudyInterest if app.creation.draft.study_interest.as_ref() == Some(id) => {
            " [selected]".to_owned()
        }
        CreationStage::MarketArrival if app.creation.draft.affiliation.as_ref() == Some(id) => {
            " [selected]".to_owned()
        }
        CreationStage::EquipmentShop
            if app.creation.draft.equipment_package.as_ref() == Some(id) =>
        {
            " [selected]".to_owned()
        }
        CreationStage::CompanionShop if app.creation.draft.companion.as_ref() == Some(id) => {
            " [adopted]".to_owned()
        }
        CreationStage::CompanionShop if app.creation.inspected_companions.contains(id) => {
            " [met]".to_owned()
        }
        CreationStage::WandShop if app.creation.draft.wand.as_ref() == Some(id) => {
            " [selected]".to_owned()
        }
        CreationStage::WandShop if app.creation.wand_candidates.contains(id) => {
            " [trial]".to_owned()
        }
        _ => String::new(),
    }
}

/// Renders the method picker, digital roll pool, or point-buy editor.
pub(super) fn render_ability_actions(app: &App) -> Text<'static> {
    let Some(method) = app.creation.draft.ability_generation else {
        let digital_marker = if app.creation_selected == 0 { ">" } else { " " };
        let point_buy_marker = if app.creation_selected == 1 { ">" } else { " " };
        return Text::from(
            [
                format!("{digital_marker} 1. Digital Roll - let the dice decide"),
                format!("{point_buy_marker} 2. Point Buy - spend 27 points deliberately"),
                String::new(),
                "Enter to choose a method.".to_owned(),
            ]
            .join("\n"),
        );
    };

    let abilities = AbilityScores::abilities();
    let mut rows = Vec::new();
    if app.creation.draft.ability_scores.is_some() {
        rows.push("Scores confirmed".to_owned());
        rows.push(format!(
            "{} Accept these scores",
            if app.creation_selected == 0 { ">" } else { " " }
        ));
        if app.next_ability_method().is_some() {
            rows.push(format!(
                "{} Switch to the other method",
                if app.creation_selected == 1 { ">" } else { " " }
            ));
        }
        rows.push(String::new());
        rows.push("Enter accepts, or switches once more along the route.".to_owned());
        return Text::from(rows.join("\n"));
    }
    match method {
        storyforge_core::AbilityGenerationMethod::DigitalRoll => {
            return render_digital_ability_actions(app, abilities);
        }
        storyforge_core::AbilityGenerationMethod::PointBuy => {
            rows.push("Point Buy: 27 points".to_owned());
            for (index, ability) in abilities.iter().enumerate() {
                let marker = if index == app.creation_selected {
                    ">"
                } else {
                    " "
                };
                let score = app.creation.point_buy_scores.get(*ability);
                rows.push(format!(
                    "{marker} {} {:>2}  ({}/27 spent)",
                    ability_title(*ability),
                    score,
                    app.creation.point_buy_scores.point_buy_cost_total()
                ));
            }
        }
    }
    let marker = if app.creation_selected == abilities.len() {
        ">"
    } else {
        " "
    };
    rows.push(format!("{marker} Confirm ability scores"));
    if app.next_ability_method().is_some() {
        let marker = if app.creation_selected == abilities.len() + 1 {
            ">"
        } else {
            " "
        };
        rows.push(format!("{marker} Switch to the other method"));
    }
    rows.push(String::new());
    rows.push(match method {
        storyforge_core::AbilityGenerationMethod::DigitalRoll => {
            "Left/Right picks a pool value; Enter assigns it.".to_owned()
                + " R rerolls a selected score below 8."
        }
        storyforge_core::AbilityGenerationMethod::PointBuy => {
            "Left/Right spends or returns one point.".to_owned()
        }
    });
    Text::from(rows.join("\n"))
}

/// Renders the digital pool with used values dimmed instead of removed.
pub(super) fn render_digital_ability_actions(app: &App, abilities: [Ability; 6]) -> Text<'static> {
    let theme = app.theme;
    let mut lines = vec![Line::from("Digital Roll")];
    let mut pool = vec![Span::raw("Pool: ")];
    for (index, score) in app.creation.ability_rolls.iter().enumerate() {
        let used = app
            .creation
            .assigned_rolls
            .iter()
            .flatten()
            .any(|assigned| *assigned == index);
        let low_marker = if *score < 8 { " R" } else { "" };
        let label = if index == app.ability_pool_selected {
            format!("[{score}{low_marker}]")
        } else {
            format!(" {score}{low_marker} ")
        };
        pool.push(Span::styled(
            label,
            Style::default().fg(if used { theme.muted } else { theme.text }),
        ));
        pool.push(Span::raw(" "));
    }
    lines.push(Line::from(pool));

    for (index, ability) in abilities.iter().enumerate() {
        let marker = if index == app.creation_selected {
            ">"
        } else {
            " "
        };
        let assignment = app.creation.assigned_rolls[index]
            .and_then(|roll| app.creation.ability_rolls.get(roll).copied())
            .map_or_else(|| "--".to_owned(), |score| score.to_string());
        lines.push(Line::from(format!(
            "{marker} {} {assignment}",
            ability_title(*ability)
        )));
    }

    let marker = if app.creation_selected == abilities.len() {
        ">"
    } else {
        " "
    };
    lines.push(Line::from(format!("{marker} Confirm ability scores")));
    if app.next_ability_method().is_some() {
        let marker = if app.creation_selected == abilities.len() + 1 {
            ">"
        } else {
            " "
        };
        lines.push(Line::from(format!("{marker} Switch to the other method")));
    }
    lines.push(Line::from(String::new()));
    lines.push(Line::from(
        "Left/Right picks a pool value; Enter assigns it. R rerolls a selected score below 8.",
    ));
    Text::from(lines)
}

/// Maps the content-defined casting-style row order to the core enum.
pub(super) fn casting_style_for_index(index: usize) -> Option<storyforge_core::CastingStyle> {
    [
        storyforge_core::CastingStyle::Willpower,
        storyforge_core::CastingStyle::Technique,
        storyforge_core::CastingStyle::Intellect,
    ]
    .get(index)
    .copied()
}

pub(super) fn casting_style_title(style: storyforge_core::CastingStyle) -> &'static str {
    match style {
        storyforge_core::CastingStyle::Willpower => "Willpower",
        storyforge_core::CastingStyle::Technique => "Technique",
        storyforge_core::CastingStyle::Intellect => "Intellect",
        storyforge_core::CastingStyle::Configured(_) => "Ruleset configured",
    }
}

pub(super) fn ability_title(ability: Ability) -> &'static str {
    match ability {
        Ability::Strength => "STR",
        Ability::Dexterity => "DEX",
        Ability::Constitution => "CON",
        Ability::Intelligence => "INT",
        Ability::Wisdom => "WIS",
        Ability::Charisma => "CHA",
    }
}
