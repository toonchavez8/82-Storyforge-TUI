//! Read-only rendering of structured character-creation option details.
//!
//! This module presents catalog data in the sidebar; eligibility and selection remain in App and core.

use super::super::{
    App, Block, Cell, Constraint, Frame, Layout, OptionDetailBlock, Rect, Row, Style, Table,
    format_rule_value, render_pane,
};

/// Creation details use the same fixed sidebar geometry and focus treatment as inventory.
pub(in crate::ui) fn render_creation_details_panel(frame: &mut Frame, area: Rect, app: &App) {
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
